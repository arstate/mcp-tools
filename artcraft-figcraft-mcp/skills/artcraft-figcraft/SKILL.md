---
name: artcraft-figcraft
description: "FigCraft-only UI design & prototyping skill via MCP `figcraft` (`artcraft-figcraft-mcp`): frames, auto-layout, components, variables, Mermaid boards, PNG/SVG/PDF export, and auto-focus."
---

# `artcraft-figcraft` — FigCraft MCP Skill

Skill khusus untuk mengendalikan **FigCraft** lewat pure-Rust MCP server **`figcraft`** (`~/.local/bin/artcraft-figcraft-mcp`), terpisah dari `office` dan `figma-bridge`.

## 1. Aturan Wajib

1. **Pakai MCP `figcraft`** (`tools.figcraft.*`) — jangan panggil `figcraft-cli` manual kecuali debugging.
2. **Confined Folder:** Simpan semua `.figcraft`, export `.png`/`.svg`/`.pdf` di `~/Documents/ArtCraft/Agents/FigCraft` (atau `ARTCRAFT_FIG_ROOT`).
3. **Inspect Sebelum Export:** Selalu cek dengan `fig_render` atau `fig_read(mode="inspect")` sebelum finalisasi desain.

## 2. 12 Tools MCP `figcraft`

- `fig_open` — Buka `.figcraft`/`.fig`/`.sketch`/`.xd`/`.svg`/`.png`/`.json` atau buat dokumen baru
- `fig_read` — Inspect dokumen, node, design context, open docs, atau folder agent
- `fig_create` — Buat frame, rectangle, ellipse, text, vector, component, atau `mermaid` board
- `fig_edit` — Edit properti node (`props`), `select`, `type_text`, `undo`/`redo`, atau `commands` batch
- `fig_export` — Export PNG/JPG/WebP/SVG/PDF ke folder agent
- `fig_save` — Simpan `.figcraft` + auto-focus window FigCraft (`focus: true`)
- `fig_render` — Screenshot/render canvas atau node ID
- `fig_ui` — Kontrol GUI (`inspect`, `pointer`, `key`, `wait`)
- `fig_execute` — Escape hatch semua command native FigCraft
- `fig_commands` — Cari command ID
- `fig_focus` — Angkat jendela FigCraft ke depan
- `fig_status` — Cek status binary, agent folder, & koneksi window
