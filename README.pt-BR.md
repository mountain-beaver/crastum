<sub><a href="README.md">English</a> · <a href="README.ru.md">Русский</a> · <a href="README.zh-CN.md">简体中文</a> · <a href="README.es.md">Español</a> · <b>Português (Brasil)</b></sub>

<h1><picture><source media="(prefers-color-scheme: dark)" srcset="docs/media/title-pt-BR-dark.svg"><img src="docs/media/title-pt-BR-light.svg" alt="Crastum. O tutor de IA que testa você amanhã." width="100%"></picture></h1>

Faça perguntas à IA que você já usa por meio do Claude Code, do Codex, do Gemini CLI, do Ollama ou de uma chave de API. O Crastum transforma a resposta em uma tarefa curta e traz essa tarefa de volta antes que você esqueça.

<a href="https://mountain-beaver.github.io/crastum/"><picture><source media="(prefers-color-scheme: dark)" srcset="docs/media/demo-pt-BR-dark.svg"><img src="docs/media/demo-pt-BR-light.svg" alt="Abrir a demo web"></picture></a>&nbsp; <a href="#instalar"><picture><source media="(prefers-color-scheme: dark)" srcset="docs/media/download-pt-BR-dark.svg"><img src="docs/media/download-pt-BR-light.svg" alt="Baixar"></picture></a>

<p><picture><source media="(prefers-color-scheme: dark)" srcset="docs/media/hero-dark.webp"><img src="docs/media/hero-light.webp" alt="A altura da cabine é o seno: uma roda-gigante gira de 40 para 140 graus e a cabine para na mesma altura. Hoje, ele pergunta a você: qual ângulo tem o mesmo seno que 40 graus? 140 graus, correto. Amanhã, pergunta de novo, sem nada preenchido." width="100%"></picture></p>

<sub>Títulos no vídeo: "A altura da cabine é o seno." "Hoje, ele pergunta a você." "Amanhã, pergunta de novo."</sub>

**Repare na cabine.** No final desta página, você vai responder a uma pergunta sobre ela.

O Crastum é um aplicativo de computador gratuito e de código aberto, feito para funcionar no seu dispositivo, para Linux, macOS e Windows. A demo web roda os tópicos integrados no seu navegador, sem conta e sem chave de IA.

## A compreensão vai diminuindo depois que você fecha o chat

Em um experimento de campo com quase mil estudantes do ensino médio, parte deles praticou com o GPT-4. Depois o acesso foi retirado. O estudo testou outro software: nenhum efeito do Crastum foi medido.

<p><picture><source media="(prefers-color-scheme: dark)" srcset="docs/media/study-pt-BR-dark.svg"><img src="docs/media/study-pt-BR-light.svg" alt="Notas comparadas às dos estudantes que nunca tiveram acesso ao GPT-4. GPT-4 puro: 48% mais altas com acesso e 17% mais baixas após a retirada. GPT-4 com proteções: 127% mais altas com acesso, dano reduzido em grande parte após a retirada." width="100%"></picture></p>

<sub>Notas comparadas às dos estudantes que nunca tiveram acesso. <a href="https://doi.org/10.1073/pnas.2422633122">Bastani et al., PNAS 122(26), 2025</a>. É por causa desse resultado que o app pede para você resolver algo por conta própria e pergunta de novo mais tarde.</sub>

## O que o Crastum faz a respeito

**Explica, e você pode mexer na explicação.** As respostas chegam em fluxo contínuo com fórmulas, tabelas e código, às vezes com um gráfico, um diagrama ou um modelo interativo que você pode mover. Salve as partes úteis nas notas do tópico.

**Faz perguntas a você.** De uma a três tarefas curtas, montadas a partir da sua conversa. Quando a tarefa tem uma resposta inequívoca, quem corrige é o app no seu computador, não a IA que ensinou você. Quando a tarefa pede para explicar com as suas palavras, o modelo de IA avalia e o app marca isso como AI check.

**Volta mais tarde.** As tarefas corrigidas no seu computador retornam em um cronograma (FSRS-6). Errou uma, ela volta antes. Se você resolver sem ajuda, ela demora mais para voltar.

## Comece sem IA

