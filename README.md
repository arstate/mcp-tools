# mcp-tools

Unified monorepo of pure-Rust ArtCraft MCP servers, cross-OS installers, and AI agent skills.

## Projects & Skills Included

| Folder | Type / MCP Name | Target Apps | Details |
|---|---|---|---|
| `artcraft-office-mcp/` | MCP `office` | WordCraft, GridCraft, DeckCraft, PdfCraft + ArtCraft Launcher | 24 tools |
| `artcraft-figcraft-mcp/` | MCP `figcraft` | FigCraft (UI design, auto-layout, components, prototypes, SVG/PNG/PDF) | 12 tools |
| `skills/mcp-router/` | Agent Skill `mcp-router` | Pre-flight MCP discovery & user choice gate | Routes poster, SVG, vector, UI, deck, doc, PDF tasks to active MCPs |

---

## For AI Agents: Interactive Onboarding & Setup Protocol

When the user asks you to set up this repository, **DO NOT install everything blindly**. Follow these steps:

1. **Explain the available MCP servers & features to the user:**
   - **`office` (`artcraft-office-mcp`, 24 tools)** — Office & Document Automation:
     - **WordCraft:** Create/edit `.docx`, live visible typing/editing (`live: true`), headings, tables, export PDF, auto-focus on save.
     - **GridCraft:** Create/edit `.xlsx` spreadsheets, formulas, charts, multi-sheet data.
     - **DeckCraft:** Build `.pptx` presentations with slides, themes, shapes, and Morph transitions.
     - **PdfCraft:** Read, merge, split, annotate, watermark, and OCR `.pdf` files.
   - **`figcraft` (`artcraft-figcraft-mcp`, 12 tools)** — Design, Vector & UI Prototyping:
     - **FigCraft:** Create/edit frames, auto-layout, components, design tokens/variables, vector SVG paths, prototypes, and export PNG/SVG/PDF/Mermaid boards with zero-click live GUI auto-launch.
   - **Shared Skill (`skills/mcp-router`)** — Automatically installed so the AI asks which active MCP to use before creating posters, SVGs, vectors, UIs, decks, or docs.

2. **Ask the user which MCP(s) they want to install** (using `question` / interactive choice):
   - **Option 1 (Recommended):** Install All (`office` + `figcraft` + `mcp-router` skill)
   - **Option 2:** `office` only (WordCraft, GridCraft, DeckCraft, PdfCraft + `mcp-router` skill)
   - **Option 3:** `figcraft` only (FigCraft UI/Vector/Poster + `mcp-router` skill)

3. **Clone & run the selected installer:**
   ```bash
   git clone https://github.com/arstate/mcp-tools.git
   cd mcp-tools
   ```
   - **Linux / macOS:**
     - All: `bash scripts/setup-all.sh`
     - `office` only: `bash scripts/setup-all.sh --office`
     - `figcraft` only: `bash scripts/setup-all.sh --figcraft`
   - **Windows (PowerShell):**
     - All: `powershell -ExecutionPolicy Bypass -File scripts\setup-all.ps1`
     - `office` only: `powershell -ExecutionPolicy Bypass -File scripts\setup-all.ps1 -Only office`
     - `figcraft` only: `powershell -ExecutionPolicy Bypass -File scripts\setup-all.ps1 -Only figcraft`

4. **Verify installed MCPs:**
   ```bash
   ~/.local/bin/artcraft-office-mcp --self-check   # if office installed
   ~/.local/bin/artcraft-figcraft-mcp --self-check # if figcraft installed
   ```
   Confirm `~/.config/opencode/opencode.json` contains the chosen server(s) under `mcp.servers`.

5. **Live GUI behavior:**
   - **FigCraft (`figcraft`):** Zero-click — `artcraft-figcraft-mcp` automatically launches `figcraft --control <port>` and attaches with `figcraft-cli mcp --attach <port>` (no manual toggle needed).
   - **ArtCraft Office (`office`):** WordCraft auto-launches live via `--control`; for existing manual windows of GridCraft/DeckCraft/PdfCraft, enable **ArtCraft Launcher** -> `Settings` -> `AI agents` -> `Let AI agents use Craft apps`.
