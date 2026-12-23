use crate::bridge::{extract_text, BridgePool};
use crate::config::{agent_link_status, agent_root, find_binary, App};
use crate::focus;
use serde_json::{json, Value};

pub fn tool_definitions() -> Value {
    json!([
        // === WordCraft (8 tools: full engine + UI + multi-doc + render) ===
        {
            "name": "word_open",
            "description": "Open a WordCraft document (.docx/.doc/.odt/.rtf/.html/.md/.tex/.txt) or create from template (blank|sample|letter|resume|report).",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "path": { "type": "string", "description": "File path inside WordCraft agent folder" },
                    "template": { "type": "string", "enum": ["blank", "sample", "letter", "resume", "report"] },
                    "password": { "type": "string" },
                    "live": { "type": "boolean", "default": true, "description": "Auto-launch visible WordCraft window and drive it live" },
                    "focus": { "type": "boolean", "default": true }
                }
            }
        },
        {
            "name": "word_read",
            "description": "Read WordCraft document content as plain text, structured JSON inspect, open document list, or feature parity.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "mode": { "type": "string", "enum": ["text", "inspect", "list_docs", "parity"], "default": "text" },
                    "doc": { "type": "integer", "description": "Optional document ID" }
                }
            }
        },
        {
            "name": "word_edit",
            "description": "Edit WordCraft document: type text, select text, insert table, run batch commands, set author/track changes, toggle AutoCorrect.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "type_text": { "type": "string", "description": "Text to insert at caret" },
                    "paragraphs": { "type": "boolean", "default": true, "description": "Split newlines into paragraphs" },
                    "autocorrect": { "type": "boolean", "description": "Enable/disable AutoCorrect before typing" },
                    "select": { "type": "string", "description": "Select text before editing" },
                    "occurrence": { "type": "integer", "description": "1-based occurrence for select" },
                    "table": {
                        "type": "object",
                        "properties": {
                            "values": { "type": "array" },
                            "header": { "type": "boolean", "default": true },
                            "style": { "type": "string" }
                        },
                        "required": ["values"]
                    },
                    "commands": { "type": "array", "description": "Batch commands [{command, params}] or command IDs" },
                    "author": { "type": "string", "description": "Set revision/comment author name" },
                    "track_changes": { "type": "boolean", "description": "Explicitly turn Track Changes on/off" },
                    "doc": { "type": "integer" },
                    "live": { "type": "boolean", "default": true, "description": "Type and edit visibly inside the open WordCraft window" },
                    "focus": { "type": "boolean", "default": false }
                }
            }
        },
        {
            "name": "word_save",
            "description": "Save WordCraft document (.docx/.odt/.rtf/.html/.md/.tex/.txt) or export (.pdf/.png). Optionally run strict check & auto-focus WordCraft window.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "path": { "type": "string", "description": "Output path inside WordCraft agent folder" },
                    "strict": { "type": "boolean", "default": false, "description": "Run file.strictReport before saving PDF/PNG" },
                    "doc": { "type": "integer" },
                    "live": { "type": "boolean", "default": true },
                    "focus": { "type": "boolean", "default": true }
                }
            }
        },
        {
            "name": "word_render",
            "description": "Render a WordCraft page as PNG (base64 or saved path) for visual inspection.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "page": { "type": "integer", "default": 1 },
                    "scale": { "type": "number", "default": 2.0 },
                    "doc": { "type": "integer" }
                }
            }
        },
        {
            "name": "word_ui",
            "description": "Drive the live open WordCraft window: ui_inspect, screenshot, click, key, type, or UI commands (tab/dialog/theme/pane_dock).",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "action": { "type": "string", "enum": ["inspect", "screenshot", "click", "key", "type", "tab", "dialog", "theme", "pane_dock"] },
                    "params": { "type": "object", "description": "Action-specific parameters" },
                    "focus": { "type": "boolean", "default": false }
                },
                "required": ["action"]
            }
        },
        {
            "name": "word_doc",
            "description": "Manage multiple WordCraft documents and windows: switch, close, new, arrange, side_by_side.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "action": { "type": "string", "enum": ["switch", "close", "new", "arrange", "side_by_side"] },
                    "id": { "type": "integer", "description": "Document ID" },
                    "window": { "type": "string", "description": "Window key" },
                    "template": { "type": "string" },
                    "force": { "type": "boolean" }
                },
                "required": ["action"]
            }
        },
        {
            "name": "word_folders",
            "description": "Show WordCraft active agent read/write folders.",
            "inputSchema": { "type": "object", "properties": {} }
        },

        // === GridCraft (4 tools) ===
        {
            "name": "grid_open",
            "description": "Open a GridCraft workbook (.xlsx/.csv/.tsv) or sample (sales|budget|grades).",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "path": { "type": "string" },
                    "sample": { "type": "string", "enum": ["sales", "budget", "grades"] },
                    "focus": { "type": "boolean", "default": false }
                }
            }
        },
        {
            "name": "grid_read",
            "description": "Read GridCraft range, cell, workbook structure, or list worksheet functions.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "mode": { "type": "string", "enum": ["range", "inspect", "cell", "functions"], "default": "range" },
                    "range": { "type": "string" },
                    "cell": { "type": "string" },
                    "sheet": { "type": "string" },
                    "formulas": { "type": "boolean" },
                    "formatted": { "type": "boolean" },
                    "query": { "type": "string" },
                    "doc": { "type": "integer" }
                }
            }
        },
        {
            "name": "grid_edit",
            "description": "Edit GridCraft: write range/cell values & formulas, format range, insert chart, create table, sort, filter, or run commands.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "range": { "type": "string" },
                    "values": { "type": "array", "description": "2D array of values/formulas" },
                    "cell": { "type": "string" },
                    "input": { "type": "string" },
                    "format": { "type": "object" },
                    "chart": { "type": "object" },
                    "table": { "type": "object" },
                    "command": { "type": "string" },
                    "params": { "type": "object" },
                    "doc": { "type": "integer" },
                    "focus": { "type": "boolean", "default": false }
                }
            }
        },
        {
            "name": "grid_save",
            "description": "Save GridCraft workbook and optionally focus GridCraft window.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "path": { "type": "string" },
                    "doc": { "type": "integer" },
                    "focus": { "type": "boolean", "default": true }
                }
            }
        },

        // === DeckCraft (4 tools) ===
        {
            "name": "deck_open",
            "description": "Open a DeckCraft presentation (.pptx) or create new presentation.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "path": { "type": "string" },
                    "theme": { "type": "string" },
                    "blank": { "type": "boolean" },
                    "focus": { "type": "boolean", "default": false }
                }
            }
        },
        {
            "name": "deck_read",
            "description": "Inspect DeckCraft presentation or specific slide, or render slide PNG.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "mode": { "type": "string", "enum": ["inspect", "slide", "render"], "default": "inspect" },
                    "index": { "type": "integer" },
                    "scale": { "type": "number" }
                }
            }
        },
        {
            "name": "deck_edit",
            "description": "Edit DeckCraft: add slide, add shape/textbox/table/chart/picture, set text, or run batch commands.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "add_slide": { "type": "object" },
                    "add_text_box": { "type": "object" },
                    "add_shape": { "type": "object" },
                    "set_text": { "type": "object" },
                    "commands": { "type": "array" },
                    "focus": { "type": "boolean", "default": false }
                }
            }
        },
        {
            "name": "deck_save",
            "description": "Save DeckCraft (.pptx) or export (.pdf/.png/.gif) and optionally focus DeckCraft window.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "path": { "type": "string" },
                    "format": { "type": "string" },
                    "focus": { "type": "boolean", "default": true }
                }
            }
        },

        // === PdfCraft (4 tools) ===
        {
            "name": "pdf_open",
            "description": "Open a PDF document in PdfCraft.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "path": { "type": "string" },
                    "password": { "type": "string" },
                    "focus": { "type": "boolean", "default": false }
                },
                "required": ["path"]
            }
        },
        {
            "name": "pdf_read",
            "description": "Read PdfCraft document: info, extract text, find text, list open docs, or render page.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "mode": { "type": "string", "enum": ["text", "info", "find", "list", "render"], "default": "text" },
                    "doc": { "type": "integer", "default": 1 },
                    "pages": { "type": "string" },
                    "page": { "type": "integer", "default": 1 },
                    "query": { "type": "string" },
                    "dpi": { "type": "integer" }
                }
            }
        },
        {
            "name": "pdf_edit",
            "description": "Edit PdfCraft document by calling any PdfCraft tool (comment_add, page_rotate, page_delete, form_fill, doc_combine, doc_split, ocr_recognize, etc.).",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "tool": { "type": "string", "description": "PdfCraft MCP tool name" },
                    "args": { "type": "object", "description": "Arguments for the tool" },
                    "focus": { "type": "boolean", "default": false }
                },
                "required": ["tool"]
            }
        },
        {
            "name": "pdf_save",
            "description": "Save PdfCraft document and optionally focus PdfCraft window.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "doc": { "type": "integer", "default": 1 },
                    "path": { "type": "string" },
                    "full": { "type": "boolean" },
                    "focus": { "type": "boolean", "default": true }
                }
            }
        },

        // === Global (4 tools) ===
        {
            "name": "office_execute",
            "description": "Universal escape hatch: run any native engine command or MCP tool on word|grid|deck|pdf.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "app": { "type": "string", "enum": ["word", "grid", "deck", "pdf"] },
                    "command": { "type": "string", "description": "Engine command ID (or PdfCraft tool name)" },
                    "params": { "type": "object" },
                    "doc": { "type": "integer" },
                    "focus": { "type": "boolean", "default": false }
                },
                "required": ["app", "command"]
            }
        },
        {
            "name": "office_commands",
            "description": "Search available commands across word|grid|deck|pdf so you never guess command IDs.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "app": { "type": "string", "enum": ["word", "grid", "deck", "pdf"] },
                    "query": { "type": "string" }
                },
                "required": ["app"]
            }
        },
        {
            "name": "office_focus",
            "description": "Switch/raise the desktop window of word|grid|deck|pdf to the foreground.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "app": { "type": "string", "enum": ["word", "grid", "deck", "pdf"] }
                },
                "required": ["app"]
            }
        },
        {
            "name": "office_status",
            "description": "Check installed binaries, agent folders, and live window agent-link status for all ArtCraft office apps.",
            "inputSchema": { "type": "object", "properties": {} }
        }
    ])
}

