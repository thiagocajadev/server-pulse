<!-- prettier-ignore -->
<div align="center">
  <h1 align="center">server-pulse</h1>
  <p align="center">
    A read-only dashboard that shows live usage of a Linux server, in percent only.<br>
    <a href="README.pt-BR.md">Versão em Português (Brasil)</a>
  </p>
  <a href="https://github.com/thiagocajadev/server-pulse/actions/workflows/ci.yml"><img src="https://img.shields.io/github/actions/workflow/status/thiagocajadev/server-pulse/ci.yml?branch=main&style=flat-square&logo=github&label=CI" alt="CI status" /></a>
  <a href="https://www.rust-lang.org"><img src="https://img.shields.io/badge/Rust-1.100-orange?style=flat-square&logo=rust" alt="Rust 1.100" /></a>
  <a href="https://github.com/tokio-rs/axum"><img src="https://img.shields.io/badge/Axum-0.8-blue?style=flat-square&logo=rust" alt="Axum 0.8" /></a>
  <a href="https://leptos.dev"><img src="https://img.shields.io/badge/Leptos-0.8-red?style=flat-square&logo=leptos" alt="Leptos 0.8" /></a>
  <a href="https://webassembly.org"><img src="https://img.shields.io/badge/WebAssembly-654FF0?style=flat-square&logo=webassembly" alt="WebAssembly" /></a>
</div>

<br>

Server Pulse is a small web dashboard for people running a Linux server. It reads system metrics and shows CPU, memory, cores, load, disk and the last hour of CPU, only in percent. If you want to run the dashboard, read [Quick start](#quick-start). If you want to change the code, read [Development](#development).

```mermaid
flowchart LR
    proc["/proc on the Linux server"]
    loop["Read every 5 seconds"]
    state["Keep the last reading and the averages of the last hour"]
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

- **Top bar:** live status with the age of the last reading, a pause button, the theme menu (System, Light, Dark, High contrast) and an About dialog. The page also pauses on its own while the tab is hidden.
- **Summary:** one sentence, in this order of priority: no connection, high CPU (above 80% in half of the last minute), high memory (above 85%), or all calm.
- **Six cards:**
  - CPU, with the 5-minute chart, the 80% line, the trend, peak and average;
  - Memory, as a ring and a bar with used, cache and free;
  - Per core, and the CPU taken by the cloud (steal);
  - Load average for 1, 5 and 15 minutes, in % of the cores;
  - Disk, and how many whole days the server has been up;
  - The last hour as a heat map, one square per minute.

The chart, peak and average start when the page opens and live only in the browser. The heat map comes from the server.

Before the first reading the cards keep their place with placeholders. When a request fails, the page keeps the last values and says so.

## API

One route: `GET /api/health`.

| Status | When it happens | Response |
| :----- | :-------------- | :------- |
| 200 | A reading is available. | JSON with the nine fields below. |
| 503 | No reading has been collected yet. | Plain text message. |
| 500 | The server failed to read system metrics. | Plain text message. |

A 200 response may be kept for 5 seconds by shared caches, such as a CDN. Browsers ask again every time. Error responses are never cached.

Every value is a percentage from 0 to 100, except where noted.

| Field | Source | Note |
| :---- | :----- | :--- |
| `cpu_percent` | `/proc/stat` | CPU in use |
| `cpu_cores_percent` | `/proc/stat` | list, one per core |
| `cpu_steal_percent` | `/proc/stat` | CPU taken by the cloud |
| `memory_percent` | `/proc/meminfo` | memory in use |
| `memory_cache_percent` | `/proc/meminfo` | memory kept as cache |
| `load_percent` | `/proc/loadavg` | `m1`, `m5` and `m15`, in % of the cores; can pass 100 |
| `disk_percent` | `statvfs` of `/` | disk in use |
| `uptime_days` | `/proc/uptime` | whole days, rounded down |
| `cpu_minutes` | server memory | up to 60 minute averages, oldest first; starts empty when the server restarts |

Example of a 200 response:

```json
{
  "cpu_percent": 12.5,
  "memory_percent": 45.2,
  "memory_cache_percent": 30.0,
  "cpu_cores_percent": [10.0, 15.0],
  "cpu_steal_percent": 0.5,
  "disk_percent": 46.0,
  "load_percent": { "m1": 10.0, "m5": 20.0, "m15": 30.0 },
  "uptime_days": 3,
  "cpu_minutes": [20.1, 24.8, 19.5]
}
```

## Privacy

- The API returns only the nine fields above, all in percent or whole days. No sizes in GB, no totals, no names.
- The server only reads `/proc` and the size of `/`, and needs no special privileges.
- It does not write to disk.
- It never shows an IP address, machine name, process, program version, or server port.

## Security

- Every response sends `X-Content-Type-Options`, `Referrer-Policy`, `Permissions-Policy`, `X-Frame-Options`, `Cross-Origin-Opener-Policy` and `Cross-Origin-Resource-Policy`, and no `Server` header.
- Each page sends a Content Security Policy with a nonce for that response, as `Content-Security-Policy-Report-Only` for now. The page has no inline styles, so the policy can forbid them.
- A request body can have at most 1 KB, a request can take at most 10 seconds, and past 64 requests at the same time the server answers 503 right away.
- The container image is [distroless](https://github.com/GoogleContainerTools/distroless) `cc-debian13`, runs as `nonroot`, and checks itself with `server-pulse --healthcheck`, with no shell or curl inside.

## Development

Run the local checks before sending changes:

```bash
bash scripts/check.sh
```

This command checks formatting, lint, and tests. It is the same command used by CI.

What each file in `src/` does:

| File | Role |
| :--- | :--- |
| `main.rs` | Starts the Axum server and the background reader, or runs the health check. |
| `api.rs` | Serves `GET /api/health` with the three status codes. |
| `proc_reader.rs` | Reads `/proc` and the disk, and keeps the averages of the last hour. |
| `types.rs` | Defines the shared state and the API response. |
| `security.rs` | Adds the security headers, the limits and the Content Security Policy. |
| `healthcheck.rs` | Asks the running server for `/api/health`, for the container. |
| `app.rs` | Renders the page: top bar, summary, cards and About. |
| `panel.rs` | Decides the state of the page, the summary, the chart and the number formats. |
| `theme.rs` | The four themes, and where the browser keeps the choice. |
| `poll.rs` | Fetches the API every 5 seconds in the browser, and pauses. |
| `icons.svg` | The Lucide icons used on the page, as one sprite. |
| `lib.rs` | Wires the modules for server and browser builds. |

## Status

The container image is built by CI. The panel has no public address yet.

## Credits and licenses

- Fonts: [Space Grotesk](https://github.com/floriankarsten/space-grotesk) and [Manrope](https://github.com/googlefonts/manrope), under the SIL Open Font License 1.1. They ship with the page, in `public/fonts`.
- Icons: [Lucide](https://lucide.dev), under the ISC License. Some of them come from [Feather](https://feathericons.com), under the MIT License.
- The full license texts are in [`licenses/`](licenses).

## How it is built

This project is an experiment with AI agents, using [spec-driven-guide](https://github.com/thiagocajadev/spec-driven-guide). Hermes, an AI agent, wrote the server, the new look, the top bar, the pause and the themes, in small tasks reviewed by Claude. Claude wrote the rest of the page and the hardening. A person approves every change before it enters the `main` branch.
