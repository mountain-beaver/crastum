<sub><a href="README.md">English</a> · <a href="README.ru.md">Русский</a> · <a href="README.zh-CN.md">简体中文</a> · <b>Español</b> · <a href="README.pt-BR.md">Português (Brasil)</a></sub>

<h1><picture><source media="(prefers-color-scheme: dark)" srcset="docs/media/title-es-dark.svg"><img src="docs/media/title-es-light.svg" alt="Crastum. El tutor de IA que te pone a prueba mañana." width="100%"></picture></h1>

Pregunta a la IA que ya usas a través de Claude Code, Codex, Gemini CLI, Ollama o una clave API. Crastum convierte la respuesta en un ejercicio breve y vuelve a traértelo antes de que lo olvides.

<a href="https://mountain-beaver.github.io/crastum/"><picture><source media="(prefers-color-scheme: dark)" srcset="docs/media/demo-es-dark.svg"><img src="docs/media/demo-es-light.svg" alt="Abrir la demo web"></picture></a>&nbsp; <a href="#instalar"><picture><source media="(prefers-color-scheme: dark)" srcset="docs/media/download-es-dark.svg"><img src="docs/media/download-es-light.svg" alt="Descargar"></picture></a>

<p><picture><source media="(prefers-color-scheme: dark)" srcset="docs/media/hero-dark.webp"><img src="docs/media/hero-light.webp" alt="La altura de la cabina es el seno: una rueda gigante gira de 40 a 140 grados y la cabina se detiene a la misma altura. Hoy te pregunta: ¿qué ángulo tiene el mismo seno que 40 grados? 140 grados, correcto. Mañana vuelve a preguntar, sin nada rellenado." width="100%"></picture></p>

<sub>Títulos del clip: «La altura de la cabina es el seno.» «Hoy te pregunta.» «Mañana vuelve a preguntar.»</sub>

**Fíjate en la cabina.** Al final de esta página encontrarás una pregunta sobre ella.

Crastum es una aplicación de escritorio gratuita, de código abierto y pensada para funcionar en tu equipo, para Linux, macOS y Windows. La demo web ejecuta los temas integrados en tu navegador, sin cuenta y sin clave de IA.

## Lo entendido se desvanece al cerrar el chat

En un experimento de campo con casi mil estudiantes de secundaria, una parte practicó con GPT-4. Luego se lo quitaron. El estudio probó otro software: no se ha medido ningún efecto de Crastum.

<p><picture><source media="(prefers-color-scheme: dark)" srcset="docs/media/study-es-dark.svg"><img src="docs/media/study-es-light.svg" alt="Calificaciones comparadas con las de los estudiantes que nunca tuvieron acceso a GPT-4. GPT-4 normal: un 48 % más altas mientras lo tenían y un 17 % más bajas tras quitárselo. GPT-4 con protecciones: un 127 % más altas mientras lo tenían, daño mitigado en gran parte tras quitárselo." width="100%"></picture></p>

<sub>Calificaciones comparadas con las de los estudiantes que nunca tuvieron acceso. <a href="https://doi.org/10.1073/pnas.2422633122">Bastani et al., PNAS 122(26), 2025</a>. Por este resultado, la aplicación te pide resolver algo por tu cuenta y vuelve a preguntarte más adelante.</sub>

## Qué hace Crastum al respecto

**Explica, y puedes tocar la explicación.** Las respuestas llegan en flujo continuo con fórmulas, tablas y código, a veces con una gráfica, un diagrama o un modelo interactivo que puedes mover. Guarda lo que te sirva en las notas del tema.

**Te hace preguntas.** De uno a tres ejercicios breves creados a partir de tu conversación. Si el ejercicio tiene una respuesta inequívoca, la corrige la aplicación en tu equipo, no la IA que te explicó el tema. Cuando tienes que explicar algo con tus propias palabras, el modelo de IA evalúa tu respuesta y la aplicación lo marca como AI check.

**Vuelve más adelante.** Los ejercicios corregidos en tu equipo regresan según un calendario de repaso (FSRS-6). Si fallas uno, vuelve antes. Si lo resuelves sin ayuda, tarda más en volver.

## Empieza sin IA

