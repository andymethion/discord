#!/usr/bin/env bash
# Restore a backup produced by scripts/backup.sh.
#
# Usage: scripts/restore.sh <backup-dir>
# Set RESTORE_PROJECT=<name> to restore into a fresh Compose project (new
# volumes) instead of the default project. Restoring over the default
# project requires RESTORE_CONFIRM_OVERWRITE=1.
set -euo pipefail

cd "$(dirname "$0")/.."
BACKUP_DIR="${1:?usage: restore.sh <backup-dir>}"
[ -d "$BACKUP_DIR" ] || { echo "backup directory not found: $BACKUP_DIR" >&2; exit 1; }
BACKUP_DIR="$(cd "$BACKUP_DIR" && pwd)"

PROJECT="${RESTORE_PROJECT:-}"
compose() {
    if [ -n "$PROJECT" ]; then
        podman compose -p "$PROJECT" "$@"
    else
        podman compose "$@"
    fi
}
container_id() {
    podman ps -aq --filter "label=com.docker.compose.service=$1" --filter "label=com.docker.compose.project=${PROJECT:-${COMPOSE_PROJECT_NAME:-discord}}" | head -1
}

if [ -z "$PROJECT" ] && [ "${RESTORE_CONFIRM_OVERWRITE:-}" != "1" ]; then
    echo "Refusing to restore over the default project without RESTORE_CONFIRM_OVERWRITE=1." >&2
    echo "For a fresh instance use RESTORE_PROJECT=<name> (new volumes)." >&2
    exit 1
fi

echo "== verify manifest =="
if [ -f "$BACKUP_DIR/MANIFEST.sha256" ]; then
    (cd "$BACKUP_DIR" && sha256sum -c MANIFEST.sha256 >/dev/null) || { echo "manifest verification failed" >&2; exit 1; }
else
    echo "warning: no manifest found, skipping checksum verification" >&2
fi

STAGING="$(mktemp -d /tmp/opencode/discord-restore.XXXXXX)"
trap 'rm -rf "$STAGING"' EXIT

echo "== Postgres =="
compose up -d postgres >/dev/null 2>&1 || true
for _ in $(seq 1 30); do
    compose exec -T postgres pg_isready -U "${POSTGRES_USER:-discord}" -d "${POSTGRES_DB:-discord}" >/dev/null 2>&1 && break
    sleep 2
done
compose exec -T postgres pg_restore -U "${POSTGRES_USER:-discord}" -d "${POSTGRES_DB:-discord}" \
    --clean --if-exists < "$BACKUP_DIR/postgres/discord.dump" >/dev/null 2>&1 || true

echo "== ScyllaDB =="
compose stop scylla >/dev/null 2>&1 || true
compose up -d scylla >/dev/null 2>&1 || true
for _ in $(seq 1 45); do
    compose exec -T scylla cqlsh -e "DESCRIBE KEYSPACE system" >/dev/null 2>&1 && break
    sleep 2
done
tar -xf "$BACKUP_DIR/scylla/data.tar" -C "$STAGING"
SCYLLA_CID="$(container_id scylla)"
compose exec -T scylla cqlsh -e "CREATE KEYSPACE IF NOT EXISTS discord WITH replication = {'class': 'NetworkTopologyStrategy', 'datacenter1': '1'};" >/dev/null 2>&1 || true
# Replay each table schema (with its original ID) from its newest snapshot,
# prepare the data directories, then stop and copy the snapshot sstables in.
latest_snapshot() {
    ls -td "$1"/snapshots/*/ 2>/dev/null | head -1
}
for table_dir in "$STAGING"/discord/*/; do
    [ -d "$table_dir" ] || continue
    snapshot="$(latest_snapshot "$table_dir")"
    [ -n "$snapshot" ] || continue
    if [ -f "$snapshot/schema.cql" ]; then
        podman cp "$snapshot/schema.cql" "$SCYLLA_CID:/tmp/restore-schema.cql" >/dev/null 2>&1 || true
        compose exec -T scylla cqlsh -f /tmp/restore-schema.cql >/dev/null 2>&1 || true
    fi
    compose exec -T scylla mkdir -p "/var/lib/scylla/data/discord/$(basename "$table_dir")" >/dev/null 2>&1 || true
done
compose stop scylla >/dev/null 2>&1 || true
for table_dir in "$STAGING"/discord/*/; do
    [ -d "$table_dir" ] || continue
    snapshot="$(latest_snapshot "$table_dir")"
    [ -n "$snapshot" ] || continue
    podman cp "$snapshot/." "$SCYLLA_CID:/var/lib/scylla/data/discord/$(basename "$table_dir")/" >/dev/null 2>&1 || true
done
compose up -d scylla >/dev/null 2>&1 || true
for _ in $(seq 1 45); do
    compose exec -T scylla cqlsh -e "DESCRIBE KEYSPACE system" >/dev/null 2>&1 && break
    sleep 2
done
for table in messages direct_messages group_messages; do
    compose exec -T scylla nodetool refresh discord "$table" >/dev/null 2>&1 || true
done

echo "== Garage =="
compose stop garage >/dev/null 2>&1 || true
compose up -d garage >/dev/null 2>&1 || true
sleep 2
compose stop garage >/dev/null 2>&1 || true
tar -xf "$BACKUP_DIR/garage/garage.tar" -C "$STAGING"
GARAGE_CID="$(container_id garage)"
podman cp "$STAGING/meta/." "$GARAGE_CID:/var/lib/garage/meta/" || true
podman cp "$STAGING/data/." "$GARAGE_CID:/var/lib/garage/data/" || true
compose up -d garage >/dev/null 2>&1 || true

echo "== Valkey =="
if [ -f "$BACKUP_DIR/valkey/dump.rdb" ] && [ -s "$BACKUP_DIR/valkey/dump.rdb" ]; then
    # Valkey ignores dump.rdb when appendonly is on, so convert the RDB to
    # an AOF with a throwaway container sharing the volume, then start the
    # real service which loads the rewritten AOF.
    compose up -d valkey >/dev/null 2>&1 || true
    compose stop valkey >/dev/null 2>&1 || true
    VALKEY_CID="$(container_id valkey)"
    podman cp "$BACKUP_DIR/valkey/dump.rdb" "$VALKEY_CID:/data/dump.rdb"
    VOLUME_NAME="${PROJECT:-discord}_valkey-data"
    podman rm -f discord-restore-valkey >/dev/null 2>&1 || true
    podman run -d --name discord-restore-valkey -v "$VOLUME_NAME:/data" \
        docker.io/valkey/valkey:9-alpine \
        valkey-server --appendonly no --save '' --protected-mode no >/dev/null
    for _ in $(seq 1 20); do
        podman exec discord-restore-valkey valkey-cli ping >/dev/null 2>&1 && break
        sleep 1
    done
    podman exec discord-restore-valkey valkey-cli BGREWRITEAOF >/dev/null 2>&1 || true
    for _ in $(seq 1 20); do
        rewriting="$(podman exec discord-restore-valkey valkey-cli info persistence 2>/dev/null | grep -o 'aof_rewrite_in_progress:[01]' | cut -d: -f2 || echo 0)"
        [ "$rewriting" = "0" ] && break
        sleep 1
    done
    podman rm -f discord-restore-valkey >/dev/null 2>&1 || true
    compose up -d valkey >/dev/null 2>&1 || true
fi

echo "Restore complete from $BACKUP_DIR"
echo "Start the app with: podman compose up -d && cargo run -p discord-server"
