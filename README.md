<div align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="logo/omni.png">
    <img src="logo/omni.png" alt="OmniPanel" width="96" height="96">
  </picture>
  <h1 align="center">OmniPanel</h1>
  <p align="center">
    AI-Native Cross-Platform Engineering Workstation
  </p>
  <p align="center">
    <a href="./README.zh-CN.md">简体中文</a> ·
    <a href="./README.md">English</a>
  </p>
  <p align="center">
    <a href="https://omnipanel.cn/"><img src="https://img.shields.io/badge/website-live-0ea5a4?style=flat-square" alt="Website"></a>
    <a href="https://github.com/OmniUltraX/omnipanel/pkgs/container/omnipanel-web"><img src="https://img.shields.io/badge/docker-ghcr.io-2496ed?style=flat-square" alt="Docker"></a>
    <a href="https://github.com/OmniUltraX/omnipanel/releases"><img src="https://img.shields.io/github/v/release/OmniUltraX/omnipanel?style=flat-square&color=007aff" alt="Release"></a>
    <a href="https://github.com/OmniUltraX/omnipanel/blob/master/LICENSE"><img src="https://img.shields.io/badge/license-MIT-blue?style=flat-square&color=007aff" alt="License"></a>
    <a href="https://www.rust-lang.org"><img src="https://img.shields.io/badge/rust-1.85+-orange?style=flat-square&color=ff5f57" alt="Rust"></a>
    <a href="https://tauri.app"><img src="https://img.shields.io/badge/tauri-2.x-ffc131?style=flat-square" alt="Tauri"></a>
  </p>
</div>

---

**OmniPanel** is an AI-native, cross-platform engineering workstation for developers. It unifies terminal, SSH, databases, Docker, server management, files, protocol debugging, and AI assistance in **desktop and Web editions** — eliminating context switching and letting you focus on what matters.

> One window to manage servers, databases, containers, and workflows. One AI that understands your entire engineering context.

