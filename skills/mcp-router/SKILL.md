---
name: mcp-router
description: "Pre-flight MCP discovery & user choice router for creative/office/visual tasks (poster, SVG, vector, UI, slide deck, document, spreadsheet, PDF). Inspects available MCP tools/namespaces first and asks the user which MCP/app to use instead of guessing."
---

# `mcp-router` — Smart MCP Discovery & User Choice Gate

Skill router wajib sebelum eksekusi task kreatif, desain, dokumen, atau media (poster, SVG/vektor, UI mockup, slide deck/PPT, dokumen Word, spreadsheet, PDF).

## 1. Aturan Wajib: Cek MCP Aktif -> Kasih Pilihan -> Baru Eksekusi

1. **Jangan menebak atau langsung hardcode 1 tool** saat user minta hasil yang bisa dikerjakan oleh beberapa MCP/app berbeda (mis. "bikin poster", "bikin SVG/vektor", "bikin slide", "bikin desain").
2. **Inspeksi MCP yang benar-benar tersedia di session saat ini:**
   - Cek namespace Code Mode yang aktif (`search({ namespace })`) dan skill spesialis lokal (`~/.agents/skills/`).
   - Petakan kandidat yang relevan sesuai tabel di Section 2.
3. **Jika ada >1 opsi MCP/app yang cocok, tanyakan ke user via `question` (atau pilihan bernomor jika CLI tanpa tool `question`)** dengan rekomendasi paling pas di posisi #1 (`(Recommended)`), lengkap dengan alasan singkat perbedaan output-nya (editable vector/figcraft vs static PNG vs PPTX/PDF).
4. **Jika hanya 1 opsi yang tersedia atau user sudah menyebut nama app/MCP secara eksplisit** (mis. "pake figcraft", "di deckcraft", "di wordcraft"), langsung lanjut tanpa tanya ulang.

---

## 2. Peta Intent -> Kandidat MCP & Skill

| Intent User | Kandidat MCP / Tool yang Dicek | Perbedaan Output (Jelaskan ke User) |
|---|---|---|
| **Poster / Banner / Feed IG / Thumbnail** | 1. `figcraft` (`figcraft/`)<br>2. `figma-bridge` (`figma-bridge/`, Figma Desktop)<br>3. `office` (`deck_*` DeckCraft)<br>4. `generate_image` / skill `gen-img` | • **`figcraft`**: Editable frame/layer `.figcraft` + export PNG/SVG/PDF, auto-launch lokal.<br>• **`figma-bridge`**: Langsung ke Figma Desktop jika file Figma sedang dibuka.<br>• **`office` (`deck_*`)**: Cocok jika mau format `.pptx` multi-halaman.<br>• **`generate_image`**: Gambar raster AI sekali jadi (tidak editable per layer). |
| **SVG / Vektor / Icon / Logo** | 1. `figcraft` (`fig_create` vector SVG path + `fig_export` SVG)<br>2. Skill `svg-gen` (Python/Cairo flat 2D vector)<br>3. `figma-bridge` (Figma vector) | • **`figcraft`**: Edit live di canvas FigCraft + export `.svg` & `.figcraft`.<br>• **`svg-gen`**: Pure flat 2D SVG/EPS presisi matematis (cocok Adobe Stock / 15+ MP).<br>• **`figma-bridge`**: Langsung masuk project Figma Desktop. |
| **UI / UX / Wireframe / Prototype** | 1. `figcraft` (`figcraft/`)<br>2. `figma-bridge` (`figma-bridge/`, Figma Desktop) | • **`figcraft`**: Native pure-Rust offline, zero-click live window.<br>• **`figma-bridge`**: Sync langsung ke Figma Desktop (butuh plugin bridge aktif). |
| **Presentasi / Slide Deck / PPT** | 1. `office` (`deck_*` DeckCraft)<br>2. Skill `pdf-deck` / `dashi-ppt` | • **`office` (`deck_*`)**: Native `.pptx` editable + smooth Morph transition.<br>• **`pdf-deck`**: HTML slide studio -> vector PDF / PPTX. |
| **Dokumen / Laporan / Surat** | 1. `office` (`word_*` WordCraft)<br>2. `office` (`pdf_*` PdfCraft) | • **`office` (`word_*`)**: Live typing di WordCraft, `.docx` / `.pdf`.<br>• **`office` (`pdf_*`)**: Edit/anotasi/merge/OCR file PDF langsung. |
| **Spreadsheet / Data / Tabel** | 1. `office` (`grid_*` GridCraft) | • **`office` (`grid_*`)**: Native `.xlsx` + formula & chart. |

---

## 3. Format Pertanyaan ke User (`question`)

Saat memberi pilihan ke user, sertakan **hanya MCP yang benar-benar terpasang/aktif** di environment user saat itu, contoh:

- **Opsi 1 (Recommended):** `[Nama MCP/App]` — `[Alasan singkat & format output]`
- **Opsi 2:** `[Nama MCP/App]` — `[Alasan singkat & format output]`
- **Opsi 3:** `[Alternatif lain jika tersedia]`

Setelah user memilih:
1. Load skill spesialis yang sesuai (`artcraft-figcraft`, `artcraft-office`, `svg-gen`, `figma-design`, `taste-design`, dll).
2. Cek status koneksi MCP target (`fig_status` / `office_status`) sebelum mulai membuat karya.
