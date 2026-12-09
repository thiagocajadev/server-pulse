# SPEC: feat — primeira entrega do painel (CPU + memória ao vivo)

## Intent

feat: primeira entrega do painel web público com uso de CPU e memória em porcentagem, ao vivo, lidos de /proc, servidos por Axum e exibidos por Leptos, com Dockerfile arm64 non-root.

## Domain & Contracts

**Domain**: Fullstack — Backend (Axum) + Frontend (Leptos WASM) em **um único pacote Cargo** com features `ssr` e `hydrate`, compilado pelo `cargo-leptos`.

**Primary Entity**: `HealthResponse` — snapshot instantâneo de saúde do servidor

```
HealthResponse {
    cpu_percent: f32,     // 0.0 a 100.0
    memory_percent: f32,  // 0.0 a 100.0
}
```

**Configuration Contract**: none (sem variáveis de ambiente na primeira entrega)

---

## Backend SPEC (Axum)

### Endpoint

- **Method**: GET
- **Path**: `/api/health`
- **Response (200)**: **JSON puro**, apenas os dois campos (Regra 2 do projeto)

```json
{ "cpu_percent": 12.5, "memory_percent": 45.2 }
```

- **Error (500)**: status 500 + corpo texto simples, mensagem genérica (sem envelope, sem RFC 9457, sem detalhes internos)

```
Falha ao ler métricas do sistema
```

- **Antes da primeira medida (503)**: status 503 + corpo texto simples

```
Ainda não há medição disponível
```

### Leitura de /proc — tarefa de fundo única

- **Uma task Tokio** roda a cada 2 segundos, lê `/proc/stat` e `/proc/meminfo`, calcula e guarda o último estado em `Arc<RwLock<ServerState>>`.
- **Três estados do servidor** (enum `ServerState`, exclusivos):
  1. **Waiting (503)**: nunca houve leitura boa → endpoint devolve **503 Service Unavailable**, texto "Ainda não há medição disponível".
  2. **Ready(HealthResponse) (200)**: última leitura boa → endpoint devolve **200** com JSON dos dois campos.
  3. **Failed (500)**: erro ao abrir/ler/parsear na task de fundo → log interno (nível error via eprintln!), **estado vira Failed**. Próxima leitura boa muda para Ready. Enquanto Failed, endpoint devolve **500**, texto "Falha ao ler métricas do sistema".
- **Regra de transição**: depois de uma falha (Failed/500), a resposta **continua 500** até a próxima leitura boa; **nunca volta a Waiting/503**.
- **CPU**: `/proc/stat` primeira linha `cpu user nice system idle iowait irq softirq steal guest guest_nice`
  - `guest` já está dentro de `user`; `guest_nice` já está dentro de `nice` — **não some de novo**
  - `total = user + nice + system + idle + iowait + irq + softirq + steal`
  - `idle_total = idle + iowait`
  - `cpu_percent = 100.0 * (1.0 - (idle_delta / total_delta))` entre duas leituras consecutivas
  - **Se `total_delta == 0`**: mantém último valor válido; se não houver, estado fica Waiting
- **Memória**: `/proc/meminfo` — `MemTotal`, `MemAvailable` (fallback: `MemFree + Buffers + Cached`)
  - `memory_percent = 100.0 * (1.0 - MemAvailable / MemTotal)`
  - **Se `MemTotal == 0`**: falha de leitura (500)

### Regras de vazamento (Regra 3)

- **Código**: pode conter `/proc/stat` e `/proc/meminfo` (Regra 4 manda ler de lá)
- **Nunca** na resposta, logs, commits, tela: paths, PIDs, nomes de processo, IPs, portas, versões, usuário, container, chaves, tokens
- Testes usam **textos inventados** no formato de `/proc/stat` e `/proc/meminfo`

---

## Frontend SPEC (Leptos)

### Página única (`/`)

**Estrutura de seções** (ordem fixa):

1. **Header** — título "Server Pulse"
2. **MetricGrid** — duas `MetricCard` lado a lado (CSS Grid, 1 coluna < 640px, 2 colunas ≥ 640px)
   - **CPU Card**: label "CPU", valor grande `cpu_percent` + "%", sublabel "uso do processador"
   - **Memory Card**: label "Memória", valor grande `memory_percent` + "%", sublabel "uso da RAM"
3. **Footer** — "Atualizado a cada 2s · Nunca expõe detalhes do servidor"

### Estados da UI (obrigatórios)

