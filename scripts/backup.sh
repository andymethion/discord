#!/usr/bin/env bash
# Local backup of the whole stack: Postgres, ScyllaDB snapshots, Garage
# volumes, Valkey RDB and the configuration files. Output goes to
# $BACKUP_DIR (default ./backups/<timestamp>) with a sha256 manifest.
set -euo pipefail

cd "$(dirname "$0")/.."
STAMP="$(date +%Y%m%d-%H%M%S)"
DEST="${BACKUP_DIR:-./backups/$STAMP}"
mkdir -p "$DEST/postgres" "$DEST/scylla" "$DEST/garage" "$DEST/valkey" "$DEST/config"

compose() { podman compose "$@"; }

container_id() {
    podman ps -aq --filter "label=com.docker.compose.service=$1" --filter "label=com.docker.compose.project=${COMPOSE_PROJECT_NAME:-discord}" | head -1
}

echo "== Postgres dump =="
compose exec -T postgres pg_dump -U "${POSTGRES_USER:-discord}" -d "${POSTGRES_DB:-discord}" -Fc \
    > "$DEST/postgres/discord.dump"

echo "== ScyllaDB snapshot =="
compose exec -T scylla nodetool flush discord >/dev/null 2>&1 || true
compose exec -T scylla nodetool snapshot -t "backup-$STAMP" discord >/dev/null 2>&1 || true
SCYLLA_CID="$(container_id scylla)"
podman cp "$SCYLLA_CID:/var/lib/scylla/data/discord" "$DEST/scylla/discord"
tar -cf "$DEST/scylla/data.tar" -C "$DEST/scylla" discord
rm -rf "$DEST/scylla/discord"

echo "== Garage volumes =="
GARAGE_CID="$(container_id garage)"
mkdir -p "$DEST/garage/volume"
podman cp "$GARAGE_CID:/var/lib/garage/meta" "$DEST/garage/volume/meta"
podman cp "$GARAGE_CID:/var/lib/garage/data" "$DEST/garage/volume/data"
tar -cf "$DEST/garage/garage.tar" -C "$DEST/garage/volume" meta data
rm -rf "$DEST/garage/volume"

echo "== Valkey RDB =="
compose exec -T valkey valkey-cli bgsave >/dev/null 2>&1 || true
for _ in $(seq 1 20); do
    in_progress="$(compose exec -T valkey valkey-cli info persistence 2>/dev/null | grep -o 'rdb_bgsave_in_progress:[01]' | cut -d: -f2 || echo 0)"
    [ "$in_progress" = "0" ] && break
    sleep 1
done
if compose exec -T valkey cat /data/dump.rdb > "$DEST/valkey/dump.rdb" 2>/dev/null && [ -s "$DEST/valkey/dump.rdb" ]; then
    echo "valkey dump saved"
else
    rm -f "$DEST/valkey/dump.rdb"
    echo "warning: no valkey RDB available (skipped)" >&2
fi

echo "== Configuration =="
for f in compose.yaml livekit.yaml garage.toml .env.example; do
    [ -f "$f" ] && cp "$f" "$DEST/config/"
done
if [ -f .env ]; then
    cp .env "$DEST/config/.env"
    echo "warning: .env (contains secrets) included in this backup" >&2
fi

{
    echo "Discord local backup - $STAMP"
    echo "Restore with scripts/restore.sh <this directory> (see docs/INSTALL.md)."
    echo "Postgres: discord.dump (pg_restore) | ScyllaDB: scylla/data.tar (snapshots) | Garage: garage/garage.tar | Valkey: valkey/dump.rdb"
} > "$DEST/README-backup.txt"

(cd "$DEST" && find . -type f ! -name MANIFEST.sha256 -print0 | sort -z | xargs -0 sha256sum > MANIFEST.sha256)

echo "Backup written to $DEST"
