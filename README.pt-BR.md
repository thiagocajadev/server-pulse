<!-- prettier-ignore -->
<div align="center">
  <h1 align="center">server-pulse</h1>
  <p align="center">
    Um painel web somente leitura que mostra o uso de um servidor Linux ao vivo, só em porcentagem.<br>
    <a href="README.md">English version</a>
  </p>
  <a href="https://github.com/thiagocajadev/server-pulse/actions/workflows/ci.yml"><img src="https://img.shields.io/github/actions/workflow/status/thiagocajadev/server-pulse/ci.yml?branch=main&style=flat-square&logo=github&label=CI" alt="Status do CI" /></a>
  <a href="https://www.rust-lang.org"><img src="https://img.shields.io/badge/Rust-1.100-orange?style=flat-square&logo=rust" alt="Rust 1.100" /></a>
  <a href="https://github.com/tokio-rs/axum"><img src="https://img.shields.io/badge/Axum-0.8-blue?style=flat-square&logo=rust" alt="Axum 0.8" /></a>
  <a href="https://leptos.dev"><img src="https://img.shields.io/badge/Leptos-0.8-red?style=flat-square&logo=leptos" alt="Leptos 0.8" /></a>
  <a href="https://webassembly.org"><img src="https://img.shields.io/badge/WebAssembly-654FF0?style=flat-square&logo=webassembly" alt="WebAssembly" /></a>
</div>

<br>

