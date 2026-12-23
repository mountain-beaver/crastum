<sub><a href="README.md">English</a> · <a href="README.ru.md">Русский</a> · <b>简体中文</b> · <a href="README.es.md">Español</a> · <a href="README.pt-BR.md">Português (Brasil)</a></sub>

<h1><picture><source media="(prefers-color-scheme: dark)" srcset="docs/media/title-zh-CN-dark.svg"><img src="docs/media/title-zh-CN-light.svg" alt="Crastum。明天还会考你的 AI 导师。" width="100%"></picture></h1>

直接问你已经在用的 AI：Claude Code、Codex、Gemini CLI、Ollama，或者用 API 密钥。Crastum 会把回答变成简短练习题，并在你忘记之前再次拿出来考你。

<a href="https://mountain-beaver.github.io/crastum/"><picture><source media="(prefers-color-scheme: dark)" srcset="docs/media/demo-zh-CN-dark.svg"><img src="docs/media/demo-zh-CN-light.svg" alt="打开网页演示"></picture></a>&nbsp; <a href="#安装"><picture><source media="(prefers-color-scheme: dark)" srcset="docs/media/download-zh-CN-dark.svg"><img src="docs/media/download-zh-CN-light.svg" alt="下载"></picture></a>

<p><picture><source media="(prefers-color-scheme: dark)" srcset="docs/media/hero-dark.webp"><img src="docs/media/hero-light.webp" alt="座舱的高度就是正弦值：摩天轮从 40 度转到 140 度，座舱停在相同高度。今天，它会考你：哪个角的正弦值与 40 度相同？140 度，正确。明天，它会再考你，但这次什么都不帮你填。" width="100%"></picture></p>

<sub>画面中的字幕：“座舱的高度就是正弦值。”“今天，它会考你。”“明天，它会再考你。”</sub>

**留意那个座舱。** 页面最后会问你一个关于它的问题。

Crastum 是一款免费、开源、本地优先的桌面应用，支持 Linux、macOS 和 Windows。网页演示直接在浏览器中运行内置主题，无需账号，也无需 AI 密钥。

## 关掉聊天窗口，理解就开始消退

在一项近千名高中生参与的实地实验中，一部分学生使用 GPT-4 练习，之后工具被收回。该研究测试的是其他软件：Crastum 本身的效果尚未经过测量。

<p><picture><source media="(prefers-color-scheme: dark)" srcset="docs/media/study-zh-CN-dark.svg"><img src="docs/media/study-zh-CN-light.svg" alt="以下成绩均与从未获得 GPT-4 使用权限的学生的成绩相比。普通 GPT-4 聊天：使用期间高 48%，取消访问后低 17%。带保护措施的 GPT-4 导师：使用期间高 127%，取消访问后负面影响大幅减轻。" width="100%"></picture></p>

<sub>成绩与从未获得该工具使用权限的学生相比。<a href="https://doi.org/10.1073/pnas.2422633122">Bastani et al., PNAS 122(26), 2025</a>。正因为这一结果，应用才会让你自己动手解题，并在之后再次考查。</sub>

## Crastum 的做法

**边讲边动手。** 回答会流式输出公式、表格和代码，有时还附带图表、示意图或可以拖动的交互模型。有用的内容可以存进当前主题的笔记里。

**反过来考你。** 根据你们的对话生成一到三道简短练习题。有明确答案的题目由应用在你本机直接批改，而不是交给刚才教你的 AI。如果题目要求用自己的话解释，则由 AI 模型评分，应用会将其标为 AI check。

**过后再来考你。** 本机批改的题目按间隔重复计划（FSRS-6）再次出现。答错了会更快回来；不靠提示答对了，间隔就会拉长。

## 不用 AI 也能开始

内置七个主题（正弦、抛物线、斜率、简谐运动、欧姆定律、二分查找、2 的幂）和一个 3D 立体实验室。在桌面应用中，这些内容无需账号、无需密钥，也无需联网。

