# server-pulse: Painel web público que mostra a saúde de um servidor ao vivo, em Rust no servidor e na tela

stack: declared in .ai/backlog/stack.md (run `land:` to populate)
pattern: Vertical Slice
entry: a definir na SPEC da primeira entrega

## Commands

> Phase TEST runs these by name. Without them the agent rediscovers the build on every cycle.

test: bash scripts/check.sh
lint: cargo fmt --all
build: a definir na SPEC da primeira entrega
release: manual
bump: none
eol: lf

## Vision

**Product:** Painel web público com o uso de um servidor em porcentagem, ao vivo
**User:** Visitantes do site do Thiago e o próprio Thiago
**Problem:** Mostrar se o servidor está folgado ou sobrecarregado, sem expor nada dele
**MVP Scope:** cpu_percent e memory_percent, ao vivo
**Out of scope:** Login, banco de dados, histórico e publicação

## Decisions

- Regras de segurança e de aprovação: `AGENTS.md`, Project Rules.
- Stack: Rust 1.100.1 (rust-toolchain.toml), Axum 0.8.9 no servidor e Leptos 0.8.23 na tela.
- Release: manual, com um único mantenedor.

## Tooling (optional)

Pre-made scripts live in `.ai/kit/tooling/`. Not wired by default.
Ask the agent: "set up husky hooks", "wire the bump script".
See `.ai/kit/tooling/README.md` for inventory.

## Partner

Dev Partner is Thiago. Say "Oi, Thiago". Communication in Portuguese (pt-BR), simple words. Code in English.