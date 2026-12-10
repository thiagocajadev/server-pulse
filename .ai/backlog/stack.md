# Project Stack

> Declared during `land:`. Edit directly when languages/versions change, no regen needed.
> Phase CODE reads this file as SSOT for stack-specific idioms.

## Languages

### Backend

- `Rust@1.100.1`: runtime (rust-toolchain.toml channel)
- `Axum@0.8.9`: HTTP server framework

### Frontend

- `Rust@1.100.1`: runtime (rust-toolchain.toml channel)
- `Leptos@0.8.23`: full-stack isomorphic web framework (wasm32-unknown-unknown)

### Data

- _(none)_ — SQLite entra só quando houver histórico

### Container

- `distroless cc-debian13`: base da imagem arm64, usuário `nonroot`, sem shell; checagem de saúde por `server-pulse --healthcheck`

### Scripts

- `cargo-leptos@0.3.11`: compila o servidor e a parte do navegador
