# PLAN: feat — primeira entrega do painel (CPU + memória ao vivo)

## Task Breakdown (ação + verbo, ordenado por dependência)

### Wave A — Setup e contratos (servidor only, sem Leptos)
| # | Task | Effort |
|---|------|--------|
| A1 | Criar `Cargo.toml` raiz (pacote server-pulse, edition 2024, feature `ssr` liga axum + tokio; libs de tela entram na etapa B) | [S] |
| A2 | Criar `src/types.rs` — `HealthResponse`, `ServerState` (enum Waiting/Ready/Failed) | [S] |
| A3 | Criar `src/proc_reader.rs` — funções puras parse `/proc/stat` + `/proc/meminfo`, enum `ServerState`, task Tokio 2s, transição Failed→Ready nunca Waiting | [M] |
| A4 | Criar `src/api.rs` — GET `/api/health` devolvendo 200/503/500 conforme `ServerState`, JSON puro (2 campos) ou texto simples | [S] |
| A5 | Criar `src/lib.rs` e `src/main.rs` — mínimo para compilar e subir servidor em 127.0.0.1:3000 | [S] |
| A6 | Testes backend: `test_health_ok` (200 JSON exato), `test_health_before_first` (503), `test_failure_transition` (200→500→200 nunca 503), `test_cpu_delta_zero`, `test_mem_zero`, `test_guest_not_double_counted`, `test_error_no_leak` | [M] |

### Wave B — Frontend Leptos
| # | Task | Effort |
|---|------|--------|
| B1 | Atualizar `Cargo.toml` — adicionar feature `hydrate` e dependências da tela (leptos, leptos_axum, leptos_meta, leptos_router, wasm-bindgen, js-sys, gloo-net, console_error_panic_hook, serde) | [S] |
| B2 | Criar `src/lib.rs` — crate root, re-exporta `app` | [S] |
| B3 | Criar `src/app.rs` — página única `/`: Header, MetricGrid (2 MetricCard), Footer; estados Loading/Success/Error/Sem medição; polling 2s com abort; integração `HealthService` + `apiClient` (gloo-net) | [M] |
| B4 | Testes frontend: `test_ui_loading`, `test_ui_error_keeps_last`, `test_ui_error_no_prev`, `test_ui_503_loading` | [M] |

### Wave C — Docker e verificação final
| # | Task | Effort |
|---|------|--------|
| C1 | Criar `Dockerfile` (multi-stage, arm64, non-root 1000:1000, cargo-leptos 0.3.11 com SHA-256 8aa36d841d69fb62fa00a3e0d8670a52dc16a9a94c2c6f96c545d889c49f18aa) | [S] |
| C2 | Rodar `bash scripts/check.sh` — confirmar verde (fmt, clippy `--features ssr`, test `--features ssr`) | [S] |
| C3 | Rodar `cargo leptos build --release` — confirmar artefatos em `target/site` | [S] |

## Sub-task Split (tarefas [M] decompostas)

### A3 — proc_reader.rs
1. A3.1 Estrutura `ProcReader` com `Arc<RwLock<ServerState>>`, `ServerState = Waiting | Ready(HealthResponse) | Failed`
2. A3.2 Função pura `parse_cpu(stat_text: &str) -> Result<(u64, u64), ParseError>` — retorna (total, idle_total); guest não somado duas vezes
3. A3.3 Função pura `parse_mem(meminfo_text: &str) -> Result<f32, ParseError>` — retorna memory_percent; fallback MemAvailable
4. A3.3 Função pura `compute_cpu_percent(prev: (u64, u64), curr: (u64, u64)) -> Option<f32>` — delta, total_delta==0 → None
5. A3.4 Loop Tokio `interval(2s)` — lê arquivos, chama funções puras, em erro `eprintln!("Falha ao ler métricas do sistema")` e estado = Failed; sucesso → Ready(HealthResponse)
6. A3.5 Getter `current()` — retorna `ServerState` para o endpoint