<p><picture><source media="(prefers-color-scheme: dark) and (max-width: 600px)" srcset="docs/media/models-phone-dark.webp"><source media="(max-width: 600px)" srcset="docs/media/models-phone-light.webp"><source media="(prefers-color-scheme: dark)" srcset="docs/media/models-dark.webp"><img src="docs/media/models-light.webp" width="100%" alt="两个内置交互模型：被平面截开的圆柱体，以及用旋转点表示的简谐运动"></picture></p>

<details>
<summary><b>无需 AI 模型即可使用的全部功能</b></summary>

无需账号、无需 API 密钥即可使用：

- 七个内置主题及其练习题，练习题由应用在本机批改；
- 交互式模型，包括正弦摩天轮和 3D 立体实验室；
- 内置主题中按预设脚本回答问题的小助手（只读得懂英文）；
- 复习队列、学习计划与知识地图、笔记以及备份。

以上功能在桌面应用中均可离线使用。自由提问以及基于对话生成的测验需要连接 AI 模型。

</details>

## 再接入你自己的模型

支持 Claude Code、Codex CLI、Gemini CLI、Ollama 或 API 密钥。无需注册 Crastum 账号，应用不做使用情况分析，我们也没有自己的服务器。

<details>
<summary><b>查看应用中的对话界面</b></summary>

<p><picture><source media="(prefers-color-scheme: dark)" srcset="docs/media/chat-dark.png"><img src="docs/media/chat-light.png" alt="Crastum 中的一段对话：关于 30 度和 150 度的问题、带公式的讲解，以及可交互的单位圆" width="100%"></picture></p>

</details>

<details>
<summary><b>连接模型</b></summary>

打开 Settings > AI & Tutor。

| 方式 | 需要准备 |
|---|---|
| Claude Code、Codex CLI、Gemini CLI | 已安装并登录对应程序（`claude`、`codex`、`gemini`）。Crastum 会自动检测并提示连接。 |
| 其他程序 | 自定义 CLI：选择可执行程序，问题会通过标准输入传给它。 |
| Ollama | 在本机运行 Ollama，并已下载至少一个模型。 |
| API 密钥 | Gemini AI Studio、Anthropic、OpenAI、OpenRouter，或任何兼容 Chat Completions API 的服务。 |

使用 CLI 时，Crastum 会以你自己的登录状态运行你安装的官方程序，并受对应服务商条款约束。

</details>

<details>
<summary><b>哪些数据会离开你的电脑，以及在何时</b></summary>

没有账号、没有分析统计，也没有我们的服务器。数据只会在以下情况下离开你的电脑。

| 去向 | 内容 | 时机 |
|---|---|---|
| 你连接的 AI 模型 | 你的问题、对话记录和附件。批改你用自己的话写的答案时，还会发送题目和你的答案。 | 使用模型时。默认情况下，聊天回复和理解测验会直接发送而不弹窗询问；你可以按服务商改为每个主题询问一次，或每次都询问。 |
| 你自己的存储桶 | 经过加密的数据副本。存储服务仍能看到文件大小、时间和设备 ID。 | 仅在开启同步时。 |
| GitHub | 查询最新版本号的请求。请求中仅包含应用名称；与任何网络请求一样，GitHub 会看到你的 IP 地址。 | 每次启动时一次。可在 Settings > Privacy & About 中关闭；关闭后仅在你点击 Check now 时检查。 |

你点击的链接会在浏览器或邮件客户端中打开。

你的数据保存在单个 SQLite 数据库中，连同备份和日志一起存放于：