Server Pulse é um pequeno painel web para quem roda um servidor Linux. Ele lê as métricas do sistema e mostra CPU, memória, núcleos, carga, disco e a última hora da CPU, só em porcentagem. Se você quer rodar o painel, leia [Como usar](#como-usar). Se você quer mudar o código, leia [Desenvolvimento](#desenvolvimento).

```mermaid
flowchart LR
    proc["/proc no servidor Linux"]
    loop["Lê a cada 5 segundos"]
    state["Guarda a última leitura e as médias da última hora"]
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

- **Topo:** o status ao vivo, com a idade da última leitura, o botão de pausar, o menu de tema (Sistema, Claro, Escuro e Alto contraste) e o Sobre. A página também pausa sozinha enquanto a aba está escondida.
- **Resumo:** uma frase, nesta ordem de prioridade: sem conexão, CPU alta (acima de 80% em metade do último minuto), memória alta (acima de 85%) ou tudo tranquilo.
- **Seis cartões:**
  - CPU, com o gráfico de 5 minutos, a linha de 80%, a tendência, o pico e a média;
  - Memória, numa rosca e numa barra com o uso, o cache e o livre;
  - Por núcleo, e a CPU usada pela nuvem (steal);
  - Carga média de 1, 5 e 15 minutos, em % dos núcleos;
  - Disco, e há quantos dias inteiros o servidor está ligado;
  - A última hora num mapa de calor, um quadrado por minuto.

O gráfico, o pico e a média começam quando a página abre e ficam só no navegador. O mapa de calor vem do servidor.

Antes da primeira leitura, os cartões guardam o lugar com espaços reservados. Quando uma requisição falha, a página mantém os últimos valores e avisa.

## API

Uma rota: `GET /api/health`.

| Código | Quando acontece | Resposta |
| :----- | :-------------- | :------- |
| 200 | Há uma leitura disponível. | JSON com os nove campos abaixo. |
| 503 | Nenhuma leitura foi coletada ainda. | Mensagem em texto simples. |
| 500 | O servidor falhou ao ler as métricas do sistema. | Mensagem em texto simples. |

Uma resposta 200 pode ser guardada por 5 segundos por caches compartilhados, como uma CDN. O navegador pergunta de novo a cada vez. Respostas de erro nunca são guardadas.

Todo valor é uma porcentagem de 0 a 100, exceto onde indicado.

| Campo | De onde vem | Observação |
| :---- | :---------- | :--------- |
| `cpu_percent` | `/proc/stat` | CPU em uso |
| `cpu_cores_percent` | `/proc/stat` | lista, uma por núcleo |
| `cpu_steal_percent` | `/proc/stat` | CPU usada pela nuvem |
| `memory_percent` | `/proc/meminfo` | memória em uso |
| `memory_cache_percent` | `/proc/meminfo` | memória em cache |
| `load_percent` | `/proc/loadavg` | `m1`, `m5` e `m15`, em % dos núcleos; pode passar de 100 |
| `disk_percent` | `statvfs` de `/` | disco em uso |
| `uptime_days` | `/proc/uptime` | dias inteiros, arredondado para baixo |
| `cpu_minutes` | memória do servidor | até 60 médias por minuto, a mais antiga primeiro; começa vazia quando o servidor reinicia |

Exemplo de uma resposta 200:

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

## Privacidade

- A API devolve só os nove campos acima, todos em porcentagem ou em dias inteiros. Nada em GB, nenhum total, nenhum nome.
- O servidor só lê `/proc` e o tamanho de `/`, e não precisa de privilégios especiais.
- Ele não escreve no disco.
- Ele nunca mostra endereço IP, nome da máquina, processo, versão de programa ou porta do servidor.

## Segurança

- Toda resposta leva `X-Content-Type-Options`, `Referrer-Policy`, `Permissions-Policy`, `X-Frame-Options`, `Cross-Origin-Opener-Policy` e `Cross-Origin-Resource-Policy`, e nenhum cabeçalho `Server`.
- Cada página leva uma Content Security Policy com um nonce daquela resposta, por enquanto como `Content-Security-Policy-Report-Only`. A página não tem estilo inline, então a política pode proibi-lo.
- O corpo de uma requisição tem no máximo 1 KB, uma requisição dura no máximo 10 segundos, e acima de 64 requisições ao mesmo tempo o servidor responde 503 na hora.
- A imagem do contêiner é [distroless](https://github.com/GoogleContainerTools/distroless) `cc-debian13`, roda como `nonroot` e se confere com `server-pulse --healthcheck`, sem shell nem curl dentro.

## Desenvolvimento

Rode as verificações locais antes de enviar mudanças:

```bash
bash scripts/check.sh
```

Este comando checa a formatação, o lint e os testes. É o mesmo comando usado pelo CI.

O que cada arquivo de `src/` faz:

| Arquivo | Função |
| :------ | :----- |
| `main.rs` | Inicia o servidor Axum e o leitor em segundo plano, ou roda a checagem de saúde. |
| `api.rs` | Serve `GET /api/health` com os três códigos de status. |
| `proc_reader.rs` | Lê `/proc` e o disco, e guarda as médias da última hora. |
| `types.rs` | Define o estado compartilhado e a resposta da API. |
| `security.rs` | Põe os cabeçalhos de segurança, os limites e a Content Security Policy. |
| `healthcheck.rs` | Pergunta `/api/health` ao servidor em execução, para o contêiner. |
| `app.rs` | Desenha a página: topo, resumo, cartões e Sobre. |
| `panel.rs` | Decide o estado da página, o resumo, o gráfico e o formato dos números. |
| `theme.rs` | Os quatro temas, e onde o navegador guarda a escolha. |
| `poll.rs` | Busca a API a cada 5 segundos no navegador, e pausa. |
| `icons.svg` | Os ícones Lucide usados na página, num sprite só. |
| `lib.rs` | Conecta os módulos para compilação de servidor e de navegador. |

## Situação

A imagem do contêiner é montada pelo CI. O painel ainda não tem endereço público.

## Créditos e licenças

- Fontes: [Space Grotesk](https://github.com/floriankarsten/space-grotesk) e [Manrope](https://github.com/googlefonts/manrope), sob a SIL Open Font License 1.1. Elas vão junto com a página, em `public/fonts`.
- Ícones: [Lucide](https://lucide.dev), sob a licença ISC. Alguns vêm do [Feather](https://feathericons.com), sob a licença MIT.
- Os textos completos das licenças estão em [`licenses/`](licenses).

## Como é feito

Este projeto é um experimento com agentes de IA, usando [spec-driven-guide](https://github.com/thiagocajadev/spec-driven-guide). A Hermes, um agente de IA, escreveu o servidor, o visual novo, o topo, a pausa e os temas, em tarefas pequenas revisadas pelo Claude. O Claude escreveu o resto da página e o hardening. Uma pessoa aprova cada mudança antes de ela entrar na branch `main`.
