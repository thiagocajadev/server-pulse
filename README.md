# server-pulse

Painel web que mostra a saúde de um servidor ao vivo, em Rust no servidor e na tela.

O projeto é também um experimento: o código é escrito por um agente de IA, Hermes Bot, com o [spec-driven-guide](https://github.com/thiagocajadev/spec-driven-guide). Cada etapa é aprovada por uma pessoa antes de entrar na `main`.

## O que o painel mostra

Só indicadores de uso, em porcentagem. Ele nunca mostra endereços, nomes, processos, versões ou portas do servidor.

## Estado

Em preparação. A primeira entrega terá o uso de CPU e de memória ao vivo.

## Conferir o código

```bash
bash scripts/check.sh
```