Sete tópicos (seno, parábola, inclinação, movimento harmônico, lei de Ohm, busca binária, potências de dois) e um laboratório de sólidos 3D já vêm integrados. No app desktop, eles não precisam de conta, chave nem rede.

<p><picture><source media="(prefers-color-scheme: dark) and (max-width: 600px)" srcset="docs/media/models-phone-dark.webp"><source media="(max-width: 600px)" srcset="docs/media/models-phone-light.webp"><source media="(prefers-color-scheme: dark)" srcset="docs/media/models-dark.webp"><img src="docs/media/models-light.webp" width="100%" alt="Dois dos modelos interativos integrados: um cilindro cortado por um plano e o movimento harmônico como um ponto que gira"></picture></p>

<details>
<summary><b>Tudo o que funciona sem um modelo de IA</b></summary>

Você não precisa de conta nem de chave de API para usar:

- os sete tópicos integrados e suas tarefas, corrigidas no seu computador;
- os modelos interativos, incluindo a roda-gigante do seno e o laboratório de sólidos 3D;
- um pequeno tutor com roteiro nos tópicos integrados (ele lê apenas inglês);
- a fila de revisão, o plano e o mapa de estudos, notas e backups.

Tudo isso funciona sem rede no app desktop. Perguntas livres e verificações criadas a partir de uma conversa precisam de um modelo de IA.

</details>

## Depois traga o seu

Claude Code, Codex CLI, Gemini CLI, Ollama ou uma chave de API. Sem conta no Crastum, sem análise de uso e sem servidores nossos.

<details>
<summary><b>Ver uma conversa no app</b></summary>

<p><picture><source media="(prefers-color-scheme: dark)" srcset="docs/media/chat-dark.png"><img src="docs/media/chat-light.png" alt="Uma conversa no Crastum: uma pergunta sobre 30 e 150 graus, a explicação com uma fórmula e o círculo unitário interativo" width="100%"></picture></p>

</details>

<details>
<summary><b>Conectar um modelo</b></summary>

Abra Settings > AI & Tutor.

| Opção | O que você precisa |
|---|---|
| Claude Code, Codex CLI, Gemini CLI | O programa instalado e com login feito (`claude`, `codex`, `gemini`). O Crastum procura o programa e oferece a opção de conectá-lo. |
| Outro programa | Uma CLI personalizada: escolha o programa; a pergunta vai para a entrada padrão dele. |
| Ollama | O Ollama rodando neste computador com um modelo baixado. |
| Chave de API | Gemini AI Studio, Anthropic, OpenAI, OpenRouter ou qualquer servidor com a API de chat completions. |

Com uma CLI, o Crastum executa o programa oficial que você instalou, usando o seu próprio login, e valem os termos do respectivo provedor.

</details>

<details>
<summary><b>O que sai do seu computador, e quando</b></summary>

Não há conta, análise de uso nem servidores nossos. Os dados saem do seu computador apenas nestes casos.

| Para onde | O quê | Quando |
|---|---|---|
| O modelo de IA que você conecta | Sua pergunta, a conversa e anexos. A verificação de uma resposta com as suas palavras também envia a tarefa e essa resposta. | Quando você usa um modelo. Por padrão, respostas do chat e verificações de entendimento são enviadas sem perguntar; para cada provedor, você pode configurar o app para pedir confirmação uma vez por tópico ou a cada envio. |
| Seu próprio bucket | Cópias criptografadas dos seus dados. O armazenamento ainda vê tamanhos de arquivo, horários e IDs de dispositivo. | Apenas enquanto a sincronização estiver ligada. |
| GitHub | Uma requisição para saber o número da versão mais recente. Ela identifica apenas o app; o GitHub vê seu endereço IP, como em qualquer requisição. | Uma vez ao iniciar. Desligue em Settings > Privacy & About; assim, só acontece quando você clicar em Check now. |

Links em que você clica abrem no seu navegador ou programa de e-mail.

Seus dados ficam em um único banco SQLite com seus backups e logs:

- Linux: `~/.local/share/crastum/` (ou em `$XDG_DATA_HOME`)
- macOS: `~/Library/Application Support/crastum/`
- Windows: `%APPDATA%\crastum\`

O banco de dados e os backups não são criptografados no disco. Chaves de API não ficam neles: ficam na memória até você fechar o Crastum, ou no chaveiro do sistema se você concordar com isso.

A demo web mantém o que você digita no seu navegador. Ela não se conecta a nenhum modelo, não tem sincronização e não verifica novas versões.

Como o app é protegido e como reportar um problema: [SECURITY.md](SECURITY.md).

</details>

<details>
<summary><b>Sincronize entre seus computadores usando seu próprio bucket</b></summary>

Você pode conectar seu próprio bucket compatível com S3 (Cloudflare R2 ou outro). Tudo é criptografado no seu computador antes do envio, com uma frase-senha que nunca é salva e não pode ser recuperada.

Sincronizado: tópicos, mensagens, notas, tarefas concluídas e histórico de revisão, lições geradas e algumas preferências. Não sincronizado: tarefas inacabadas, rascunhos, provas e verificações, planos, modelos e chaves. Detalhes: [docs/sync.md](docs/sync.md).

</details>

## Instalar

Baixe o arquivo para o seu sistema em [Releases](https://github.com/mountain-beaver/crastum/releases). Os instaladores não são notarizados nem assinados com certificado pago, então o sistema avisa na primeira vez. Expanda a seção do seu sistema operacional abaixo para ver como prosseguir.

<details>
<summary><b>Linux (x86_64)</b></summary>

Debian e Ubuntu: `sudo apt install ./Crastum_*.deb`.

AppImage: `chmod +x Crastum_*.AppImage`, depois execute. Ele é compilado no Ubuntu 22.04 e precisa da glibc desse sistema ou mais recente.

</details>

<details>
<summary><b>macOS 12 ou mais recente, Intel e Apple silicon</b></summary>

Abra o dmg e arraste o Crastum para Aplicativos (Applications). O app tem apenas assinatura ad-hoc, então o macOS bloqueia no início. Tente abri-lo e depois escolha Abrir Mesmo Assim em Ajustes do Sistema > Privacidade e Segurança, ou remova a marca de download no terminal:

```sh
xattr -cr /Applications/Crastum.app
```

</details>

<details>
<summary><b>Windows</b></summary>

Execute o `-setup.exe` (instala apenas para o seu usuário) ou o `.msi`. Quando o SmartScreen aparecer, escolha Mais informações e depois Executar assim mesmo. Se o runtime do WebView2 estiver ausente, o instalador faz o download.

</details>

<details>
<summary><b>Verificar o download antes</b></summary>

Baixe também `SHA256SUMS` em [Releases](https://github.com/mountain-beaver/crastum/releases). Na pasta com os dois arquivos, execute:

```sh
sha256sum --ignore-missing -c SHA256SUMS        # Linux
shasum -a 256 --ignore-missing -c SHA256SUMS    # macOS
```

No Windows, execute `Get-FileHash .\<file> -Algorithm SHA256` no PowerShell e compare o resultado com a linha correspondente em `SHA256SUMS`.

</details>

<details>
<summary><b>Compilar a partir do código-fonte</b></summary>

#### Sem Nix

Você precisa de [rustup](https://rustup.rs) 1.28 ou mais recente, Node 26, pnpm 12.9.0, `bash` e os pacotes de sistema do Tauri 2.

- Debian ou Ubuntu:

  ```sh
  sudo apt install build-essential curl file pkg-config libwebkit2gtk-4.1-dev \
    libgtk-3-dev libsoup-3.0-dev libdbus-1-dev librsvg2-dev libssl-dev libxdo-dev \
    patchelf xdg-utils
  ```

  Para outras distribuições, veja os [pré-requisitos do Tauri](https://v2.tauri.app/start/prerequisites/).
- macOS: `xcode-select --install`.
- Windows: Microsoft C++ Build Tools, WebView2 e Git for Windows (veja os [pré-requisitos do Tauri](https://v2.tauri.app/start/prerequisites/)). Rode os comandos no Git Bash e confirme que o `bash` no seu PATH é o do Git, não o do WSL. Clone com `git clone -c core.autocrlf=false -c core.eol=lf` para que os arquivos não sejam convertidos.

Depois:

```sh
git clone https://github.com/mountain-beaver/crastum.git
cd crastum
rustup toolchain install          # the version pinned in rust-toolchain.toml
npm install --global pnpm@12.9.0
cargo install tauri-cli --version "^2.13.0" --locked
pnpm --dir ui install --frozen-lockfile
cd desktop
cargo tauri build                 # installers in ../target/release/bundle/
```

A demo web e os testes da interface também precisam de `cargo install wasm-bindgen-cli --version 0.2.130 --locked`, exatamente nessa versão. Depois, `pnpm --dir ui dev` a partir da raiz do repositório serve a demo em <http://localhost:5173>.

#### Com Nix (x86_64 Linux)

```sh
./crastum            # builds what changed, then starts Crastum
./crastum --check    # builds and checks the app without opening a window
```

O script entra sozinho no dev shell do [flake.nix](flake.nix).

</details>

## Antes de confiar nele

- A versão 0.1 é um lançamento inicial de um projeto pequeno. Ainda há pontos a melhorar. Mantenha backups.
- Os builds de Windows e macOS não foram testados manualmente.
- O conteúdo das lições integradas e o tutor com roteiro existem apenas em inglês. A interface está em inglês e russo, e um modelo conectado responde no idioma em que você escrever.
- Codex CLI e Gemini CLI foram verificados apenas sem login: uma resposta completa deles ainda não foi verificada.
- A opção de chaveiro do sistema foi testada com um substituto, não com um chaveiro real.

Veja [CHANGELOG.md](CHANGELOG.md) e [CONTRIBUTING.md](CONTRIBUTING.md).

<details>
<summary><b>Mapa do repositório</b></summary>

| Caminho | Conteúdo |
|---|---|
| [crates/core](crates/core) | `atlas-core`: tarefas, correção, agendamento. Sem E/S. |
| [crates/store](crates/store) | Armazenamento SQLite e backups. |
| [crates/sync](crates/sync) | Criptografia e cliente S3 para sincronização. |
| [crates/tutor](crates/tutor) | Adaptadores de modelos de IA, consentimento e verificações de saída. |
| [crates/web](crates/web) | Wrapper WebAssembly para a demo web. |
| [desktop](desktop) | O app Tauri 2. |
| [ui](ui) | A interface em Svelte e TypeScript. |
| [packs](packs) | Os tópicos integrados. |
| [reference](reference) | O protótipo original em navegador e os contratos de dados usados pelos testes. |
| [docs](docs) | Notas técnicas, por exemplo [development](docs/development.md), [tutor](docs/tutor.md) e [storage](docs/storage.md). |

</details>

## Ainda lembra da roda-gigante?

<p><img src="docs/media/wheel.webp" width="240" alt="A roda-gigante ao entardecer"></p>

Qual ângulo tem o mesmo seno que 40°? Sem rolar para cima.

<details>
<summary><b>220°</b></summary>

Não é esse. Em 220° a cabine está abaixo do eixo, então o seno é negativo. Procure a mesma altura do outro lado da roda e escolha de novo.

</details>
<details>
<summary><b>140°</b></summary>

Correto. Em 40° e em 140° a cabine fica na mesma altura, uma vez de cada lado.

<p><img src="docs/media/answer.webp" width="100%" alt="O círculo unitário no Crastum: os pontos em 40 e 140 graus ficam na mesma linha horizontal, seno de aproximadamente 0,64"></p>

</details>
<details>
<summary><b>320°</b></summary>

Não é esse. Em 320° a cabine está abaixo do eixo, então o seno é negativo. Procure a mesma altura do outro lado da roda e escolha de novo.

</details>

Se você precisou pensar por um segundo, é para esse segundo que o Crastum existe. **[Gire a roda no navegador](https://mountain-beaver.github.io/crastum/)**, ou [instale o app](#instalar) e pergunte sobre algo que você queira guardar.

---

<sub>As imagens mostram o app real; a verificação que aparece nelas é texto de exemplo de um modelo de teste. O Crastum antes se chamava Atlas, e os crates em Rust ainda carregam o prefixo <code>atlas-</code>. Licença: MIT OR Apache-2.0, à sua escolha: <a href="LICENSE-MIT">LICENSE-MIT</a>, <a href="LICENSE-APACHE">LICENSE-APACHE</a>. Bibliotecas, fontes e ícones têm licenças próprias; o app lista todas em Settings &gt; Privacy &amp; About.</sub>