- Linux：`~/.local/share/crastum/`（或 `$XDG_DATA_HOME` 下）
- macOS：`~/Library/Application Support/crastum/`
- Windows：`%APPDATA%\crastum\`

数据库和备份文件在磁盘上未加密，但其中不包含 API 密钥：密钥只留在内存中直到关闭 Crastum，或者在你同意后存入系统密钥环。

网页演示会把你输入的内容保存在浏览器本地。它不连接任何模型，不支持同步，也不检查新版本。

关于应用的安全机制以及如何报告问题，请参阅 [SECURITY.md](SECURITY.md)。

</details>

<details>
<summary><b>通过你自己的存储桶在多台电脑间同步</b></summary>

你可以连接自己的 S3 兼容存储桶（如 Cloudflare R2 或其他服务）。所有内容都会在上传前于本机加密，加密口令从不保存，也无法找回。

会同步：主题、消息、笔记、已完成题目及复习记录、生成的课程，以及少量偏好设置。不同步：未完成题目、草稿、考试和测验、学习计划、AI 模型和密钥。详情见 [docs/sync.md](docs/sync.md)。

</details>

## 安装

从 [Releases](https://github.com/mountain-beaver/crastum/releases) 下载对应系统的安装包。安装包未经过公证，也没有使用付费证书签名，因此首次运行时系统会弹出警告。展开下方对应系统查看处理方法。

<details>
<summary><b>Linux (x86_64)</b></summary>

Debian 和 Ubuntu：`sudo apt install ./Crastum_*.deb`。

AppImage：`chmod +x Crastum_*.AppImage`，然后直接运行。它在 Ubuntu 22.04 上构建，所需的 glibc 版本不能低于 Ubuntu 22.04 自带的版本。

</details>

<details>
<summary><b>macOS 12 或更高版本，Intel 与 Apple silicon</b></summary>

打开 dmg，将 Crastum 拖入“应用程序”（Applications）。该应用仅有临时（ad-hoc）签名，macOS 首次会拦截。你可以先尝试打开一次，然后在“系统设置 > 隐私与安全性”中点击“仍要打开”，或在终端中移除下载标记：

```sh
xattr -cr /Applications/Crastum.app
```

</details>

<details>
<summary><b>Windows</b></summary>

运行 `-setup.exe`（仅安装到当前用户）或 `.msi`。出现 SmartScreen 提示时，点击“更多信息”，再点击“仍要运行”。如果缺少 WebView2 运行时，安装程序会自动下载。

</details>

<details>
<summary><b>先校验下载文件</b></summary>

同时从 [Releases](https://github.com/mountain-beaver/crastum/releases) 下载 `SHA256SUMS`。在存放这两个文件的目录中运行：

```sh
sha256sum --ignore-missing -c SHA256SUMS        # Linux
shasum -a 256 --ignore-missing -c SHA256SUMS    # macOS
```

在 Windows 上，打开 PowerShell 运行 `Get-FileHash .\<file> -Algorithm SHA256`，并与 `SHA256SUMS` 中对应行比对。

</details>

<details>
<summary><b>从源码构建</b></summary>

#### 不使用 Nix

需要 [rustup](https://rustup.rs) 1.28 或更高版本、Node 26、pnpm 12.9.0、`bash`，以及 Tauri 2 所需的系统依赖包。

- Debian 或 Ubuntu：

  ```sh
  sudo apt install build-essential curl file pkg-config libwebkit2gtk-4.1-dev \
    libgtk-3-dev libsoup-3.0-dev libdbus-1-dev librsvg2-dev libssl-dev libxdo-dev \
    patchelf xdg-utils
  ```

  其他发行版请参阅 [Tauri 前置要求](https://v2.tauri.app/start/prerequisites/)。
- macOS：`xcode-select --install`。
- Windows：Microsoft C++ Build Tools、WebView2 和 Git for Windows（参阅 [Tauri 前置要求](https://v2.tauri.app/start/prerequisites/)）。请在 Git Bash 中运行命令，并确保 `PATH` 中的 `bash` 来自 Git 而非 WSL。克隆仓库时使用 `git clone -c core.autocrlf=false -c core.eol=lf`，避免转换换行符。

然后运行：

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

运行网页演示和界面测试还需要 `cargo install wasm-bindgen-cli --version 0.2.130 --locked`，必须严格使用此版本。之后在仓库根目录运行 `pnpm --dir ui dev`，即可在 <http://localhost:5173> 访问演示。

#### 使用 Nix (x86_64 Linux)

```sh
./crastum            # builds what changed, then starts Crastum
./crastum --check    # builds and checks the app without opening a window
```

脚本会自动进入 [flake.nix](flake.nix) 定义的开发环境。

</details>

## 使用前需知

- 0.1 是这个小项目的早期版本，难免存在粗糙之处，请做好备份。
- Windows 和 macOS 构建尚未经过人工实测。
- 内置课程和按预设脚本回答问题的小助手目前只提供英文内容。应用界面支持英文和俄文，已连接的模型会用你提问的语言回答。
- Codex CLI 和 Gemini CLI 仅在未登录状态下做过检查，尚未验证它们的完整回复。
- 系统密钥环功能只用模拟实现测试过，尚未用真实的系统密钥环测试。

参阅 [CHANGELOG.md](CHANGELOG.md) 和 [CONTRIBUTING.md](CONTRIBUTING.md)。

<details>
<summary><b>仓库结构</b></summary>

| 路径 | 内容 |
|---|---|
| [crates/core](crates/core) | `atlas-core`：题目、评分与间隔调度。无 I/O。 |
| [crates/store](crates/store) | SQLite 存储与备份。 |
| [crates/sync](crates/sync) | 同步用的加密模块与 S3 客户端。 |
| [crates/tutor](crates/tutor) | AI 模型适配器、发送确认与输出校验。 |
| [crates/web](crates/web) | 网页演示用的 WebAssembly 封装。 |
| [desktop](desktop) | Tauri 2 桌面应用。 |
| [ui](ui) | Svelte 与 TypeScript 界面。 |
| [packs](packs) | 内置主题。 |
| [reference](reference) | 最初的浏览器原型，以及测试所对照的数据契约。 |
| [docs](docs) | 技术文档，例如 [development](docs/development.md)、[tutor](docs/tutor.md) 和 [storage](docs/storage.md)。 |

</details>

## 还记得那个摩天轮吗？

<p><img src="docs/media/wheel.webp" width="240" alt="黄昏中的摩天轮"></p>

哪个角的正弦值与 40° 相同？别往上翻。

<details>
<summary><b>220°</b></summary>

不是这个。在 220° 时，座舱在转轴下方，所以正弦值为负。在摩天轮的另一侧找相同的高度，再选一次。

</details>
<details>
<summary><b>140°</b></summary>

答对了。在 40° 和 140° 时，座舱处于同一高度，左右各一次。

<p><img src="docs/media/answer.webp" width="100%" alt="Crastum 中的单位圆：40 度和 140 度对应的点在同一条水平线上，正弦值约为 0.64"></p>

</details>
<details>
<summary><b>320°</b></summary>

不是这个。在 320° 时，座舱在转轴下方，所以正弦值为负。在摩天轮的另一侧找相同的高度，再选一次。

</details>

如果你刚才停下来想了一秒，那一秒正是 Crastum 存在的意义。**[在浏览器里转动摩天轮](https://mountain-beaver.github.io/crastum/)**，或者[安装应用](#安装)，问问你想记住的知识点。

---

<sub>配图均为真实应用截图；其中的测验内容来自测试模型的示例文本。Crastum 曾名为 Atlas，因此 Rust crate 仍保留 <code>atlas-</code> 前缀。许可证：MIT OR Apache-2.0，任选其一：<a href="LICENSE-MIT">LICENSE-MIT</a>、<a href="LICENSE-APACHE">LICENSE-APACHE</a>。第三方库、字体和图标各自遵循其许可证，可在应用的 Settings &gt; Privacy &amp; About 中查看列表。</sub>
