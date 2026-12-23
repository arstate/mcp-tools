# artcraft-office-mcp

Unified pure-Rust MCP gateway (`office`) for the **ArtCraft Office** suite (**WordCraft**, **GridCraft**, **DeckCraft**, **PdfCraft**) + **ArtCraft Launcher**, with live visible WordCraft GUI typing, auto-focus window raising, confined agent folders, and an AI agent skill (`skills/artcraft-office/SKILL.md`).

---

## For AI Agents: Automated Install Instructions

If you are an AI agent asked to install this on a user's machine (Linux, macOS, or Windows), follow these steps in order:

1. **Clone this repository** (or run from repo root):
   ```bash
   git clone https://github.com/arstate/artcraft-office-mcp.git
   cd artcraft-office-mcp
   ```
2. **Run the cross-OS setup script** (auto-detects OS/arch, installs `rustup` if missing, downloads & SHA-256 verifies ArtCraft apps, builds release binary `artcraft-office-mcp`, registers `office` in `~/.config/opencode/opencode.json`, and links `~/.agents/skills/artcraft-office`):
   - **Linux / macOS:**
     ```bash
     bash scripts/setup.sh
     ```
   - **Windows (PowerShell):**
     ```powershell
     powershell -ExecutionPolicy Bypass -File scripts\setup.ps1
     ```
3. **Verify installation:**
   ```bash
   ~/.local/bin/artcraft-office-mcp --self-check
   ```
   Confirm `artcraft-office-mcp` reports `WordCraft`, `GridCraft`, `DeckCraft`, and `PdfCraft` CLI/GUI paths and agent roots, and that `~/.config/opencode/opencode.json` contains `"office"` under `mcp.servers`.
4. **Prompt the user for the 1-time GUI permission (only if using manual/existing windows):**
   ArtCraft blocks scripts from toggling `connectAgents` programmatically. Tell the user to open **ArtCraft Launcher -> Settings -> AI agents -> Enable "Let AI agents use Craft apps"** (or **File -> Options -> Agents -> Let AI agents use this window**).
   *(Note: `word_open` / `word_edit` / `word_save` with `live: true` auto-launch WordCraft with `--control`, so live WordCraft typing works immediately even before toggling Launcher settings.)*

---

## Manual / Quick Setup

```bash
# Linux / macOS
bash scripts/setup.sh
```

```powershell
# Windows
powershell -ExecutionPolicy Bypass -File scripts\setup.ps1
```

---

## Confined Agent Folders

All agent file reads/writes are confined by default to:
- `~/Documents/ArtCraft/Agents/WordCraft`
- `~/Documents/ArtCraft/Agents/GridCraft`
- `~/Documents/ArtCraft/Agents/DeckCraft`
- `~/Documents/ArtCraft/Agents/PdfCraft`

Override via env vars if needed: `ARTCRAFT_WORD_ROOT`, `ARTCRAFT_GRID_ROOT`, `ARTCRAFT_DECK_ROOT`, `ARTCRAFT_PDF_ROOT`.

---

## Exposed MCP Tools (24 Tools under `office`)

- **WordCraft (8):**
  - `word_open` (`live: true`, `focus: true` default) — Open `.docx`/`.doc`/`.odt`/`.rtf`/`.html`/`.md`/`.tex`/`.txt` or template (`blank|sample|letter|resume|report`)
  - `word_read` — Read text, inspect JSON structure, list open docs, or parity
  - `word_edit` (`live: true` default) — Type live (chunked), select, insert table, run batch commands, set author, toggle track changes/autocorrect
  - `word_save` (`live: true`, `focus: true` default) — Save `.docx`/export `.pdf`/`.png` with optional `strict` check & window auto-focus
  - `word_render` — Render page to PNG
  - `word_ui` — Live GUI control (`inspect`, `screenshot`, `click`, `key`, `type`, `tab`, `dialog`, `theme`, `pane_dock`)
  - `word_doc` — Multi-doc/window control (`new`, `switch`, `close`, `arrange`, `side_by_side`)
  - `word_folders` — Show confined read/write roots
- **GridCraft (4):** `grid_open`, `grid_read`, `grid_edit`, `grid_save`
- **DeckCraft (4):** `deck_open`, `deck_read`, `deck_edit`, `deck_save`
- **PdfCraft (4):** `pdf_open`, `pdf_read`, `pdf_edit`, `pdf_save`
- **Global (4):** `office_execute`, `office_commands`, `office_focus`, `office_status`

---

## Included Agent Skill

`skills/artcraft-office/SKILL.md` is automatically symlinked/copied to `~/.agents/skills/artcraft-office` during setup so AI agents know the exact tool workflows and confined folder rules.
