# mcp-tools

Unified monorepo of pure-Rust ArtCraft MCP servers, cross-OS installers, and AI agent skills.

## Projects & Skills Included

| Folder | Type / MCP Name | Target Apps | Details |
|---|---|---|---|
| `artcraft-office-mcp/` | MCP `office` | WordCraft, GridCraft, DeckCraft, PdfCraft + ArtCraft Launcher | 24 tools |
| `artcraft-figcraft-mcp/` | MCP `figcraft` | FigCraft (UI design, auto-layout, components, prototypes, SVG/PNG/PDF) | 12 tools |
| `skills/mcp-router/` | Agent Skill `mcp-router` | Pre-flight MCP discovery & user choice gate | Routes poster, SVG, vector, UI, deck, doc, PDF tasks to active MCPs |

---

## For AI Agents: Automated Cross-OS Install

1. **Clone this repository:**
   ```bash
   git clone https://github.com/arstate/mcp-tools.git
   cd mcp-tools
   ```
2. **Install all MCP servers (or pick one):**
   - **Linux / macOS:**
     ```bash
     bash scripts/setup-all.sh
     ```
   - **Windows (PowerShell):**
     ```powershell
     powershell -ExecutionPolicy Bypass -File scripts\setup-all.ps1
     ```
   Or install individually:
   - `bash artcraft-office-mcp/scripts/setup.sh` (or `.ps1`)
   - `bash artcraft-figcraft-mcp/scripts/setup.sh` (or `.ps1`)
3. **Verify:**
   ```bash
   ~/.local/bin/artcraft-office-mcp --self-check
   ~/.local/bin/artcraft-figcraft-mcp --self-check
   ```
   Confirm `~/.config/opencode/opencode.json` contains both `"office"` and `"figcraft"` under `mcp.servers`.
4. **Live GUI behavior:**
   - **FigCraft (`figcraft`):** Zero-click — `artcraft-figcraft-mcp` automatically launches `figcraft --control <port>` and attaches with `figcraft-cli mcp --attach <port>` (no manual toggle needed).
   - **ArtCraft Office (`office`):** WordCraft auto-launches live via `--control`; for existing manual windows of GridCraft/DeckCraft/PdfCraft, enable **ArtCraft Launcher** -> `Settings` -> `AI agents` -> `Let AI agents use Craft apps`.
