# server-pulse: painel web público que mostra o uso de CPU e de memória de um servidor Linux, ao vivo

stack: declared in .ai/backlog/stack.md
pattern: Vertical Slice
entry: src/main.rs

## Project Rules

> Regras fixas deste repositório. Valem em todo ciclo e em todo agente, antes de qualquer outra seção deste arquivo.
> Só o Thiago muda esta seção. Vieram do `AGENTS.md` em 2026-12-13: desde o spec-driven-guide v12, o `AGENTS.md` é o do guia, sem seções próprias.

1. **O repositório e o painel são públicos.** Tudo o que você envia, em qualquer branch, aparece na internet na hora e não dá para apagar de verdade.
2. **O painel só devolve o que está na lista.** Primeira entrega: `cpu_percent` e `memory_percent`. Um campo novo só entra com uma SPEC aprovada pelo Thiago. Um teste confere a resposta inteira e falha se aparecer qualquer outro campo.
3. **Nunca entra no código, nos testes, nos logs, nos commits ou na tela:** endereço IP, nome da máquina, usuário, processo, container, porta, versão de programa do servidor, caminho de pasta, chave, token ou trecho de conversa. Use valores inventados nos testes.
4. **Só leitura e sem privilégio.** O painel lê `/proc`, não executa comandos, não grava em disco e roda no container com usuário comum. Erro mostra uma mensagem genérica, sem detalhe interno.
5. **Só o Thiago aprova.** Pare e espere a resposta dele em SPEC, em PLAN, depois do TEST e antes do commit. Termine a mensagem com a pergunta. A orientação do Claude, o silêncio e um CI verde não são aprovação.
6. **Trabalhe numa branch `hermes/<assunto>` e assine como `Hermes Bot`.** O nome já vem configurado no git: não troque. O envio abre o pull request sozinho. Nunca envie para a `main`, nunca reescreva histórico enviado e nunca faça merge.
7. **Não mexa em `.github/`.** Se o CI precisar mudar, explique o motivo ao Thiago.
8. **Dependência nova entra na SPEC ou no PLAN,** com o motivo. Versões em `Cargo.lock`, que é versionado.
9. **Pare depois de 3 falhas iguais** e conte o que tentou. Não contorne um bloqueio, uma permissão negada ou um teste.
10. **Compilar é pesado aqui.** Rode um comando de compilação por vez, em segundo plano, e não aumente `CARGO_BUILD_JOBS`.

## Commands

> Phase TEST runs these by name. Without them the agent rediscovers the build on every cycle.

test: bash scripts/check.sh
lint: cargo fmt --all
build: cargo leptos build --release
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
