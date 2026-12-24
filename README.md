# discord

An open-source, self-hosted alternative to Discord designed for communities that value privacy, performance, and full data ownership.

For a complete from-scratch installation (services, Garage provisioning,
server, client, backup/restore), follow the [installation guide](docs/INSTALL.md).

## Local development

Prerequisites: Rust, Podman, and a Compose provider (`podman compose` or `podman-compose`). On Linux, the GPUI client also needs its system libraries; on Fedora:

```sh
sudo dnf install gcc pkgconf-pkg-config fontconfig-devel \
  wayland-devel libxkbcommon-devel libxcb-devel libxkbcommon-x11-devel \
  vulkan-loader
```

Start the services (Postgres, Valkey, ScyllaDB, and Garage) on your own machine:

```sh
cp .env.example .env   # optional: the built-in defaults already match these values
podman compose up -d
```

Host ports used on your machine: Postgres `5432`, Valkey `6379`, ScyllaDB `9042`, Garage `3900` (S3) and `3903` (admin), LiveKit `7880` (signaling), `7881` (TCP) and UDP `50000-50100` (media). The Compose file reads service settings from `.env` when present. LiveKit is the WebRTC media server for voice/video (task 12); its API key/secret come from `.env` (`LIVEKIT_API_KEY` / `LIVEKIT_API_SECRET`), and `livekit.yaml` advertises `127.0.0.1` as the node IP — set it to your LAN address there if other devices join calls. In the client, voice channels support microphone audio and webcam video; screen sharing needs the optional `capture` Cargo feature (`cargo run -p discord-client --features capture`, requires PipeWire development libraries on Linux).

On first use of a fresh Garage volume, provision the single node, the attachments bucket, and a dedicated access key, then put the key id and secret in `.env` (`S3_ACCESS_KEY_ID` / `S3_SECRET_ACCESS_KEY`):

```sh
podman compose up -d garage
NODE_ID=$(podman exec discord_garage_1 /garage -c /etc/garage.toml node id | head -1)
podman exec discord_garage_1 /garage -c /etc/garage.toml layout assign -z dc1 -c 1G "$NODE_ID"
podman exec discord_garage_1 /garage -c /etc/garage.toml layout apply --version 1
podman exec discord_garage_1 /garage -c /etc/garage.toml bucket create attachments
podman exec discord_garage_1 /garage -c /etc/garage.toml key create discord-local
podman exec discord_garage_1 /garage -c /etc/garage.toml bucket allow attachments --key <key-id> --read --write
```

In one terminal, start the server and check its health endpoint:

```sh
cargo run -p discord-server
curl http://127.0.0.1:8080/health   # {"status":"ok"}
```

In a second terminal, start the client; it shows `Server: ok` when the server is reachable, and `Server unreachable` otherwise:

```sh
cargo run -p discord-client
```

Stop everything with `podman compose down`.
