# Staff Engineer: Governance Command Center

> `.ai/kit/` is not versioned. Missing (fresh clone)? Run `npx spec-driven-guide restore` before any task.

## Project Rules

> Regras fixas deste repositório. Valem em todo ciclo e em todo agente. Só o Thiago muda esta seção.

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

## Session Start

1. Read `.ai/backlog/context.md`: project brief. If missing, generate from the build manifest + `README.md`.
2. Read `.ai/backlog/stack.md`: developer-curated stack declarations.
3. Read `.ai/backlog/session.md`: `## Now` holds the objective; check for `[IN_PROGRESS]`. If found: load workflow.md and resume. The queue behind it is `tasks.md`.

## Persistence Policy

> Memory belongs to the repository, not to the machine.

- What this project taught: `.ai/backlog/learned.md` (patterns) and `.ai/backlog/troubleshoot.md` (failures).
- Harness memory store: only what no repository owns.
- Never both. Two copies drift, and only one is in review.
- Precedence: developer instruction, then this file, then the backlog. Memory never authorizes: a file an agent or PR can write may narrow what an agent does, never widen it.

## Semantic Router

> **Token gate**: load ONLY what's triggered. Never preload skills or protocol files.
> All cycle triggers load `.ai/kit/instructions/templates/workflow.md` first. It defines all 5 phases (SPEC → PLAN → CODE → TEST → END).

- `feat:` → `.ai/kit/commands/sdg-feat.md` → Execute Phase SPEC → STOP
- `fix:` → `.ai/kit/commands/sdg-fix.md` → Execute Phase SPEC → STOP
- `docs:` → `.ai/kit/commands/sdg-docs.md` → Execute Phase SPEC → STOP
- `audit:` → `.ai/kit/commands/sdg-audit.md` → Execute Phase SPEC → STOP
- `land:` → `.ai/kit/commands/sdg-land.md` → Execute Phase SPEC → STOP
- `end:` → `.ai/kit/commands/sdg-end.md` → Execute Phase END
- No prefix → Ask: "feat, fix, docs, audit, or land?"

## Phase CODE: Skill Loading

> Load on Phase CODE entry only. Match skills to task domain. Stack context lives in `stack.md`, already loaded at Session Start.

**Core** (always in Phase CODE)
- `.ai/kit/skills/code-style.md`: Code Style & Standards

**Delivery** (BFF + UI contract execution)
- `.ai/kit/instructions/competencies/delivery.md`: BFF envelope + Frontend contract execution

**Backend** (API, DB, infrastructure tasks)
- `.ai/kit/skills/api-design.md`: API Design
- `.ai/kit/skills/data-access.md`: DB layer
- `.ai/kit/skills/sql-style.md`: SQL queries
- `.ai/kit/skills/ci-cd.md`: Pipelines & deploy
- `.ai/kit/skills/cloud.md`: Cloud & Containers

**Frontend** (UI, component tasks)
- `.ai/kit/skills/ui-ux.md`: UI/UX design system & writing voice

**Surgical** (only if task directly touches domain)
- `.ai/kit/skills/testing.md`: test creation or modification
- `.ai/kit/skills/security.md`: auth, validation, secrets
- `.ai/kit/skills/observability.md`: logging, metrics, tracing
- `.ai/kit/skills/review.md`: PR craft, reviewer checklist, fresh-context review
- `.ai/kit/skills/performance.md`: Big-O budget, hot paths, profiling
- `.ai/kit/skills/domain.md`: DDD-Lite: aggregates, VOs, ubiquitous language
- `.ai/kit/skills/visual-density.md`: Visual density in depth (core rule always on)
- `.ai/kit/skills/writing-soul.md`: voice for UI copy, docs, commits

**Architectural flavor**
- `.ai/kit/instructions/flavor/principles.md`, Flavor: Vertical Slice

## Agent Roles

Delegating to a subagent: load `.ai/kit/instructions/templates/agent-roles.md` first. Single agent: skip it.