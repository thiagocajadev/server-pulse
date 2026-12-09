<!-- prettier-ignore -->
<div align="center">
  <h1 align="center">server-pulse</h1>
  <p align="center">
    A read-only dashboard that shows live CPU and memory usage for people running a Linux server.<br>
    <a href="README.pt-BR.md">Versão em Português (Brasil)</a>
  </p>
  <a href="https://github.com/thiagocajadev/server-pulse/actions/workflows/ci.yml"><img src="https://img.shields.io/github/actions/workflow/status/thiagocajadev/server-pulse/ci.yml?branch=main&style=flat-square&logo=github&label=CI" alt="CI status" /></a>
  <a href="https://www.rust-lang.org"><img src="https://img.shields.io/badge/Rust-1.100-orange?style=flat-square&logo=rust" alt="Rust 1.100" /></a>
  <a href="https://github.com/tokio-rs/axum"><img src="https://img.shields.io/badge/Axum-0.8-blue?style=flat-square&logo=rust" alt="Axum 0.8" /></a>
  <a href="https://leptos.dev"><img src="https://img.shields.io/badge/Leptos-0.8-red?style=flat-square&logo=leptos" alt="Leptos 0.8" /></a>
  <a href="https://webassembly.org"><img src="https://img.shields.io/badge/WebAssembly-654FF0?style=flat-square&logo=webassembly" alt="WebAssembly" /></a>
</div>

<br>

Server Pulse is a small web dashboard for people running a Linux server. It reads system metrics and shows only CPU usage and memory usage, in percent. If you want to run the dashboard, read [Quick start](#quick-start). If you want to change the code, read [Development](#development).

```mermaid
flowchart LR
    proc["/proc on the Linux server"]
    loop["Read every 5 seconds"]
    state["Keep the last reading in memory"]
    api["GET /api/health"]
    page["Page in the browser"]
    proc --> loop --> state --> api --> page
```

## Quick start

You need:

- Linux, because the dashboard reads `/proc`.
- Rust installed with [rustup](https://rustup.rs).
- Git.

Steps:

1. Clone the repository:

   ```bash
   git clone https://github.com/thiagocajadev/server-pulse.git
   cd server-pulse
   ```

2. Install the Rust toolchain. The command reads the version from `rust-toolchain.toml`:

   ```bash
   rustup toolchain install
   ```

3. Install `cargo-leptos`:

   ```bash
   cargo install --locked cargo-leptos --version 0.3.11
   ```

4. Start the server:

   ```bash
   cargo leptos serve
   ```

5. Open `http://127.0.0.1:3000` in your browser.

## What you see

The page has two cards: CPU and Memory. Each card shows one of four states.

| State | What the page shows |
| :---- | :------------------ |
| Loading | Placeholders while the first request runs, or while the server has no reading yet. |
| Live | The current percentage for each metric. |
| Failure | The last known value and a warning. |
| No data | Dashes and a warning, when the request fails and there is no earlier value. |

## API

One route: `GET /api/health`.

| Status | When it happens | Response |
| :----- | :-------------- | :------- |
| 200 | A reading is available. | JSON with two fields. |
| 503 | No reading has been collected yet. | Plain text message. |
| 500 | The server failed to read system metrics. | Plain text message. |

A 200 response may be kept for 5 seconds by shared caches, such as a CDN. Browsers ask again every time. Error responses are never cached.

Example of a 200 response:

```json
{
  "cpu_percent": 12.5,
  "memory_percent": 45.2
}
```

## Privacy

- The API returns only two fields: `cpu_percent` and `memory_percent`.
- The server only reads `/proc` and needs no special privileges.
- It does not write to disk.
- It never shows an IP address, machine name, process, program version, or server port.

## Development

Run the local checks before sending changes:

```bash
bash scripts/check.sh
```

This command checks formatting, lint, and tests. It is the same command used by CI.

What each file in `src/` does:

| File | Role |
| :--- | :--- |
| `main.rs` | Starts the Axum server and the background reader. |
| `api.rs` | Serves `GET /api/health` with the three status codes. |
| `proc_reader.rs` | Reads CPU and memory usage from `/proc`. |
| `types.rs` | Defines the shared state and the API response. |
| `app.rs` | Renders the page and its four states. |
| `panel.rs` | Decides the state of the page and formats the numbers. |
| `poll.rs` | Fetches the API every 5 seconds in the browser. |
| `lib.rs` | Wires the modules for server and browser builds. |

## Status

The first version is in development. There is no container image and no public address yet.

## How it is built

This project is an experiment. The code is written by an AI agent, Hermes Bot, using [spec-driven-guide](https://github.com/thiagocajadev/spec-driven-guide). Work happens in small tasks. Another AI reviews each change, and a person approves it before it enters the `main` branch.
