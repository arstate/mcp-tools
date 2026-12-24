# artcraft-figcraft-mcp

Pure-Rust FigCraft-only MCP gateway (`figcraft`) for **FigCraft** (UI design, auto-layout, components, variables, prototypes, and SVG/PNG/PDF export), with cross-OS auto-setup and window auto-focus.

## Quick Setup (Linux / macOS / Windows)

```bash
# Linux / macOS
bash scripts/setup.sh
```

```powershell
# Windows
powershell -ExecutionPolicy Bypass -File scripts\setup.ps1
```

## Confined Agent Folder

`~/Documents/ArtCraft/Agents/FigCraft` (override via `ARTCRAFT_FIG_ROOT`).

## Exposed MCP Tools (12 Tools under `figcraft`)

`fig_open`, `fig_read`, `fig_create`, `fig_edit`, `fig_export`, `fig_save`, `fig_render`, `fig_ui`, `fig_execute`, `fig_commands`, `fig_focus`, `fig_status`.