| Estado | Gatilho | O que mostra |
|--------|---------|--------------|
| **Loading** | Primeira requisição em voo, sem valor anterior | Cards com skeleton (pulsante), sem valores |
| **Success** | Resposta 200 | Cards com valores formatados (1 casa decimal), timestamp "atualizado há Xs" |
| **Error** | Resposta 500 ou rede falha | **Mantém último valor** (se houver) + banner vermelho "Não foi possível atualizar as métricas" + polling continua automático. **Sem valor anterior**: cards vazios + banner + polling continua. |
| **Sem medição** | Resposta 503 | **Igual a Loading** — skeleton, sem banner de erro, polling continua |

### Polling

- Intervalo: 2 segundos (constante, não configurável)
- Aborta requisição anterior se nova disparar antes de responder
- Em 500/erro de rede: **não para**, segue tentando a cada 2s; banner some ao próximo 200
- Em 503: **não mostra erro**, segue tentando; vira Success na 1ª leitura boa

### Contrato de integração

- `useApi` hook → `HealthService` → `apiClient` (fetch)
- `HealthService.fetch()` retorna `Result<HealthView, AppError>`
- `HealthView = { cpu_percent: f32, memory_percent: f32, fetched_at: DateTime }`
- Component recebe `View` puro, sem `Result` nem lógica de fetch

---

## Verification Checklist (como cada item será conferido)

| # | Check | Como conferir |
|---|-------|---------------|
| 1 | **Happy Path** `/api/health` 200 | `cargo test --features ssr test_health_ok` — assert: body JSON tem **exatamente** `cpu_percent` e `memory_percent` (f32, 0–100), **zero campos extras**; status 200 |
| 2 | **Antes da 1ª medida** → 503 | `cargo test --features ssr test_health_before_first` — task de fundo não rodou ainda → status 503, texto "Ainda não há medição disponível" |
| 3 | **Delta zero / MemTotal zero** → último valor ou 500 | `cargo test --features ssr test_cpu_delta_zero` e `test_mem_zero` — injeta leituras idênticas / MemTotal=0 → mantém último válido ou 500 se não houver |
| 4 | **Falha → 500 até próxima leitura boa (nunca 503)** | `cargo test --features ssr test_failure_transition` — injeta sucesso, depois falha, depois sucesso → 200 → 500 → 200, **nunca 503** |
| 5 | **Non-root lê /proc no ambiente** | Rode `cargo leptos build --release` localmente (já é usuário comum), execute o binário, `curl /api/health` → 200 com valores coerentes. **Imagem Docker**: CI só compila (`docker build`); Thiago roda se autorizar |
| 6 | **Erro genérico sem vazamento** | `cargo test --features ssr test_error_no_leak` — mock falha de leitura → 500, body texto simples, **não contém** "proc", "stat", "meminfo", "open", "read", "parse", path, errno, stack |
| 7 | **Frontend Loading** | `cargo test --features ssr test_ui_loading` — renderiza `App` sem dados → dois skeletons, sem valores |
| 8 | **Frontend 500 mantém último + banner** | `cargo test --features ssr test_ui_error_keeps_last` — injeta sucesso, depois 500 → cards mostram último valor + banner |
| 9 | **Frontend 500 sem anterior** | `cargo test --features ssr test_ui_error_no_prev` — 500 na 1ª requisição → cards vazios + banner |
| 10 | **Frontend 503 = Loading** | `cargo test --features ssr test_ui_503_loading` — 503 na 1ª requisição → skeletons, sem banner |
| 11 | **Lint + Format** | `bash scripts/check.sh` — passa (fmt, clippy `--features ssr`, test `--features ssr`) |
| 12 | **Build release** | `cargo leptos build --release` — gera artefatos em `target/site` |

---

## Dependências (Regra 8) — versões estáveis do crates.io / GitHub na data da SPEC

**Consultas realizadas:**

```
cargo search axum --limit 1
→ axum = "0.8.9"

cargo search leptos (via crates.io API)
→ estável mais recente: 0.8.23 (0.9.x são rc/beta)

cargo search leptos_axum (via crates.io API)
→ estável mais recente: 0.8.10 (0.9.x são rc)

cargo leptos --version
→ cargo-leptos 0.3.11 (instalado)

cargo search tokio --limit 1
→ tokio = "1.54.1"

cargo search serde --limit 1
→ serde = "1.0.230"

cargo search serde_json --limit 1
→ serde_json = "1.0.157"
```