**Website:** [https://omnipanel.cn/](https://omnipanel.cn/) · **Plugin marketplace:** [plugins.html](https://omnipanel.cn/plugins.html) · **Releases:** [GitHub Releases](https://github.com/OmniUltraX/omnipanel/releases)

### 📸 Screenshots

SSH host overview with live CPU / memory / disk metrics and the built-in AI assistant side by side:

![OmniPanel SSH — resource monitoring](docs/examples/OmniTerminal.png)

Remote Docker hosts over SSH: container table, resource usage, logs and one-click shell:

![OmniPanel Docker — container orchestration](docs/examples/OmniDocker.png)

AI Agent inspection report — structured health checks grounded in live container and host context:

![OmniPanel AI Agent — service inspection report](docs/examples/OmniAgentTerminal.png)

### ✨ Key Features

| Module | Description |
|--------|-------------|
| **Terminal** | Multi-tab & split panes, Blocks output grouping, VT100/VT220 compatibility |
| **SSH / SFTP** | Connection manager, SFTP, tunnels, jump hosts; **tmux** remote session governance. Local import brings private keys and writes them back onto the connection |
| **Files** | Local / remote browsing, favorites, **cross-connection transfer** |
| **Database** | SQL editor, virtual-scroll grid, NL2SQL, schema tools; first-party engines plus sidecar/DBX (Oracle, Dameng, Hive, and more) |
| **Docker** | Local / remote Engine / SSH host / 1Panel / **BT Panel** — containers, images, Compose, networks, volumes |
| **Server** | Host monitor; **BT Panel / 1Panel / HestiaCP** (sites, apps, certs, cron); **cloud vendors** (Aliyun / Tencent Cloud / Huawei Cloud / AWS / Azure / GCP / DigitalOcean / BandwagonHost; switch region on the account) |
| **Modules** | Installable `kind=module` plugins (Nacos first): connection tree, namespace switcher on the current connection, config / discovery / cluster workbench |
| **Protocol Lab** | HTTP/API, WebSocket, MQTT, serial — one workspace |
| **AI Assistant** | Context-aware ops, Plans, Skills, `omni_ask_user`, secret redaction, multi-model |
| **Workflow / Tasks** | Templates, runbooks, task center, Quick Launcher, auditable execution |
| **Workspace** | **Custom monitor panels** and pluggable small widgets (host / Docker / MySQL / Redis) |
| **Plugin Studio** | Create / edit / validate / pack / install third-party plugins without leaving the workbench; AI scaffold |

### Plugin platform

OmniPanel is extensible via a signed plugin system with three openness levels:

| Level | What third parties get | Sandbox |
|-------|------------------------|---------|
| **L1 declarative** | DB engine forms, theme tokens, menus, AI tool metadata, overlay panels — a plugin.json alone | None needed |
| **L2 logic** | logic.js (QuickJS) or logic.wasm packages calling capability-gated host APIs (
etFetch / sRead / connectionUpsert) | Memory/stack/instruction limits, permission checks, prod-host confirmation, audit log |
| **L3 sandbox UI** | Overlay panels rendered as HTML in an opaque-origin iframe with CSP default-src 'none' | postMessage whitelist bridge |

Install from disk (.omni-plugin, ed25519-signed) or from **Plugin Center** (official catalog + third-party DBX engines). Enable/disable per plugin,
state persists across restarts. See [docs/plugins](./docs/plugins/README.md).
### Recent highlights (v0.8.x)

| Area | Highlights |
|------|------------|
| **Appearance & window material** | Appearance settings for light / dark / system theme, accent color, per-scene fonts, 80%–120% density with per-region tuning, and motion levels; Windows Mica / Mica Alt / Acrylic / Blur (macOS Vibrancy) with independently configurable opacity floors for chrome, sidebars, toolbars, content, and overlays while text stays solid and crisp |
| **Plugin platform** | Signed `.omni-plugin` install; Plugin Center + studio; website [marketplace](https://omnipanel.cn/plugins.html) + [dev docs](https://omnipanel.cn/plugins/docs.html); L1 / L2 / L3 |
| **AI providers** | Cursor / WorkBuddy / Trae / OpenCode Go as **download-only** plugins (per-platform packages); dev builds can compile locally and hot-reload over the official install |
| **Cloud vendors** | Capability workbench (account → capability → instance); eight vendors as **download-only** L2 plugins from Plugin Center (Aliyun / Tencent / Huawei / AWS / Azure / GCP / DigitalOcean / BandwagonHost); Aliyun SG delete + EIP / SLB / RDS / Redis / disk / DNS |
| **Module plugins** | Nacos (download-only): namespace switch, service online/offline, resizable split, Ctrl+F config search |
| **Sync security** | Team `sync_key_v2` + online-device key relay; import `.omnipanel-sync.key` when no peer; assistant bind v2 encrypted QR |
| **Presence guard** | Dangerous ops require Windows Hello / Touch ID or short-lived type-issued token; consumed once per action across DB / Docker / cloud / SSH |
| **Space sync** | Use a local personal space without signing in; after login, machines merge one cloud repo. When both sides change one record, the file stays on the cloud copy and the local copy can be compared on that machine. A difference of only the update time keeps the newer one and is not listed as a conflict. Identical content with a different key order, whitespace, or duplicate tag spelling is not a conflict either. Sync shows how many items are done. Connection passwords and SSH private keys sync through the encrypted vault. Teams can switch to their own S3; those keys stay on the machine |
| **Remote mesh** | The status bar shows whether the current space is on the mesh. Intranet hosts added on another device are forwarded through that device |
| **Database** | Edit query results in place (incl. JOIN when columns map uniquely to a base table with PKs present); ▶ inside a DB chip runs that library only; point a statement at its own connection and database |
| **Panel apps** | BT installed apps show version/port; MySQL / Redis one-click manage params |
| **Quick Launcher** | In-panel Ask AI (stream + Markdown); ask history with favorites; scene model chip synced from settings |
| **Performance** | Keep-alive module switch; hover preloads chunks only; hidden overlays skip layout; idle-unload module windows after 10m hidden; stop widget polling when hidden |
| **Web edition** | Browser UI + public GHCR image; one-click deploy on Render, Zeabur, Railway, and more |

Full release notes: [CHANGELOG.md](./CHANGELOG.md).

### 🛠️ Tech Stack

```
UI Layer      │  Tauri 2 (React / TypeScript + Rust backend)
Terminal      │  xterm.js (frontend) · portable-pty / ConPTY
SSH           │  russh + russh-sftp
Database      │  sqlx | tiberius | redis-rs | mongodb
Docker        │  bollard
AI            │  rig | async-openai | Ollama | CLI Agent adapter
Storage       │  rusqlite / SQLCipher | keyring-core
```

### 🚀 Getting Started

```bash
# Prerequisites: Rust 1.85+, Node.js 20+
git clone https://github.com/OmniUltraX/omnipanel.git
cd omnipanel

# Frontend deps
cd frontend && npm install && cd ..

# Dev (Tauri + Vite, recommended: auto-enables dev-mcp + dev identifier,
# runs as "OmniPanel Dev" side-by-side with the release install)
npm run tauri dev
# Equivalent raw command:
# cargo tauri dev --features dev-mcp

# Or frontend only (no Tauri shell, no Rust backend)
cd frontend && npm run dev
```

Dev builds use a separate identifier / product name (`com.omnipanel.app.dev`,
`OmniPanel Dev`, see `src-tauri/tauri.dev.conf.json`), and Agent Router /
OmniMCP ports are offset (`:8766` / `:12757`) so Dev and Release can run in
parallel. Release builds (`tauri build`) never include the dev bridge.

#### 🛠️ Dev MCP bridge (`--features dev-mcp`, dev-only)

Desktop dev builds embed `tauri-plugin-mcp-bridge` (WebSocket `ws://127.0.0.1:9223`).
It lets external agents (Cursor / Claude Code / Windsurf / VS Code) drive the
**running Dev app**: screenshots, DOM snapshot, `execute_js` / IPC invoke,
console logs. Release builds compile it out (zero code path).

1. Start the app with the bridge enabled (the `npm run tauri dev` wrapper does
   this for you; raw `cargo tauri dev` needs `--features dev-mcp` explicitly).
2. Add the MCP server to your AI client (Cursor: Settings → MCP → New MCP Server;
   Claude Code: `MCP: Edit Config`):

```json
{
  "mcpServers": {
    "tauri": {
      "command": "npx",
      "args": ["-y", "@hypothesi/tauri-mcp-server"]
    }
  }
}
```

3. In the agent session, connect to the running app, then automate:

```js
await driver_session({ action: "start", port: 9223 })
await webview_screenshot({})
await webview_execute_js({ script: "document.title" })
```

Headless check without an AI client: `node scripts/e2e/plugin-capabilities.mjs`
expects the bridge on `127.0.0.1:9223` (see `scripts/e2e/README.md`).

> Dev bridge (`:9223`, drives the Dev app UI) ≠ **OmniMCP** below
> (`:12756` release / `:12757` dev, the product's DevOps tool API for
> external agents). Don't mix the two ports.

### 🌐 Web edition (P0: frontend / backend split)

Same frontend build and Rust backend — open in the browser (local terminal / SSH / Docker run on the server host):

```bash
# 1. Build web frontend (@tauri-apps/api → HTTP/WS bridge)
cd frontend && OMNIPANEL_WEB=1 npm run build && cd ..

# 2. Start web server (static hosting + /ipc/invoke + WS events)
cargo run -p omnipanel-server -- --static-dir frontend/dist --port 8899

# 3. Open http://127.0.0.1:8899
```

Architecture: business code unchanged; only swap Tauri IPC transport for HTTP + WebSocket:

- `POST /ipc/invoke`: `{ cmd, args }` → command dispatch (equivalent to Tauri `invoke`)
- `WS /ipc/events`: backend event broadcast (equivalent to Tauri `listen`)
- `GET /`: static `frontend/dist`

P0 covers the local terminal path (`create_terminal` / `write_terminal` / `resize_terminal` / `close_terminal` / `terminal_snapshot` / `list_shells`); other modules are wired progressively in `crates/omnipanel-server/src/ipc.rs`. Desktop (`tauri build`) is unaffected.

## Deploy

**Web edition** supports **Docker, Render, Zeabur, Railway, Koyeb, DigitalOcean, and Fly.io**.

**One-click deploy to Render**

[![Deploy to Render](https://render.com/images/deploy-to-render-button.svg)](https://render.com/deploy?repo=https://github.com/OmniUltraX/omnipanel)

**One-click deploy to Zeabur**

[![Deploy on Zeabur](https://zeabur.com/button.svg)](https://zeabur.com/projects/new?gitRepo=https://github.com/OmniUltraX/omnipanel)

**One-click deploy to Railway**

[![Deploy on Railway](https://railway.com/button.svg)](https://railway.app/new/template?template=https://github.com/OmniUltraX/omnipanel)

**One-click deploy to Koyeb**

[![Deploy to Koyeb](https://www.koyeb.com/static/images/deploy/button.svg)](./docs/web/docker.md)

**One-click deploy to DigitalOcean**

[![Deploy to DO](https://www.deploytodo.com/do-btn-blue.svg)](https://cloud.digitalocean.com/apps/new?repo=https://github.com/OmniUltraX/omnipanel/tree/master)

**One-click deploy to Fly.io**

[![Deploy on Fly.io](https://img.shields.io/badge/Deploy%20on-Fly.io-8B5CF6?style=for-the-badge&logo=fly.io&logoColor=white)](https://fly.io/launch?source=github)

> Fly.io: select this repo in Launch (uses `fly.toml` at repo root), or run `fly launch` then `fly deploy` locally.

### Docker

Docker Web 0.8.73 ships with desktop `v0.8.73` (tracking tag `docker-v0.8.73`). It does not modify the already published desktop `v0.8.57` / `v0.8.58` / `v0.8.59` / `v0.8.60` / `v0.8.61` / `v0.8.62` / `v0.8.63` / `v0.8.64` / `v0.8.65` / `v0.8.66` / `v0.8.67` / `v0.8.68` / `v0.8.69` / `v0.8.70` / `v0.8.71` / `v0.8.72` tags/assets, `docker-v0.8.57` / `docker-v0.8.58` / `docker-v0.8.59` / `docker-v0.8.60` / `docker-v0.8.61` / `docker-v0.8.62` / `docker-v0.8.63` / `docker-v0.8.64` / `docker-v0.8.65` / `docker-v0.8.66` / `docker-v0.8.67` / `docker-v0.8.68` / `docker-v0.8.69` / `docker-v0.8.70` / `docker-v0.8.71` / `docker-v0.8.72`, or image tags `0.8.57` / `0.8.58` / `0.8.59` / `0.8.60` / `0.8.61` / `0.8.62` / `0.8.63` / `0.8.64` / `0.8.65` / `0.8.66` / `0.8.67` / `0.8.68` / `0.8.69` / `0.8.70` / `0.8.71` / `0.8.72`. Desktop packages for `v0.8.60` were not published. Use the exact image version after its Docker workflow succeeds, or build locally as below. Existing deployments must rotate their API key; socket access is opt-in. Without a system keychain, the master key stays in a mode-0600 fallback file and other secrets sit in an encrypted bundle beside it:

```bash
docker build -f deploy/docker/Dockerfile -t omnipanel-web:local .
# Set a long random OMNIPANEL_API_KEY in your local environment; never commit its value.
docker run -d --name omnipanel -p 127.0.0.1:8899:8899 \
  -v omnipanel-data:/data -e OMNIPANEL_API_KEY omnipanel-web:local
```

Open <http://127.0.0.1:8899> and enter the deployment key to obtain an HttpOnly session. Missing keys fail startup by default; Docker socket access is opt-in. Public deployments require HTTPS and secure cookies. Only linux/amd64 is supported; CLI/Compose run inside the container, and host paths require explicit mapping.

See [Docker deployment](./docs/web/docker.md) for Compose, optional Engine access, authentication, automated checks, and build-only versus actual image publication.

### 📁 Project Structure

```
omnipanel/
├── src-tauri/           # Tauri desktop shell (Rust commands, plugins)
├── native/              # Next-gen GPUI native client (parallel development, shares crates)
├── frontend/            # React / TypeScript UI
├── crates/              # Shared Rust libraries
├── website/             # Product site (GitHub Pages)
├── docs/
│   ├── examples/        # Product screenshots used in README / website
│   └── module-plans/    # Module design notes
├── logo/                # Application icons
└── CHANGELOG.md
```

### 🖥️ Cross-Platform Support

| Platform | PTY Backend | Notes |
|----------|-------------|-------|
| Windows 10+ | ConPTY | Native Windows terminal |
| macOS 12+ | POSIX PTY | Retina display support |
| Linux | POSIX PTY | Wayland & X11 |

### 🤖 Three AI Capability Lines

| Line | Entry | Purpose |
|------|-------|---------|
| **InternalOrchestrator** | Tauri IPC `ai_chat_stream` | Built-in UI: multi-backend, `omni_*` tools, terminal approval |
| **Agent Router** | `http://127.0.0.1:8765/v1/*` (dev `:8766`) | Pure LLM routing (OpenAI-compatible SSE), zero MCP coupling |
| **OmniMCP** | `http://127.0.0.1:12756/mcp` (dev `:12757`) | External agents (Cursor / Claude Code, etc.) |

Configure both under Settings → AI Services (ports, API key, tool exposure,
external-approval gate). Cursor snippet (release; dev uses `:12757`):

```json
{
  "mcpServers": {
    "omnipanel": { "url": "http://127.0.0.1:12756/mcp" }
  }
}
```

Details and release notes: [CHANGELOG.md](./CHANGELOG.md).

---

## 📄 License

MIT © 2026 [OmniUltraX](https://github.com/OmniUltraX)

---

<div align="center">
  <p>All in One · Compact · Complete · Excellent · Beautiful</p>
</div>

### Linux desktop packages

See [Linux build and CI guide](docs/build/linux.md) for native dependencies, unsigned `.deb` / `.AppImage` builds, and artifact-only CI. Run `npm run build:linux` on Linux after installing frontend dependencies.