### A6 — Testes backend
1. A6.1 Mock `proc_reader` com leituras controladas (textos inventados)
2. A6.2 `test_health_ok` — 200 + JSON exato 2 campos f32 0–100, zero extras
3. A6.3 `test_health_before_first` — estado Waiting → 503 + texto
4. A6.4 `test_cpu_delta_zero` — leituras idênticas → mantém último ou Waiting
5. A6.5 `test_mem_zero` — MemTotal=0 → mantém último ou Waiting
6. A6.6 `test_failure_transition` — sucesso → falha → sucesso → 200→500→200, nunca 503
7. A6.7 `test_guest_not_double_counted` — parse_cpu ignora guest/guest_nice
8. A6.8 `test_error_no_leak` — 500 body texto simples sem "proc"/"stat"/"meminfo"/paths/errno/stack

### B3 — app.rs
1. B3.1 `HealthService.fetch()` — `gloo-net` GET `/api/health` → `Result<HealthView, AppError>`
2. B3.2 `MetricCard` — label, valor grande + "%", sublabel, skeleton loading
3. B3.3 `MetricGrid` — CSS Grid 1 col <640px, 2 col ≥640px
4. B3.4 `App` — estado `Option<HealthView>`, `Option<String>` error banner, polling 2s com `set_timeout` + abort anterior
5. B3.5 Mapeamento estados HTTP → UI: 200=Success, 500=Error (mantém último + banner), 503=Loading (skeleton, sem banner)

### B4 — Testes frontend
1. B4.1 Render `App` sem dados → 2 skeletons, sem valores
2. B4.2 Injeta sucesso, depois 500 → cards mostram último + banner vermelho
3. B4.3 500 na 1ª requisição → cards vazios + banner
4. B4.4 503 na 1ª requisição → skeletons, sem banner

## Waves
- **Wave A** (servidor): A1→A6 sequencial (A3 antes de A4/A5). Teste no fim: `cargo test --features ssr`
- **Wave B** (frontend): B1→B4. Teste no fim: `cargo test --features ssr`
- **Wave C** (infra + verificação): C1→C3. Teste final: `bash scripts/check.sh` + `cargo leptos build --release`

## Impact Map (arquivos tocados)

### Changed
- `Cargo.toml` (novo/atualizado nas waves A e B)
- `Cargo.lock` (gerado)
- `Dockerfile` (novo, wave C)
- `src/types.rs` (novo)
- `src/proc_reader.rs` (novo)
- `src/api.rs` (novo)
- `src/main.rs` (novo)
- `src/lib.rs` (novo/atualizado wave B)
- `src/app.rs` (novo, wave B)
- Testes inline `#[cfg(test)]` em cada arquivo

### Blast Radius (imports)
```
types.rs
  ← proc_reader.rs
  ← api.rs
  ← main.rs
  ← lib.rs (wave B)
  ← app.rs (wave B)

proc_reader.rs
  ← main.rs

api.rs
  ← main.rs

app.rs (wave B)
  ← lib.rs (wave B)

lib.rs (wave B)
  ← main.rs (SSR, wave B)
  ← WASM (navegador, wave B)
```

### Tests at Risk
- Todos os testes novos — primeira execução por wave

### Safe
- `.ai/backlog/*` (documentação)
- `.github/` (não mexe, Regra 7)
- `scripts/check.sh` (já existe, não muda)
- `rust-toolchain.toml` (já existe, não muda)
- `README.md`, `AGENTS.md`, `AGENTS.sdg.md`

## Session Sync
- `## Now`: feat: primeira entrega do painel — CPU e memória ao vivo via /proc, Axum + Leptos, Dockerfile arm64 non-root
- `## Active`: `- [IN_PROGRESS] phase: CODE. description: Wave A - A1 Cargo.toml, A2 types.rs, A3 proc_reader.rs, A4 api.rs, A5 lib.rs/main.rs, A6 testes backend`

## Approval Gate
**STOP** — aguardando aprovação do Thiago para ir ao CODE.