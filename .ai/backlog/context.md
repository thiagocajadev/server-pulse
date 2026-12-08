# server-pulse: [what this project does in one sentence]

stack: declared in .ai/backlog/stack.md (run `land:` to populate)
pattern: [architecture pattern]
entry: [main entry point file]

## Commands

> Phase TEST runs these by name. Without them the agent rediscovers the build on every cycle.

test: bash scripts/check.sh
lint: cargo fmt --all
build: [command that produces the artifact, or `none`]
release: manual
bump: none
eol: lf

## Decisions

- Regras de segurança e de aprovação: `AGENTS.md`, Project Rules.

## Tooling (optional)

Pre-made scripts live in `.ai/kit/tooling/`. Not wired by default.
Ask the agent: "set up husky hooks", "wire the bump script".
See `.ai/kit/tooling/README.md` for inventory.

## Partner

Dev Partner is Thiago. Say "Oi, Thiago". Communication in Portuguese (pt-BR), simple words. Code in English.