pub fn dispatch(pool: &mut BridgePool, name: &str, args: Value) -> Result<Value, String> {
    let focus_after = args.get("focus").and_then(|v| v.as_bool()).unwrap_or(false);

    let (maybe_app, result) = match name {
        // === WordCraft ===
        "word_open" => {
            let live = args.get("live").and_then(|v| v.as_bool()).unwrap_or(true);
            let res = if live {
                if let Some(path) = args.get("path").and_then(|v| v.as_str()) {
                    let mut p = json!({ "path": path });
                    if let Some(pw) = args.get("password") {
                        p["password"] = pw.clone();
                    }
                    let r = pool.word_live.execute("file.open", p, None)?;
                    json!({ "content": [{ "type": "text", "text": serde_json::to_string_pretty(&r).unwrap_or_default() }] })
                } else {
                    let tpl = args.get("template").and_then(|v| v.as_str()).unwrap_or("blank");
                    let r = pool.word_live.execute("file.new", json!({ "template": tpl }), None)?;
                    json!({ "content": [{ "type": "text", "text": serde_json::to_string_pretty(&r).unwrap_or_default() }] })
                }
            } else if let Some(path) = args.get("path").and_then(|v| v.as_str()) {
                let mut p = json!({ "path": path });
                if let Some(pw) = args.get("password") {
                    p["password"] = pw.clone();
                }
                pool.call_tool(App::Word, "open_document", p)?
            } else {
                let tpl = args.get("template").and_then(|v| v.as_str()).unwrap_or("blank");
                pool.call_tool(App::Word, "new_document", json!({ "template": tpl }))?
            };
            let do_focus = args.get("focus").and_then(|v| v.as_bool()).unwrap_or(live);
            return finalize_with_focus(App::Word, res, do_focus);
        }
        "word_read" => {
            let mode = args.get("mode").and_then(|v| v.as_str()).unwrap_or("text");
            let doc = args.get("doc").cloned();
            let mut p = json!({});
            if let Some(d) = doc {
                p["doc"] = d;
            }
            let tool = match mode {
                "inspect" => "inspect_document",
                "list_docs" => "list_documents",
                "parity" => "parity",
                _ => "get_text",
            };
            let res = pool.call_tool(App::Word, tool, if mode == "list_docs" || mode == "parity" { json!({}) } else { p })?;
            (None, res)
        }
        "word_edit" => {
            let live = args.get("live").and_then(|v| v.as_bool()).unwrap_or(true);
            let doc = args.get("doc").cloned();
            let mut outputs: Vec<String> = Vec::new();

            if live {
                if let Some(author) = args.get("author").and_then(|v| v.as_str()) {
                    let r = pool.word_live.execute("file.setAuthor", json!({ "name": author }), doc.clone())?;
                    outputs.push(format!("author: {}", serde_json::to_string(&r).unwrap_or_default()));
                }
                if let Some(tc) = args.get("track_changes").and_then(|v| v.as_bool()) {
                    let r = pool.word_live.execute("review.trackChanges", json!({ "value": tc }), doc.clone())?;
                    outputs.push(format!("track_changes: {}", serde_json::to_string(&r).unwrap_or_default()));
                }
                if let Some(ac) = args.get("autocorrect").and_then(|v| v.as_bool()) {
                    let r = pool.word_live.execute("tools.autocorrect", json!({ "enabled": ac }), doc.clone())?;
                    outputs.push(format!("autocorrect: {}", serde_json::to_string(&r).unwrap_or_default()));
                }
                if let Some(sel) = args.get("select").and_then(|v| v.as_str()) {
                    let mut p = json!({ "text": sel });
                    if let Some(occ) = args.get("occurrence") { p["occurrence"] = occ.clone(); }
                    let r = pool.word_live.execute("edit.findSelect", p, doc.clone())?;
                    outputs.push(format!("select: {}", serde_json::to_string(&r).unwrap_or_default()));
                }
                if let Some(txt) = args.get("type_text").and_then(|v| v.as_str()) {
                    let paragraphs = args.get("paragraphs").and_then(|v| v.as_bool()).unwrap_or(true);
                    pool.word_live.type_live(txt, paragraphs, doc.clone())?;
                    outputs.push(format!("type_text: typed {} chars live", txt.chars().count()));
                }
                if let Some(tbl) = args.get("table") {
                    let rows = tbl.get("values").and_then(|v| v.as_array()).map(|a| a.len()).unwrap_or(1);
                    let cols = tbl.get("values").and_then(|v| v.as_array()).and_then(|a| a.first()).and_then(|r| r.as_array()).map(|c| c.len()).unwrap_or(1);
                    let r = pool.word_live.execute("table.insert", json!({ "rows": rows, "cols": cols }), doc.clone())?;
                    if let Some(vals) = tbl.get("values").and_then(|v| v.as_array()) {
                        for (ri, row) in vals.iter().enumerate() {
                            if let Some(cells) = row.as_array() {
                                for (ci, val) in cells.iter().enumerate() {
                                    let s = val.as_str().map(|x| x.to_string()).unwrap_or_else(|| val.to_string());
                                    if !s.is_empty() {
                                        let _ = pool.word_live.execute("text.insert", json!({ "text": s }), doc.clone());
                                    }
                                    if ci + 1 < cells.len() || ri + 1 < vals.len() {
                                        let _ = pool.word_live.execute("table.nextCell", json!({}), doc.clone());
                                    }
                                }
                            }
                        }
                    }
                    outputs.push(format!("table: {}", serde_json::to_string(&r).unwrap_or_default()));
                }
                if let Some(cmds) = args.get("commands").and_then(|v| v.as_array()) {
                    for cmd_item in cmds {
                        let (cid, cparams) = if let Some(s) = cmd_item.as_str() {
                            (s, json!({}))
                        } else {
                            let cid = cmd_item.get("command").and_then(|c| c.as_str()).unwrap_or("");
                            let cparams = cmd_item.get("params").cloned().unwrap_or_else(|| json!({}));
                            (cid, cparams)
                        };
                        if cid.is_empty() {
                            return Err("command entry missing `command` string".into());
                        }
                        let r = pool.word_live.execute(cid, cparams, doc.clone())?;
                        outputs.push(format!("{cid}: {}", serde_json::to_string(&r).unwrap_or_default()));
                    }
                }
            } else {
                if let Some(author) = args.get("author").and_then(|v| v.as_str()) {
                    let mut p = json!({ "command": "file.setAuthor", "params": { "name": author } });
                    if let Some(d) = &doc { p["doc"] = d.clone(); }
                    let r = pool.call_tool(App::Word, "execute", p)?;
                    outputs.push(format!("author: {}", extract_text(&r)));
                }
                if let Some(tc) = args.get("track_changes").and_then(|v| v.as_bool()) {
                    let mut p = json!({ "command": "review.trackChanges", "params": { "value": tc } });
                    if let Some(d) = &doc { p["doc"] = d.clone(); }
                    let r = pool.call_tool(App::Word, "execute", p)?;
                    outputs.push(format!("track_changes: {}", extract_text(&r)));
                }
                if let Some(ac) = args.get("autocorrect").and_then(|v| v.as_bool()) {
                    let mut p = json!({ "command": "tools.autocorrect", "params": { "enabled": ac } });
                    if let Some(d) = &doc { p["doc"] = d.clone(); }
                    let r = pool.call_tool(App::Word, "execute", p)?;
                    outputs.push(format!("autocorrect: {}", extract_text(&r)));
                }
                if let Some(sel) = args.get("select").and_then(|v| v.as_str()) {
                    let mut p = json!({ "text": sel });
                    if let Some(occ) = args.get("occurrence") { p["occurrence"] = occ.clone(); }
                    if let Some(d) = &doc { p["doc"] = d.clone(); }
                    let r = pool.call_tool(App::Word, "select_text", p)?;
                    outputs.push(format!("select: {}", extract_text(&r)));
                }
                if let Some(txt) = args.get("type_text").and_then(|v| v.as_str()) {
                    let paragraphs = args.get("paragraphs").and_then(|v| v.as_bool()).unwrap_or(true);
                    let mut p = json!({ "text": txt, "paragraphs": paragraphs });
                    if let Some(d) = &doc { p["doc"] = d.clone(); }
                    let r = pool.call_tool(App::Word, "type_text", p)?;
                    outputs.push(format!("type_text: {}", extract_text(&r)));
                }
                if let Some(tbl) = args.get("table") {
                    let mut p = tbl.clone();
                    if let Some(d) = &doc { p["doc"] = d.clone(); }
                    let r = pool.call_tool(App::Word, "insert_table", p)?;
                    outputs.push(format!("table: {}", extract_text(&r)));
                }
                if let Some(cmds) = args.get("commands") {
                    let mut p = json!({ "commands": cmds });
                    if let Some(d) = &doc { p["doc"] = d.clone(); }
                    let r = pool.call_tool(App::Word, "batch", p)?;
                    outputs.push(format!("batch: {}", extract_text(&r)));
                }
            }
            if outputs.is_empty() {
                return Err("word_edit requires at least one of: type_text, select, table, commands, author, track_changes, autocorrect".into());
            }
            (Some(App::Word), json!({ "content": [{ "type": "text", "text": outputs.join("\n") }] }))
        }
        "word_save" => {
            let live = args.get("live").and_then(|v| v.as_bool()).unwrap_or(true);
            let doc = args.get("doc").cloned();
            let strict = args.get("strict").and_then(|v| v.as_bool()).unwrap_or(false);
            if strict {
                let mut sp = json!({ "command": "file.strictReport", "params": {} });
                if let Some(d) = &doc { sp["doc"] = d.clone(); }
                let sr = if live {
                    let r = pool.word_live.execute("file.strictReport", json!({}), doc.clone())?;
                    json!({ "content": [{ "type": "text", "text": serde_json::to_string(&r).unwrap_or_default() }] })
                } else {
                    pool.call_tool(App::Word, "execute", sp)?
                };
                let stxt = extract_text(&sr);
                let is_failed = serde_json::from_str::<Value>(&stxt)
                    .ok()
                    .and_then(|v| v.get("strict").and_then(|s| s.as_str()).map(|s| s == "failed"))
                    .unwrap_or(false);
                if is_failed {
                    return Err(format!("strict check failed: {stxt}"));
                }
            }
            let res = if live {
                let r = if let Some(path) = args.get("path").and_then(|v| v.as_str()) {
                    pool.word_live.execute("file.saveAs", json!({ "path": path }), doc)?
                } else {
                    pool.word_live.execute("file.save", json!({}), doc)?
                };
                json!({ "content": [{ "type": "text", "text": serde_json::to_string_pretty(&r).unwrap_or_default() }] })
            } else {
                let mut p = json!({});
                if let Some(path) = args.get("path") { p["path"] = path.clone(); }
                if let Some(d) = doc { p["doc"] = d; }
                pool.call_tool(App::Word, "save_document", p)?
            };
            let do_focus = args.get("focus").and_then(|v| v.as_bool()).unwrap_or(true);
            return finalize_with_focus(App::Word, res, do_focus);
        }
        "word_render" => {
            let mut p = json!({});
            if let Some(pg) = args.get("page") { p["page"] = pg.clone(); }
            if let Some(sc) = args.get("scale") { p["scale"] = sc.clone(); }
            if let Some(d) = args.get("doc") { p["doc"] = d.clone(); }
            let res = pool.call_tool(App::Word, "render_page", p)?;
            (None, res)
        }
        "word_ui" => {
            let action = args.get("action").and_then(|v| v.as_str()).ok_or("missing action")?;
            let params = args.get("params").cloned().unwrap_or_else(|| json!({}));
            let res = match action {
                "inspect" => pool.call_tool(App::Word, "ui_inspect", json!({}))?,
                "screenshot" => pool.call_tool(App::Word, "screenshot", json!({}))?,
                "click" => pool.call_tool(App::Word, "click", params)?,
                "key" => pool.call_tool(App::Word, "key", params)?,
                "type" => pool.call_tool(App::Word, "execute", json!({ "command": "ui.type", "params": params }))?,
                "tab" => pool.call_tool(App::Word, "execute", json!({ "command": "ui.tab", "params": params }))?,
                "dialog" => pool.call_tool(App::Word, "execute", json!({ "command": "ui.dialog", "params": params }))?,
                "theme" => pool.call_tool(App::Word, "execute", json!({ "command": "ui.theme", "params": params }))?,
                "pane_dock" => pool.call_tool(App::Word, "execute", json!({ "command": "ui.paneDock", "params": params }))?,
                other => return Err(format!("unknown word_ui action: {other}")),
            };
            (Some(App::Word), res)
        }
        "word_doc" => {
            let action = args.get("action").and_then(|v| v.as_str()).ok_or("missing action")?;
            let res = match action {
                "new" => {
                    let tpl = args.get("template").and_then(|v| v.as_str()).unwrap_or("blank");
                    pool.call_tool(App::Word, "new_document", json!({ "template": tpl }))?
                }
                "switch" => {
                    let mut p = json!({});
                    if let Some(id) = args.get("id") { p["id"] = id.clone(); }
                    if let Some(w) = args.get("window") { p["window"] = w.clone(); }
                    pool.call_tool(App::Word, "execute", json!({ "command": "view.switchWindows", "params": p }))?
                }
                "close" => {
                    let mut p = json!({});
                    if let Some(id) = args.get("id") { p["id"] = id.clone(); }
                    if let Some(f) = args.get("force") { p["force"] = f.clone(); }
                    pool.call_tool(App::Word, "execute", json!({ "command": "file.closeDocument", "params": p }))?
                }
                "arrange" => pool.call_tool(App::Word, "execute", json!({ "command": "view.arrangeAll", "params": {} }))?,
                "side_by_side" => {
                    let mut p = json!({});
                    if let Some(w) = args.get("window") { p["window"] = w.clone(); }
                    pool.call_tool(App::Word, "execute", json!({ "command": "view.sideBySide", "params": p }))?
                }
                other => return Err(format!("unknown word_doc action: {other}")),
            };
            (Some(App::Word), res)
        }
        "word_folders" => {
            let res = pool.call_tool(App::Word, "agent_folders", json!({}))?;
            (None, res)
        }

        // === GridCraft ===
        "grid_open" => {
            let res = if let Some(path) = args.get("path").and_then(|v| v.as_str()) {
                pool.call_tool(App::Grid, "open_workbook", json!({ "path": path }))?
            } else {
                let mut p = json!({});
                if let Some(s) = args.get("sample") { p["sample"] = s.clone(); }
                pool.call_tool(App::Grid, "new_workbook", p)?
            };
            (Some(App::Grid), res)
        }
        "grid_read" => {
            let mode = args.get("mode").and_then(|v| v.as_str()).unwrap_or("range");
            let mut p = json!({});
            for k in ["range", "cell", "sheet", "formulas", "formatted", "doc"] {
                if let Some(v) = args.get(k) { p[k] = v.clone(); }
            }
            let res = match mode {
                "inspect" => pool.call_tool(App::Grid, "inspect_workbook", p)?,
                "cell" => pool.call_tool(App::Grid, "get_cell", p)?,
                "functions" => {
                    let mut fp = json!({});
                    if let Some(q) = args.get("query") { fp["search"] = q.clone(); }
                    pool.call_tool(App::Grid, "list_functions", fp)?
                }
                _ => pool.call_tool(App::Grid, "read_range", p)?,
            };
            (None, res)
        }
        "grid_edit" => {
            let doc = args.get("doc").cloned();
            let mut outputs: Vec<String> = Vec::new();
            if let (Some(range), Some(values)) = (args.get("range"), args.get("values")) {
                let mut p = json!({ "range": range, "values": values });
                if let Some(d) = &doc { p["doc"] = d.clone(); }
                let r = pool.call_tool(App::Grid, "write_range", p)?;
                outputs.push(extract_text(&r));
            }
            if let (Some(cell), Some(input)) = (args.get("cell"), args.get("input")) {
                let mut p = json!({ "cell": cell, "input": input });
                if let Some(d) = &doc { p["doc"] = d.clone(); }
                let r = pool.call_tool(App::Grid, "set_cell", p)?;
                outputs.push(extract_text(&r));
            }
            if let Some(fmt) = args.get("format") {
                let mut p = fmt.clone();
                if let Some(d) = &doc { p["doc"] = d.clone(); }
                let r = pool.call_tool(App::Grid, "format_range", p)?;
                outputs.push(extract_text(&r));
            }
            if let Some(ch) = args.get("chart") {
                let mut p = ch.clone();
                if let Some(d) = &doc { p["doc"] = d.clone(); }
                let r = pool.call_tool(App::Grid, "insert_chart", p)?;
                outputs.push(extract_text(&r));
            }
            if let Some(tbl) = args.get("table") {
                let mut p = tbl.clone();
                if let Some(d) = &doc { p["doc"] = d.clone(); }
                let r = pool.call_tool(App::Grid, "create_table", p)?;
                outputs.push(extract_text(&r));
            }
            if let Some(cmd) = args.get("command").and_then(|v| v.as_str()) {
                let mut p = json!({ "command": cmd, "params": args.get("params").cloned().unwrap_or(json!({})) });
                if let Some(d) = &doc { p["doc"] = d.clone(); }
                let r = pool.call_tool(App::Grid, "execute_command", p)?;
                outputs.push(extract_text(&r));
            }
            if outputs.is_empty() {
                return Err("grid_edit requires range+values, cell+input, format, chart, table, or command".into());
            }
            (Some(App::Grid), json!({ "content": [{ "type": "text", "text": outputs.join("\n") }] }))
        }
        "grid_save" => {
            let mut p = json!({});
            if let Some(path) = args.get("path") { p["path"] = path.clone(); }
            if let Some(d) = args.get("doc") { p["doc"] = d.clone(); }
            let res = pool.call_tool(App::Grid, "save_workbook", p)?;
            let do_focus = args.get("focus").and_then(|v| v.as_bool()).unwrap_or(true);
            return finalize_with_focus(App::Grid, res, do_focus);
        }

        // === DeckCraft ===
        "deck_open" => {
            let res = if let Some(path) = args.get("path").and_then(|v| v.as_str()) {
                pool.call_tool(App::Deck, "open_presentation", json!({ "path": path }))?
            } else {
                let mut p = json!({});
                if let Some(t) = args.get("theme") { p["theme"] = t.clone(); }
                if let Some(b) = args.get("blank") { p["blank"] = b.clone(); }
                pool.call_tool(App::Deck, "new_presentation", p)?
            };
            (Some(App::Deck), res)
        }
        "deck_read" => {
            let mode = args.get("mode").and_then(|v| v.as_str()).unwrap_or("inspect");
            let res = match mode {
                "slide" => {
                    let mut p = json!({});
                    if let Some(i) = args.get("index") { p["index"] = i.clone(); }
                    pool.call_tool(App::Deck, "inspect_slide", p)?
                }
                "render" => {
                    let mut p = json!({});
                    if let Some(i) = args.get("index") { p["slide"] = i.clone(); }
                    if let Some(s) = args.get("scale") { p["scale"] = s.clone(); }
                    pool.call_tool(App::Deck, "render_slide", p)?
                }
                _ => pool.call_tool(App::Deck, "inspect_document", json!({}))?,
            };
            (None, res)
        }
        "deck_edit" => {
            let mut outputs: Vec<String> = Vec::new();
            for (field, tool) in [
                ("add_slide", "add_slide"),
                ("add_text_box", "add_text_box"),
                ("add_shape", "add_shape"),
                ("set_text", "set_text"),
            ] {
                if let Some(val) = args.get(field) {
                    let r = pool.call_tool(App::Deck, tool, val.clone())?;
                    outputs.push(extract_text(&r));
                }
            }
            if let Some(cmds) = args.get("commands") {
                let r = pool.call_tool(App::Deck, "batch", json!({ "commands": cmds }))?;
                outputs.push(extract_text(&r));
            }
            if outputs.is_empty() {
                return Err("deck_edit requires add_slide, add_text_box, add_shape, set_text, or commands".into());
            }
            (Some(App::Deck), json!({ "content": [{ "type": "text", "text": outputs.join("\n") }] }))
        }
        "deck_save" => {
            let path = args.get("path").and_then(|v| v.as_str()).unwrap_or("");
            let res = if !path.is_empty() && !path.to_ascii_lowercase().ends_with(".pptx") {
                let mut p = json!({ "path": path });
                if let Some(f) = args.get("format") { p["format"] = f.clone(); }
                pool.call_tool(App::Deck, "export", p)?
            } else {
                let mut p = json!({});
                if !path.is_empty() { p["path"] = json!(path); }
                pool.call_tool(App::Deck, "save_presentation", p)?
            };
            let do_focus = args.get("focus").and_then(|v| v.as_bool()).unwrap_or(true);
            return finalize_with_focus(App::Deck, res, do_focus);
        }

        // === PdfCraft ===
        "pdf_open" => {
            let mut p = json!({ "path": args.get("path").ok_or("missing path")? });
            if let Some(pw) = args.get("password") { p["password"] = pw.clone(); }
            let res = pool.call_tool(App::Pdf, "doc_open", p)?;
            (Some(App::Pdf), res)
        }
        "pdf_read" => {
            let mode = args.get("mode").and_then(|v| v.as_str()).unwrap_or("text");
            let doc = args.get("doc").cloned().unwrap_or(json!(1));
            let res = match mode {
                "info" => pool.call_tool(App::Pdf, "doc_info", json!({ "doc": doc }))?,
                "list" => pool.call_tool(App::Pdf, "doc_list", json!({}))?,
                "find" => {
                    let q = args.get("query").ok_or("missing query for pdf_read mode=find")?;
                    pool.call_tool(App::Pdf, "text_find", json!({ "doc": doc, "query": q }))?
                }
                "render" => {
                    let mut p = json!({ "doc": doc, "page": args.get("page").cloned().unwrap_or(json!(1)) });
                    if let Some(dpi) = args.get("dpi") { p["dpi"] = dpi.clone(); }
                    pool.call_tool(App::Pdf, "page_render", p)?
                }
                _ => {
                    let mut p = json!({ "doc": doc });
                    if let Some(pages) = args.get("pages") { p["pages"] = pages.clone(); }
                    pool.call_tool(App::Pdf, "text_extract", p)?
                }
            };
            (None, res)
        }
        "pdf_edit" => {
            let tool = args.get("tool").and_then(|v| v.as_str()).ok_or("missing tool")?;
            let tool_args = args.get("args").cloned().unwrap_or_else(|| json!({}));
            let res = pool.call_tool(App::Pdf, tool, tool_args)?;
            (Some(App::Pdf), res)
        }
        "pdf_save" => {
            let doc = args.get("doc").cloned().unwrap_or(json!(1));
            let mut p = json!({ "doc": doc });
            if let Some(path) = args.get("path") { p["path"] = path.clone(); }
            if let Some(full) = args.get("full") { p["full"] = full.clone(); }
            let res = pool.call_tool(App::Pdf, "doc_save", p)?;
            let do_focus = args.get("focus").and_then(|v| v.as_bool()).unwrap_or(true);
            return finalize_with_focus(App::Pdf, res, do_focus);
        }

        // === Global ===
        "office_execute" => {
            let app_str = args.get("app").and_then(|v| v.as_str()).ok_or("missing app")?;
            let app = App::from_str(app_str).ok_or_else(|| format!("unknown app: {app_str}"))?;
            let command = args.get("command").and_then(|v| v.as_str()).ok_or("missing command")?;
            let params = args.get("params").cloned().unwrap_or_else(|| json!({}));
            let res = match app {
                App::Word => {
                    let mut p = json!({ "command": command, "params": params });
                    if let Some(d) = args.get("doc") { p["doc"] = d.clone(); }
                    pool.call_tool(App::Word, "execute", p)?
                }
                App::Grid => {
                    let mut p = json!({ "command": command, "params": params });
                    if let Some(d) = args.get("doc") { p["doc"] = d.clone(); }
                    pool.call_tool(App::Grid, "execute_command", p)?
                }
                App::Deck => pool.call_tool(App::Deck, "run_command", json!({ "command": command, "params": params }))?,
                App::Pdf => pool.call_tool(App::Pdf, command, params)?,
            };
            (Some(app), res)
        }
        "office_commands" => {
            let app_str = args.get("app").and_then(|v| v.as_str()).ok_or("missing app")?;
            let app = App::from_str(app_str).ok_or_else(|| format!("unknown app: {app_str}"))?;
            let query = args.get("query").and_then(|v| v.as_str());
            let res = match app {
                App::Word => pool.call_tool(App::Word, "list_commands", query.map(|q| json!({ "query": q })).unwrap_or(json!({})))?,
                App::Grid => pool.call_tool(App::Grid, "list_commands", query.map(|q| json!({ "search": q })).unwrap_or(json!({})))?,
                App::Deck => pool.call_tool(App::Deck, "list_commands", query.map(|q| json!({ "filter": q })).unwrap_or(json!({})))?,
                App::Pdf => pool.call_tool(App::Pdf, "command_list", query.map(|q| json!({ "filter": q })).unwrap_or(json!({})))?,
            };
            (None, res)
        }
        "office_focus" => {
            let app_str = args.get("app").and_then(|v| v.as_str()).ok_or("missing app")?;
            let app = App::from_str(app_str).ok_or_else(|| format!("unknown app: {app_str}"))?;
            let msg = focus::raise(app)?;
            return Ok(json!({ "content": [{ "type": "text", "text": msg }] }));
        }
        "office_status" => {
            let apps: Vec<Value> = App::all()
                .into_iter()
                .map(|app| {
                    json!({
                        "app": app.display_name(),
                        "cli_installed": find_binary(app.cli_name()).map(|p| p.display().to_string()),
                        "gui_installed": find_binary(app.gui_name()).map(|p| p.display().to_string()),
                        "agent_folder": agent_root(app).display().to_string(),
                        "agent_link": agent_link_status(app),
                    })
                })
                .collect();
            let payload = json!({
                "gateway": concat!("artcraft-office-mcp ", env!("CARGO_PKG_VERSION")),
                "launcher": find_binary("artcraft-launcher").map(|p| p.display().to_string()),
                "apps": apps
            });
            return Ok(json!({
                "content": [{ "type": "text", "text": serde_json::to_string_pretty(&payload).unwrap_or_default() }]
            }));
        }

        _ => return Err(format!("unknown tool: {name}")),
    };

    if focus_after {
        if let Some(app) = maybe_app {
            return finalize_with_focus(app, result, true);
        }
    }
    Ok(result)
}

fn finalize_with_focus(app: App, mut result: Value, do_focus: bool) -> Result<Value, String> {
    if !do_focus {
        return Ok(result);
    }
    let note = match focus::raise(app) {
        Ok(msg) => format!("[window: {msg}]"),
        Err(err) => format!("[window focus skipped: {err}]"),
    };
    if let Some(arr) = result.get_mut("content").and_then(|c| c.as_array_mut()) {
        arr.push(json!({ "type": "text", "text": note }));
    }
    Ok(result)
}
