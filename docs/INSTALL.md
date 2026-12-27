# Installing a local instance with Podman

This guide runs the whole stack (Postgres, ScyllaDB, Valkey, Garage, LiveKit)
on your own machine with Podman — no cloud account required — then starts the
Rust server and the GPUI desktop client.

## 1. Prerequisites

- Podman 5+ with the Compose provider (`podman compose`, backed by
  `podman-compose`) and `aardvark-dns`/`netavark` for the compose network.
- Rust (stable) via rustup, for building the server and the client.
- Linux client build libraries (Fedora names; adapt for your distro):

  ```sh
  sudo dnf install fontconfig-devel wayland-devel libxkbcommon-devel \
      libxkbcommon-x11-devel libxcb-devel vulkan-loader-devel \
      freetype-devel libxml2-devel bzip2-devel libpng-devel \
      harfbuzz-devel brotli-devel graphite2-devel glib2-devel \
      pcre2-devel
  ```

- A running Secret Service for OS keyring storage on Linux
  (`gnome-keyring` or `kwallet`) if you want the client to persist sessions.
- Optional, for screen sharing: `libpipewire` development files and building
  the client with `--features capture`. The prebuilt packages are built
  without screen sharing; build from source with `--features capture` to
  enable it.

## 2. Get the code and configure

```sh
git clone https://github.com/andymethion/discord.git
cd discord
cp .env.example .env
```

Edit `.env` and replace every placeholder secret (`JWT_SECRET`,
`LIVEKIT_API_SECRET`, `GARAGE_RPC_SECRET`, `GARAGE_ADMIN_TOKEN`) with your own
values. Keep the service hosts at `127.0.0.1` for a single-machine install.

If other devices on your LAN should connect, set `SERVER_HOST=0.0.0.0` on the
server machine, put this machine's LAN IP in `livekit.yaml` (`rtc.node_ip`)
and in the clients' `DISCORD_SERVER_URL`. If you expose the instance beyond
your network, put your own reverse proxy (Nginx, Caddy…) in front; TLS
termination is intentionally left to you.

## 3. Start the services

```sh
podman compose up -d
```

This starts Postgres (`5432`), ScyllaDB (`9042`), Valkey (`6379`), Garage
(`3900` S3 / `3903` admin) and LiveKit (`7880` signaling, `7881` TCP, UDP
`50000-50100` media). First boot downloads the images and initializes empty
volumes; give ScyllaDB up to a minute.

## 4. Provision Garage storage (first boot only)

Garage starts with no layout, bucket or key. Provision a single node, the
`attachments` bucket and a dedicated access key, then put the key id and
secret into `.env` as `S3_ACCESS_KEY_ID` / `S3_SECRET_ACCESS_KEY`:

```sh
podman compose up -d garage
NODE_ID=$(podman exec discord_garage_1 /garage -c /etc/garage.toml node id | head -1)
podman exec discord_garage_1 /garage -c /etc/garage.toml layout assign -z dc1 -c 1G "$NODE_ID"
podman exec discord_garage_1 /garage -c /etc/garage.toml layout apply --version 1
podman exec discord_garage_1 /garage -c /etc/garage.toml bucket create attachments
podman exec discord_garage_1 /garage -c /etc/garage.toml key create discord-local
podman exec discord_garage_1 /garage -c /etc/garage.toml bucket allow attachments --key <key-id> --read --write
```

The server creates the bucket on startup if it is missing, but the key above
must exist and be allowed read/write on it.

## 5. Run the server

```sh
cargo run -p discord-server
```

The server loads `.env` automatically, applies the Postgres migrations,
creates the ScyllaDB keyspace/tables, connects to Valkey and Garage, and
binds `127.0.0.1:8080` (or your `SERVER_HOST`/`SERVER_PORT`). Check
`GET /health` returns `{"status":"ok"}`.

## 6. Run the client

In a second terminal:

```sh
cargo run -p discord-client
```

The client reads `DISCORD_SERVER_URL` from `.env` (default
`http://127.0.0.1:8080`). Create an account, then a server — or join one with
an invite code. Sessions, device keys and MLS groups are stored locally
(OS keyring + the app data directory).

## 7. Backup and restore

```sh
./scripts/backup.sh            # writes ./backups/<timestamp> with a sha256 manifest
./scripts/test_backup.sh       # verifies a real backup end to end
./scripts/test_restore.sh      # restores into a fresh project and verifies sentinels
```

To restore manually into a fresh set of volumes:

```sh
RESTORE_PROJECT=myrestore ./scripts/restore.sh ./backups/<timestamp>
podman compose -p myrestore up -d
```

Restoring over the default project requires `RESTORE_CONFIRM_OVERWRITE=1`
because it overwrites current data.

## 8. Updating

```sh
git pull
podman compose up -d          # pulls/creates what changed
cargo run -p discord-server   # applies new migrations on boot
```

Message attachments and files live in Garage volumes; databases in their
volumes. Deleting volumes (`podman compose down -v`) destroys the instance —
take a backup first.

## 9. Troubleshooting

- **Server cannot reach ScyllaDB / driver timeouts**: the Compose file passes
  `--broadcast-address 127.0.0.1`; keep it for local installs.
- **Postgres volume from an older major version**: PostgreSQL 19 mounts its
  data at `/var/lib/postgresql`; an old PG17 volume is ignored and a fresh
  cluster is initialized.
- **Client does not compile**: install the `-devel` packages from step 1.
- **No service persistence after restart**: on Linux the client uses the OS
  keyring via Secret Service; without one, sessions are not saved.
- **Voice/video from another device**: set `node_ip` in `livekit.yaml` to the
  server's LAN IP and open UDP `50000-50100` in your firewall.
