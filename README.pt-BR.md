<!-- prettier-ignore -->
<div align="center">
  <h1 align="center">server-pulse</h1>
  <p align="center">
    Um painel web somente leitura que mostra o uso de CPU e de memória ao vivo para quem roda um servidor Linux.<br>
    <a href="README.md">English version</a>
  </p>
  <a href="https://github.com/thiagocajadev/server-pulse/actions/workflows/ci.yml"><img src="https://img.shields.io/github/actions/workflow/status/thiagocajadev/server-pulse/ci.yml?branch=main&style=flat-square&logo=github&label=CI" alt="Status do CI" /></a>
  <a href="https://www.rust-lang.org"><img src="https://img.shields.io/badge/Rust-1.100-orange?style=flat-square&logo=rust" alt="Rust 1.100" /></a>
  <a href="https://github.com/tokio-rs/axum"><img src="https://img.shields.io/badge/Axum-0.8-blue?style=flat-square&logo=rust" alt="Axum 0.8" /></a>
  <a href="https://leptos.dev"><img src="https://img.shields.io/badge/Leptos-0.8-red?style=flat-square&logo=leptos" alt="Leptos 0.8" /></a>
  <a href="https://webassembly.org"><img src="https://img.shields.io/badge/WebAssembly-654FF0?style=flat-square&logo=webassembly" alt="WebAssembly" /></a>
</div>

<br>

Server Pulse é um pequeno painel web para quem roda um servidor Linux. Ele lê as métricas do sistema e mostra só o uso de CPU e o uso de memória, em porcentagem. Se você quer rodar o painel, leia [Como usar](#como-usar). Se você quer mudar o código, leia [Desenvolvimento](#desenvolvimento).

```mermaid
flowchart LR
    proc["/proc no servidor Linux"]
    loop["Lê a cada 5 segundos"]
    state["Guarda a última leitura na memória"]
    api["GET /api/health"]
    page["Página no navegador"]
    proc --> loop --> state --> api --> page
```

## Como usar

Você precisa de:

- Linux, porque o painel lê `/proc`.
- Rust instalado com [rustup](https://rustup.rs).
- Git.

Passos:

1. Clone o repositório:

   ```bash
   git clone https://github.com/thiagocajadev/server-pulse.git
   cd server-pulse
   ```

2. Instale o Rust. O comando lê a versão de `rust-toolchain.toml`:

   ```bash
   rustup toolchain install
   ```

3. Instale `cargo-leptos`:

   ```bash
   cargo install --locked cargo-leptos --version 0.3.11
   ```

4. Inicie o servidor:

   ```bash
   cargo leptos serve
   ```

5. Abra `http://127.0.0.1:3000` no navegador.

## O que você vê

A página tem dois cartões: CPU e Memória. Cada cartão mostra um de quatro estados.

| Estado | O que a página mostra |
| :----- | :------------------- |
| Carregando | Espaços reservados enquanto a primeira requisição acontece, ou enquanto o servidor ainda não tem uma leitura. |
| Ao vivo | A porcentagem atual de cada métrica. |
| Falha | O último valor conhecido e um aviso. |
| Sem dados | Traços e um aviso, quando a requisição falha e não existe valor anterior. |

## API

Uma rota: `GET /api/health`.

| Código | Quando acontece | Resposta |
| :----- | :-------------- | :------- |
| 200 | Há uma leitura disponível. | JSON com dois campos. |
| 503 | Nenhuma leitura foi coletada ainda. | Mensagem em texto simples. |
| 500 | O servidor falhou ao ler as métricas do sistema. | Mensagem em texto simples. |

Uma resposta 200 pode ser guardada por 5 segundos por caches compartilhados, como uma CDN. O navegador pergunta de novo a cada vez. Respostas de erro nunca são guardadas.

Exemplo de uma resposta 200:

```json
{
  "cpu_percent": 12.5,
  "memory_percent": 45.2
}
```

## Privacidade

- A API devolve só dois campos: `cpu_percent` e `memory_percent`.
- O servidor só lê `/proc` e não precisa de privilégios especiais.
- Ele não escreve no disco.
- Ele nunca mostra endereço IP, nome da máquina, processo, versão de programa ou porta do servidor.

## Desenvolvimento

Rode as verificações locais antes de enviar mudanças:

```bash
bash scripts/check.sh
```

Este comando checa a formatação, o lint e os testes. É o mesmo comando usado pelo CI.

O que cada arquivo de `src/` faz:

| Arquivo | Função |
| :------ | :----- |
| `main.rs` | Inicia o servidor Axum e o leitor em segundo plano. |
| `api.rs` | Serve `GET /api/health` com os três códigos de status. |
| `proc_reader.rs` | Lê o uso de CPU e de memória em `/proc`. |
| `types.rs` | Define o estado compartilhado e a resposta da API. |
| `app.rs` | Desenha a página e os quatro estados. |
| `panel.rs` | Decide o estado da página e formata os números. |
| `poll.rs` | Busca a API a cada 5 segundos no navegador. |
| `lib.rs` | Conecta os módulos para compilação de servidor e de navegador. |

## Situação

A primeira versão está em desenvolvimento. Ainda não há imagem de contêiner nem endereço público.

## Como é feito

Este projeto é um experimento. O código é escrito por um agente de IA, o Hermes Bot, usando [spec-driven-guide](https://github.com/thiagocajadev/spec-driven-guide). O trabalho acontece em tarefas pequenas. Outra IA revisa cada mudança, e uma pessoa aprova antes de ela entrar na branch `main`.
