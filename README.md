# mcp-tools

Unified monorepo of MCP servers (`office-mcp`, `figcraft`, `figma-bridge`), cross-OS installers, and AI agent skills.

## Folder Structure

```text
mcp tools/
├── office-mcp/       # Pure-Rust MCP `office` (WordCraft, GridCraft, DeckCraft, PdfCraft)
├── figcraft/         # Pure-Rust MCP `figcraft` (FigCraft UI/vector/prototype design)
├── figma-bridge/     # Pure-Rust MCP `figma-bridge` + relay + Figma Desktop plugin
├── skills/
│   └── mcp-router/   # Shared pre-flight MCP discovery & user choice gate skill
└── scripts/
    ├── setup-all.sh  # Selective or full Linux/macOS installer
    └── setup-all.ps1 # Selective or full Windows installer
```

## Projects & Skills Included

| Folder | Type / MCP Name | Target Apps | Details |
|---|---|---|---|
| `office-mcp/` | MCP `office` | WordCraft, GridCraft, DeckCraft, PdfCraft + ArtCraft Launcher | 24 tools (Pure Rust) |
| `figcraft/` | MCP `figcraft` | FigCraft (UI design, auto-layout, components, prototypes, SVG/PNG/PDF) | 12 tools (Pure Rust, zero-click live GUI) |
| `figma-bridge/` | MCP `figma-bridge` | Figma Desktop (bidirectional read/write via Plugin API + WebSocket relay `127.0.0.1:4395`) | 30 tools (Pure Rust binary `figma-bridge-mcp` + Figma Plugin) |
| `skills/mcp-router/` | Agent Skill `mcp-router` | Pre-flight MCP discovery & user choice gate | Routes poster, SVG, vector, UI, deck, doc, PDF tasks to active MCPs |

---

## For AI Agents: Interactive Onboarding & Setup Protocol

When the user asks you to set up this repository, **DO NOT install everything blindly**. Follow these steps:

1. **Explain the available MCP servers & features to the user:**
   - **`office` (`office-mcp/`, 24 tools)** — Office & Document Automation:
     - **WordCraft:** Create/edit `.docx`, live visible typing/editing (`live: true`), headings, tables, export PDF, auto-focus on save.
     - **GridCraft:** Create/edit `.xlsx` spreadsheets, formulas, charts, multi-sheet data.
     - **DeckCraft:** Build `.pptx` presentations with slides, themes, shapes, and Morph transitions.
     - **PdfCraft:** Read, merge, split, annotate, watermark, and OCR `.pdf` files.
   - **`figcraft` (`figcraft/`, 12 tools)** — Native Design, Vector & UI Prototyping (Offline Pure Rust):
     - **FigCraft:** Create/edit frames, auto-layout, components, design tokens/variables, vector SVG paths, prototypes, and export PNG/SVG/PDF/Mermaid boards with zero-click live GUI auto-launch.
   - **`figma-bridge` (`figma-bridge/`, 30 tools)** — Bidirectional Figma Desktop Control (Pure Rust + Plugin):
     - **Figma Desktop:** Read/write live Figma Desktop canvas via local WebSocket relay (`ws://127.0.0.1:4395`) — tree/layout inspection, overlap detection, auto-layout frames, multi-font text, SVG import, image fills, screenshots, and arbitrary Plugin API `execute`.
   - **Shared Skill (`skills/mcp-router`)** — Automatically installed so the AI asks which active MCP to use before creating posters, SVGs, vectors, UIs, decks, or docs.

2. **Ask the user which MCP(s) they want to install** (using `question` / interactive choice):
   - **Option 1 (Recommended):** Install All (`office` + `figcraft` + `figma-bridge` + `mcp-router` skill)
   - **Option 2:** `office` only (WordCraft, GridCraft, DeckCraft, PdfCraft + `mcp-router` skill)
   - **Option 3:** `figcraft` only (FigCraft UI/Vector/Poster + `mcp-router` skill)
   - **Option 4:** `figma-bridge` only (Figma Desktop 2-way MCP + `mcp-router` skill)

3. **Clone & run the selected installer:**
   ```bash
   git clone https://github.com/arstate/mcp-tools.git
   cd mcp-tools
   ```
   - **Linux / macOS:**
     - All: `bash scripts/setup-all.sh`
     - `office` only: `bash scripts/setup-all.sh --office`
     - `figcraft` only: `bash scripts/setup-all.sh --figcraft`
     - `figma-bridge` only: `bash scripts/setup-all.sh --figma-bridge`
   - **Windows (PowerShell):**
     - All: `powershell -ExecutionPolicy Bypass -File scripts\setup-all.ps1`
     - `office` only: `powershell -ExecutionPolicy Bypass -File scripts\setup-all.ps1 -Only office`
     - `figcraft` only: `powershell -ExecutionPolicy Bypass -File scripts\setup-all.ps1 -Only figcraft`
     - `figma-bridge` only: `powershell -ExecutionPolicy Bypass -File scripts\setup-all.ps1 -Only figma-bridge`

4. **Verify installed MCPs:**
   ```bash
   ~/.local/bin/artcraft-office-mcp --self-check   # if office installed
   ~/.local/bin/artcraft-figcraft-mcp --self-check # if figcraft installed
   ~/.local/bin/figma-bridge-mcp --self-check      # if figma-bridge installed
   ~/.local/bin/figma-bridge-mcp --smoke           # internal MCP smoke test
   ```
   Confirm `~/.config/opencode/opencode.json` contains the chosen server(s) under `mcp.servers`.

5. **Live GUI & Plugin setup:**
   - **FigCraft (`figcraft`):** Zero-click — `artcraft-figcraft-mcp` automatically launches `figcraft --control <port>` and attaches with `figcraft-cli mcp --attach <port>`.
   - **ArtCraft Office (`office`):** WordCraft auto-launches live via `--control`; for existing manual windows of GridCraft/DeckCraft/PdfCraft, enable **ArtCraft Launcher** -> `Settings` -> `AI agents` -> `Let AI agents use Craft apps`.
   - **Figma Bridge (`figma-bridge`):** In **Figma Desktop**, open **Plugins** -> **Development** -> **Import plugin from manifest...** and select `figma-bridge/plugin/manifest.json`, then run it on your canvas.