Incluye siete temas integrados (seno, parábola, pendiente, movimiento armónico, ley de Ohm, búsqueda binaria, potencias de dos) y un laboratorio de sólidos 3D. En la aplicación de escritorio no requieren cuenta, clave ni conexión.

<p><picture><source media="(prefers-color-scheme: dark) and (max-width: 600px)" srcset="docs/media/models-phone-dark.webp"><source media="(max-width: 600px)" srcset="docs/media/models-phone-light.webp"><source media="(prefers-color-scheme: dark)" srcset="docs/media/models-dark.webp"><img src="docs/media/models-light.webp" width="100%" alt="Dos de los modelos interactivos integrados: un cilindro cortado por un plano y el movimiento armónico como un punto que gira"></picture></p>

<details>
<summary><b>Todo lo que funciona sin un modelo de IA</b></summary>

No necesitas cuenta ni clave API para usar:

- los siete temas integrados y sus ejercicios, corregidos en tu equipo;
- los modelos interactivos, incluidos la rueda gigante del seno y el laboratorio de sólidos 3D;
- un pequeño tutor que sigue un guion en los temas integrados (solo entiende inglés);
- la cola de repaso, el plan y el mapa de estudio, las notas y las copias de seguridad.

Todo esto funciona sin conexión en la aplicación de escritorio. Las preguntas libres y las comprobaciones creadas a partir de una conversación requieren un modelo de IA.

</details>

## Luego conecta el tuyo

Claude Code, Codex CLI, Gemini CLI, Ollama o una clave API. Sin cuenta de Crastum, sin analíticas y sin servidores nuestros.

<details>
<summary><b>Ver una conversación en la aplicación</b></summary>

<p><picture><source media="(prefers-color-scheme: dark)" srcset="docs/media/chat-dark.png"><img src="docs/media/chat-light.png" alt="Una conversación en Crastum: una pregunta sobre 30 y 150 grados, la explicación con una fórmula y el círculo unitario interactivo" width="100%"></picture></p>

</details>

<details>
<summary><b>Conectar un modelo</b></summary>

Abre Settings > AI & Tutor.

| Opción | Qué necesitas |
|---|---|
| Claude Code, Codex CLI, Gemini CLI | El programa instalado y con sesión iniciada (`claude`, `codex`, `gemini`). Crastum lo busca y te ofrece conectarlo. |
| Otro programa | Un CLI personalizado: elige el programa y la pregunta se enviará por su entrada estándar. |
| Ollama | Ollama ejecutándose en este equipo con un modelo descargado. |
| Clave API | Gemini AI Studio, Anthropic, OpenAI, OpenRouter o cualquier servidor compatible con la API de chat completions. |

Con un CLI, Crastum ejecuta el programa oficial que instalaste bajo tu propia sesión, y se aplican las condiciones de su proveedor.

</details>

<details>
<summary><b>Qué sale de tu equipo y cuándo</b></summary>

No hay cuenta, ni analíticas, ni servidores nuestros. Los datos solo salen de tu equipo en estos casos.

| Destino | Qué | Cuándo |
|---|---|---|
| El modelo de IA que conectas | Tu pregunta, la conversación y los archivos adjuntos. Al revisar una respuesta con tus propias palabras, también se envían el ejercicio y esa respuesta. | Cuando usas un modelo. Por defecto las respuestas del chat y las comprobaciones de comprensión se envían sin preguntar; en cada proveedor puedes cambiarlo para que pregunte una vez por tema o siempre. |
| Tu propio bucket | Copias cifradas de tus datos. El almacenamiento sigue viendo tamaños de archivo, fechas e identificadores de dispositivo. | Solo mientras la sincronización está activada. |
| GitHub | Una petición para consultar el número de la última versión. Solo incluye el nombre de la aplicación; GitHub ve tu dirección IP, como en cualquier petición. | Una vez al iniciar. Puedes desactivarlo en Settings > Privacy & About; entonces solo ocurre cuando pulsas Check now. |

Los enlaces que abres se cargan en tu navegador o cliente de correo.

Tus datos se guardan en una sola base de datos SQLite junto con sus copias de seguridad y registros:

