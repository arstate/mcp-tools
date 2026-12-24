---
name: artcraft-office
description: "Unified ArtCraft Office automation skill (WordCraft, GridCraft, DeckCraft, PdfCraft) via MCP `office` (`artcraft-office-mcp`): live visible GUI typing/editing, auto-focus window raising, confined agent folders, and cross-OS setup."
---

# `artcraft-office` — ArtCraft Office Suite MCP Skill

Skill untuk mengendalikan **WordCraft**, **GridCraft**, **DeckCraft**, dan **PdfCraft** melalui pure-Rust MCP server **`office`** (`~/.local/bin/artcraft-office-mcp`).

## 1. Aturan Wajib Sebelum Eksekusi

1. **Selalu pakai MCP `office`** (`tools.office.*` di OpenCode Code Mode) — jangan panggil `<app>-cli` manual lewat shell kecuali debugging.
2. **Folder Kerja Agent (Confined Roots):** Semua file dokumen/spreadsheet/slide/PDF wajib disimpan di dalam folder agent default:
   - WordCraft: `~/Documents/ArtCraft/Agents/WordCraft`
   - GridCraft: `~/Documents/ArtCraft/Agents/GridCraft`
   - DeckCraft: `~/Documents/ArtCraft/Agents/DeckCraft`
   - PdfCraft: `~/Documents/ArtCraft/Agents/PdfCraft`
3. **Live Visible Mode (Default untuk WordCraft):**
   - `word_open`, `word_edit`, `word_save` default memakai `live: true`.
   - `word_open` otomatis meluncurkan jendela GUI WordCraft (`--control`) & mengangkat jendela ke depan (`focus: true`).
   - `word_edit` mengetik teks bertahap (chunked) sehingga terlihat langsung di layar.
   - `word_save` menyimpan file dan otomatis fokus jendela WordCraft (`focus: true`).
   - Gunakan `live: false` hanya jika user eksplisit minta headless/background.

## 2. Peta 24 Tools MCP `office`

- **WordCraft (8):** `word_open`, `word_read`, `word_edit`, `word_save`, `word_render`, `word_ui`, `word_doc`, `word_folders`
- **GridCraft (4):** `grid_open`, `grid_read`, `grid_edit`, `grid_save`
- **DeckCraft (4):** `deck_open`, `deck_read`, `deck_edit`, `deck_save`
- **PdfCraft (4):** `pdf_open`, `pdf_read`, `pdf_edit`, `pdf_save`
- **Global (4):** `office_execute`, `office_commands`, `office_focus`, `office_status`

## 3. Workflow Standar Live WordCraft

1. `office_status()` -> cek binary & koneksi.
2. `word_open({ template: "blank", live: true, focus: true })` -> buka jendela WordCraft langsung.
3. `word_edit({ commands: [...], type_text: "...", table: {...}, live: true })` -> format heading, ketik paragraf live, sisipkan tabel.
4. `word_save({ path: "~/Documents/ArtCraft/Agents/WordCraft/<nama>.docx", strict: false, focus: true })` -> simpan & pastikan jendela aktif di depan.

## 4. Instalasi di Device Baru

Jalankan script di monorepo `/mnt/HDD-2/BACKUP LINUX/FILE DATA/SOFTWARE LINUX/mcp tools/office-mcp`:
- Linux / macOS: `bash scripts/setup.sh`
- Windows: `powershell -ExecutionPolicy Bypass -File scripts/setup.ps1`
