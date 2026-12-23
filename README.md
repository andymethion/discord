# discord

An open-source, self-hosted alternative to Discord designed for communities that value privacy, performance, and full data ownership.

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

Host ports used on your machine: Postgres `5432`, Valkey `6379`, ScyllaDB `9042`, Garage `3900` (S3) and `3903` (admin). The Compose file reads service settings from `.env` when present.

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
