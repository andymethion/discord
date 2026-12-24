#!/usr/bin/env bash
# Verification for scripts/backup.sh (task 13a): runs a real backup against
# the local Podman stack and checks every artifact.
set -euo pipefail

cd "$(dirname "$0")/.."
DEST="${1:-/tmp/opencode/discord-backup-test}"
rm -rf "$DEST"

podman compose up -d postgres valkey scylla garage >/dev/null 2>&1 || true
for svc in postgres valkey scylla garage; do
    for _ in $(seq 1 30); do
        if podman compose exec -T "$svc" true 2>/dev/null; then
            break
        fi
        sleep 2
    done
done

# Sentinel row so we know real data flowed into the dump.
podman compose exec -T postgres psql -U "${POSTGRES_USER:-discord}" -d "${POSTGRES_DB:-discord}" \
    -c "CREATE TABLE IF NOT EXISTS backup_probe (id int primary key, note text); INSERT INTO backup_probe VALUES (1, 'sentinel') ON CONFLICT (id) DO NOTHING;" >/dev/null

BACKUP_DIR="$DEST" ./scripts/backup.sh

fail() { echo "FAIL: $1" >&2; exit 1; }

[ -f "$DEST/postgres/discord.dump" ] || fail "postgres dump missing"
[ -f "$DEST/scylla/data.tar" ] || fail "scylla archive missing"
[ -f "$DEST/garage/garage.tar" ] || fail "garage archive missing"
[ -f "$DEST/MANIFEST.sha256" ] || fail "manifest missing"

# Postgres dump must be readable and contain the sentinel table.
podman compose exec -T postgres pg_restore -l < "$DEST/postgres/discord.dump" > /tmp/opencode/pg_restore_list.txt
grep -q "backup_probe" /tmp/opencode/pg_restore_list.txt || fail "sentinel table not in dump"

# Checksums must verify.
(cd "$DEST" && sha256sum -c MANIFEST.sha256 >/dev/null) || fail "manifest checksums do not verify"

# Scylla archive must contain snapshot data.
tar -tf "$DEST/scylla/data.tar" > /tmp/opencode/scylla_tar_list.txt || true
grep -q "snapshots/" /tmp/opencode/scylla_tar_list.txt || fail "no scylla snapshots in archive"

# Garage archive must list content.
tar -tf "$DEST/garage/garage.tar" > /tmp/opencode/garage_tar_list.txt || true
grep -q . /tmp/opencode/garage_tar_list.txt || fail "garage archive empty"

podman compose exec -T postgres psql -U "${POSTGRES_USER:-discord}" -d "${POSTGRES_DB:-discord}" \
    -c "DROP TABLE IF EXISTS backup_probe;" >/dev/null

echo "backup verification ok: $DEST"
