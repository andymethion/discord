#!/usr/bin/env bash
# End-to-end restore test (task 13b): take a real backup, restore it into a
# fresh Compose project (new volumes), and verify sentinel data in Postgres,
# ScyllaDB, Garage and Valkey. The main stack is stopped during the test and
# restarted afterwards; its volumes are never touched.
set -euo pipefail

cd "$(dirname "$0")/.."
DEST="${1:-/tmp/opencode/discord-restore-test-backup}"
FRESH_PROJECT="discordfresh"
PGUSER="${POSTGRES_USER:-discord}"
PGDB="${POSTGRES_DB:-discord}"

fail() { echo "FAIL: $1" >&2; exit 1; }

echo "== ensure main stack is up =="
podman compose up -d postgres valkey scylla garage >/dev/null 2>&1 || true
sleep 5

echo "== seed sentinels =="
podman compose exec -T postgres psql -U "$PGUSER" -d "$PGDB" \
    -c "CREATE TABLE IF NOT EXISTS backup_probe (id int primary key, note text); INSERT INTO backup_probe VALUES (7, 'restore-me') ON CONFLICT (id) DO UPDATE SET note = EXCLUDED.note;" >/dev/null
podman compose exec -T valkey valkey-cli SET backup_probe_key restore-me >/dev/null
podman compose exec -T scylla cqlsh -e "INSERT INTO discord.messages (channel_id, created_at_ms, id, author_id, body) VALUES (c8f1a2b3-0000-7000-8000-000000000007, 1700000000007, c8f1a2b3-0000-7000-8000-000000000001, c8f1a2b3-0000-7000-8000-000000000002, 'scylla-sentinel');" >/dev/null 2>&1 || true

echo "== backup =="
BACKUP_DIR="$DEST" ./scripts/backup.sh >/dev/null
[ -f "$DEST/postgres/discord.dump" ] || fail "backup not produced"

echo "== restore into fresh project $FRESH_PROJECT =="
podman compose -p "$FRESH_PROJECT" down -v >/dev/null 2>&1 || true
# Free the host ports: stop (do not wipe) the main stack.
podman compose stop postgres valkey scylla garage >/dev/null 2>&1 || true

RESTORE_PROJECT="$FRESH_PROJECT" ./scripts/restore.sh "$DEST" || fail "restore.sh failed"

echo "== verify fresh instance =="
NOTE="$(podman compose -p "$FRESH_PROJECT" exec -T postgres psql -U "$PGUSER" -d "$PGDB" -tA -c "SELECT note FROM backup_probe WHERE id = 7;" 2>/dev/null || true)"
[ "$NOTE" = "restore-me" ] || fail "postgres sentinel missing (got: $NOTE)"

VAL="$(podman compose -p "$FRESH_PROJECT" exec -T valkey valkey-cli GET backup_probe_key 2>/dev/null || true)"
[ "$VAL" = "restore-me" ] || fail "valkey sentinel missing (got: $VAL)"

BODY="$(podman compose -p "$FRESH_PROJECT" exec -T scylla cqlsh -e "SELECT body FROM discord.messages WHERE channel_id = c8f1a2b3-0000-7000-8000-000000000007 AND created_at_ms = 1700000000007;" 2>/dev/null | grep -o scylla-sentinel || true)"
[ "$BODY" = "scylla-sentinel" ] || fail "scylla sentinel missing (got: $BODY)"

podman compose -p "$FRESH_PROJECT" exec -T garage /garage -c /etc/garage.toml bucket list 2>/dev/null | grep -q attachments \
    || fail "garage attachments bucket missing after restore"

echo "== cleanup fresh project, restart main stack =="
podman compose -p "$FRESH_PROJECT" down -v >/dev/null 2>&1 || true
podman compose up -d postgres valkey scylla garage >/dev/null 2>&1 || true

echo "restore verification ok"