- Linux: `~/.local/share/crastum/` (o bajo `$XDG_DATA_HOME`)
- macOS: `~/Library/Application Support/crastum/`
- Windows: `%APPDATA%\crastum\`

La base de datos y las copias de seguridad no están cifradas en disco. Las claves API no se guardan ahí: permanecen en memoria hasta que cierras Crastum, o en el llavero del sistema si lo aceptas.

La demo web guarda lo que escribes en tu navegador. No se conecta a ningún modelo, no tiene sincronización y no busca nuevas versiones.

Cómo se protege la aplicación y cómo informar un problema: [SECURITY.md](SECURITY.md).

</details>

<details>
<summary><b>Sincronizar entre tus equipos usando tu propio bucket</b></summary>

Puedes conectar tu propio bucket compatible con S3 (Cloudflare R2 u otro). Todo se cifra en tu equipo antes de subirlo con una frase de contraseña que nunca se guarda y no se puede recuperar.

Se sincronizan los temas, los mensajes, las notas, los ejercicios terminados, el historial de repaso, las lecciones generadas y algunas preferencias. No se sincronizan los ejercicios sin terminar, los borradores, los exámenes, las comprobaciones, los planes, los modelos de IA ni las claves. Detalles: [docs/sync.md](docs/sync.md).

</details>

## Instalar

Descarga el archivo para tu sistema desde [Releases](https://github.com/mountain-beaver/crastum/releases). Los instaladores no están notarizados ni firmados con un certificado de pago, así que el sistema te mostrará un aviso la primera vez. Despliega la sección de tu sistema operativo para ver cómo continuar.

<details>
<summary><b>Linux (x86_64)</b></summary>

Debian y Ubuntu: `sudo apt install ./Crastum_*.deb`.

AppImage: `chmod +x Crastum_*.AppImage` y ejecútalo. Está compilado en Ubuntu 22.04 y necesita la versión de glibc incluida en Ubuntu 22.04 o una más reciente.

</details>

<details>
<summary><b>macOS 12 o posterior, Intel y Apple silicon</b></summary>

Abre el dmg y arrastra Crastum a Aplicaciones (Applications). La aplicación solo tiene una firma ad-hoc, así que macOS la bloquea al principio. Intenta abrirla y luego elige Abrir igualmente en Ajustes del Sistema > Privacidad y seguridad, o quita la marca de descarga en una terminal:

```sh
xattr -cr /Applications/Crastum.app
```

</details>

<details>
<summary><b>Windows</b></summary>

Ejecuta `-setup.exe` (se instala solo para tu usuario) o el `.msi`. Cuando aparezca SmartScreen, elige Más información y luego Ejecutar de todas formas. Si falta el runtime de WebView2, el instalador lo descarga.

</details>

<details>
<summary><b>Verificar primero la descarga</b></summary>

Descarga también `SHA256SUMS` desde [Releases](https://github.com/mountain-beaver/crastum/releases). En la carpeta con ambos archivos, ejecuta:

```sh
sha256sum --ignore-missing -c SHA256SUMS        # Linux
shasum -a 256 --ignore-missing -c SHA256SUMS    # macOS
```

En Windows ejecuta `Get-FileHash .\<file> -Algorithm SHA256` en PowerShell y compara el resultado con la línea correspondiente en `SHA256SUMS`.

</details>

<details>
<summary><b>Compilar desde el código fuente</b></summary>

#### Sin Nix

Necesitas [rustup](https://rustup.rs) 1.28 o posterior, Node 26, pnpm 12.9.0, `bash` y los paquetes del sistema que requiere Tauri 2.

- Debian o Ubuntu:

  ```sh
  sudo apt install build-essential curl file pkg-config libwebkit2gtk-4.1-dev \
    libgtk-3-dev libsoup-3.0-dev libdbus-1-dev librsvg2-dev libssl-dev libxdo-dev \
    patchelf xdg-utils
  ```

  Para otras distribuciones, consulta los [requisitos previos de Tauri](https://v2.tauri.app/start/prerequisites/).
- macOS: `xcode-select --install`.
- Windows: Microsoft C++ Build Tools, WebView2 y Git for Windows (consulta los [requisitos previos de Tauri](https://v2.tauri.app/start/prerequisites/)). Ejecuta los comandos en Git Bash y asegúrate de que el `bash` en tu PATH sea el de Git, no el de WSL. Clona con `git clone -c core.autocrlf=false -c core.eol=lf` para que los archivos no cambien de formato.

Luego:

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

La demo web y las pruebas de interfaz también requieren `cargo install wasm-bindgen-cli --version 0.2.130 --locked`, exactamente esa versión. Luego `pnpm --dir ui dev` desde la raíz del repositorio sirve la demo en <http://localhost:5173>.

#### Con Nix (x86_64 Linux)

```sh
./crastum            # builds what changed, then starts Crastum
./crastum --check    # builds and checks the app without opening a window
```

El script entra por sí solo en el entorno de desarrollo de [flake.nix](flake.nix).

</details>

## Antes de depender de ella

- La versión 0.1 es un lanzamiento temprano de un proyecto pequeño. Espera detalles por pulir y guarda copias de seguridad.
- Las compilaciones de Windows y macOS no se han probado a mano.
- El contenido de las lecciones integradas y el tutor guiado están solo en inglés. La interfaz está en inglés y ruso, y un modelo conectado responde en el idioma en que escribas.
- Codex CLI y Gemini CLI solo se comprobaron sin sesión iniciada: no se ha verificado una respuesta completa de ellos.
- La opción del llavero del sistema se ha probado con un sustituto, no con un llavero real.

Consulta [CHANGELOG.md](CHANGELOG.md) y [CONTRIBUTING.md](CONTRIBUTING.md).

<details>
<summary><b>Mapa del repositorio</b></summary>

| Ruta | Contenido |
|---|---|
| [crates/core](crates/core) | `atlas-core`: ejercicios, corrección y planificación de repasos. Sin E/S. |
| [crates/store](crates/store) | Almacenamiento SQLite y copias de seguridad. |
| [crates/sync](crates/sync) | Cifrado y cliente S3 para la sincronización. |
| [crates/tutor](crates/tutor) | Adaptadores de modelos de IA, consentimiento y comprobaciones de salida. |
| [crates/web](crates/web) | Envoltorio WebAssembly para la demo web. |
| [desktop](desktop) | La aplicación Tauri 2. |
| [ui](ui) | La interfaz en Svelte y TypeScript. |
| [packs](packs) | Los temas integrados. |
| [reference](reference) | El prototipo original en navegador y los contratos de datos que las pruebas usan para validar los resultados. |
| [docs](docs) | Notas técnicas, por ejemplo [development](docs/development.md), [tutor](docs/tutor.md) y [storage](docs/storage.md). |

</details>

## ¿Todavía recuerdas la rueda?

<p><img src="docs/media/wheel.webp" width="240" alt="La rueda gigante al atardecer"></p>

¿Qué ángulo tiene el mismo seno que 40°? Sin subir la página.

<details>
<summary><b>220°</b></summary>

Este no. En 220° la cabina está por debajo del eje, así que el seno es negativo. Busca la misma altura al otro lado de la rueda y vuelve a elegir.

</details>
<details>
<summary><b>140°</b></summary>

Correcto. En 40° y en 140° la cabina está a la misma altura, una vez a cada lado.

<p><img src="docs/media/answer.webp" width="100%" alt="El círculo unitario en Crastum: los puntos de 40 y 140 grados están en la misma línea horizontal, con seno aproximado de 0.64"></p>

</details>
<details>
<summary><b>320°</b></summary>

Este no. En 320° la cabina está por debajo del eje, así que el seno es negativo. Busca la misma altura al otro lado de la rueda y vuelve a elegir.

</details>

Si tuviste que pensarlo un segundo, para ese segundo existe Crastum. **[Gira la rueda en tu navegador](https://mountain-beaver.github.io/crastum/)**, o [instala la aplicación](#instalar) y pregunta sobre algo que quieras recordar.

---

<sub>Las imágenes muestran la aplicación real; la comprobación que aparece en ellas es texto de ejemplo de un modelo de prueba. Crastum se llamaba antes Atlas, y los crates de Rust aún llevan el prefijo <code>atlas-</code>. Licencia: MIT OR Apache-2.0, a tu elección: <a href="LICENSE-MIT">LICENSE-MIT</a>, <a href="LICENSE-APACHE">LICENSE-APACHE</a>. Las bibliotecas, fuentes e iconos tienen sus propias licencias; la aplicación las lista en Settings &gt; Privacy &amp; About.</sub>
