# Lessons Learned & Research

> Persistent repository for success patterns, technical research, and architecture decisions.
> Written at Phase END, when a cycle produced a lesson worth keeping. Read by `audit:`,
> which reports anything here that belongs in a skill instead.
> It holds the evidence and never the canon: a finding that became a rule goes up into the
> skill that owns that rule, and stays here only as the record of how it got there.
> It lives in the repository on purpose. A lesson written into the harness memory store instead
> is invisible to the team, to `audit:` and to git, and it does not survive the machine.
>
> **Entries.** One lesson per entry, with its date, the cycle that taught it, and its origin:
> `developer` (a person said it), `model` (the agent inferred it) or `tool` (a command measured
> it). A `model` entry is a hypothesis until a developer or a tool backs it.
> **Pruning.** At END, an entry whose reason no longer holds is deleted: the code it describes
> changed, the vocabulary it names is gone, or the canon now states it. Git keeps the history.
> **Promotion.** An entry becomes a rule in a skill or in `AGENTS.md` only by a developer's
> decision. Memory informs the next cycle; it never authorizes anything.

## Success Patterns

## Research Findings

- "O cargo-leptos não aceita --locked": a opção dele é --cargo-locked. (2026-12-09, feat: primeira entrega, tool)
- "O pacote do cargo-leptos tem uma pasta": extrair com --strip-components=1. (2026-12-09, feat: primeira entrega, tool)
- "Sem LEPTOS_SITE_ADDR o servidor escuta só dentro do container": na imagem, usar 0.0.0.0:8080. (2026-12-09, feat: primeira entrega, tool)