| Crate | Versão | Motivo |
|-------|--------|--------|
| `axum` | 0.8.9 | Servidor HTTP (backend) — estável, declarado no land |
| `leptos` | 0.8.23 | Framework full-stack WASM (frontend) — estável mais recente |
| `leptos_axum` | 0.8.10 | Integração Leptos + Axum (SSR + hydration) — estável mais recente para leptos 0.8 |
| `tokio` | 1.54.1 | Runtime async, task de fundo, intervalos |
| `serde` | 1.0.230 | Serialização JSON (derive) |
| `serde_json` | 1.0.157 | JSON para resposta da API |
| `leptos_meta` | 0.8.7 | Metadados HTML (title, meta tags) — estável para leptos 0.8 |
| `leptos_router` | 0.8.17 | Roteamento SPA — estável para leptos 0.8 |
| `wasm-bindgen` | 0.2.130 | Ponte Rust ↔ JS/WASM |
| `js-sys` | 0.3.107 | Bindings JS padrão (Date, Array, etc.) |
| `gloo-net` | 0.8.0 | HTTP client no WASM (fetch) |
| `console_error_panic_hook` | 0.1.7 | Panic hook para console do navegador |
| `tower` | 0.5.3 | Middleware/services (testes) |
| `http-body-util` | 0.1.5 | Utilitários de body HTTP (testes) |
| `cargo-leptos` | 0.3.11 | Build tool (instalado no ambiente / baixado no Dockerfile) — compila WASM + SSR |

> **Nota**: `wasm-pack` **não** é usado. O build é `cargo leptos build --release` (features `ssr` + `hydrate`). Saem `reqwest`, `tracing`, `thiserror`, `anyhow`. Para log de erro no servidor, usa-se `eprintln!` com mensagem genérica.

---

## Dockerfile (arm64, non-root)

```dockerfile
# syntax=docker/dockerfile:1
FROM rust:1.100.1-slim-trixie AS builder
WORKDIR /app
RUN apt-get update && apt-get install -y --no-install-recommends \
    clang lld pkg-config libssl-dev curl ca-certificates && \
    rm -rf /var/lib/apt/lists/*

# Instala cargo-leptos 0.3.11 (aarch64-unknown-linux-gnu) com SHA-256 verificado
ENV CARGO_LEPTOS_VERSION=0.3.11
ENV CARGO_LEPTOS_SHA256=8aa36d841d69fb62fa00a3e0d8670a52dc16a9a94c2c6f96c545d889c49f18aa
RUN curl -fsSL "https://github.com/leptos-rs/cargo-leptos/releases/download/v${CARGO_LEPTOS_VERSION}/cargo-leptos-aarch64-unknown-linux-gnu.tar.gz" -o /tmp/cargo-leptos.tar.gz && \
    echo "${CARGO_LEPTOS_SHA256}  /tmp/cargo-leptos.tar.gz" | sha256sum -c - && \
    tar -xzf /tmp/cargo-leptos.tar.gz -C /usr/local/bin cargo-leptos && \
    rm /tmp/cargo-leptos.tar.gz

COPY . .
RUN cargo leptos build --release --locked

FROM debian:trixie-slim AS runtime
WORKDIR /app
RUN apt-get update && apt-get install -y --no-install-recommends \
    ca-certificates && \
    rm -rf /var/lib/apt/lists/* && \
    useradd -u 1000 -m appuser
USER 1000:1000
COPY --from=builder /app/target/release/server /app/server
COPY --from=builder /app/target/site /app/site
ENV RUST_LOG=error
EXPOSE 8080
CMD ["./server"]
```

- Compila em `rust:1.100.1-slim-trixie`, roda em `debian:trixie-slim`
- `cargo-leptos 0.3.11` baixado do release oficial GitHub com SHA-256 verificado
- Usuário `1000:1000` (non-root)
- Servidor lê `/proc` (disponível no container padrão)
- Porta 8080

---

## Workspace Layout (definido aqui, era "a definir")

```
server-pulse/
├── Cargo.toml              # workspace [package] + [workspace] members = ["."]
├── Cargo.lock
├── rust-toolchain.toml     # 1.100.1, wasm32-unknown-unknown
├── Dockerfile
├── .ai/backlog/            # SPEC, context, stack, tasks, session
├── scripts/
│   └── check.sh            # já existe (fmt, clippy --features ssr, test --features ssr)
├── src/
│   ├── lib.rs              # crate root (usado pelo navegador WASM)
│   ├── main.rs             # entry: Axum + Leptos SSR + task de fundo
│   ├── api.rs              # GET /api/health
│   ├── proc_reader.rs      # task de fundo lendo /proc
│   ├── types.rs            # HealthResponse, HealthView, AppError
│   └── app.rs              # Leptos App (página única, cards, polling)
```

- **Único** `Cargo.toml` na raiz (pacote único, features `ssr` + `hydrate`)
- `src/lib.rs` é o crate root que o WASM usa

---

## Approval Gate

**STOP** — aguardando aprovação do Thiago para ir ao PLAN.