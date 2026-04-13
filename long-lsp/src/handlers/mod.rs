use serde_json::{json, Value};
use crate::state::ServerState;

pub fn handle_message(state: &mut ServerState, msg: &Value) -> Option<Value> {
    let method = msg.get("method")?.as_str()?;
    let id = msg.get("id");
    let params = msg.get("params").cloned().unwrap_or(json!({}));

    eprintln!("[LSP] <- {}", method);

    match method {
        "initialize" => {
            state.initialized = true;
            Some(make_response(id, json!({
                "capabilities": {
                    "textDocumentSync": {
                        "openClose": true,
                        "change": 1,
                        "save": { "includeText": true }
                    },
                    "completionProvider": {
                        "triggerCharacters": [".", ":", "\""],
                        "resolveProvider": false
                    },
                    "hoverProvider": true,
                    "definitionProvider": true,
                    "documentSymbolProvider": true,
                    "documentFormattingProvider": true,
                    "diagnosticProvider": {
                        "interFileDependencies": false,
                        "workspaceDiagnostics": false
                    }
                },
                "serverInfo": {
                    "name": "long-lsp",
                    "version": "0.1.0"
                }
            })))
        }

        "initialized" => None,

        "shutdown" => {
            state.shutdown_requested = true;
            Some(make_response(id, json!(null)))
        }

        "exit" => {
            state.shutdown_requested = true;
            None
        }

        "textDocument/didOpen" => {
            if let Some(td) = params.get("textDocument") {
                let uri = td["uri"].as_str().unwrap_or("").to_string();
                let text = td["text"].as_str().unwrap_or("").to_string();
                let version = td["version"].as_i64().unwrap_or(0);
                state.open_document(uri.clone(), text, version);
                publish_diagnostics(state, &uri)
            } else {
                None
            }
        }

        "textDocument/didChange" => {
            if let Some(td) = params.get("textDocument") {
                let uri = td["uri"].as_str().unwrap_or("").to_string();
                let version = td["version"].as_i64().unwrap_or(0);
                if let Some(changes) = params.get("contentChanges").and_then(|c| c.as_array()) {
                    if let Some(change) = changes.first() {
                        let text = change["text"].as_str().unwrap_or("").to_string();
                        state.update_document(&uri, text, version);
                        return publish_diagnostics(state, &uri);
                    }
                }
            }
            None
        }

        "textDocument/didSave" => {
            if let Some(td) = params.get("textDocument") {
                let uri = td["uri"].as_str().unwrap_or("").to_string();
                if let Some(text) = params.get("text").and_then(|t| t.as_str()) {
                    state.update_document(&uri, text.to_string(), 0);
                }
                publish_diagnostics(state, &uri)
            } else {
                None
            }
        }

        "textDocument/didClose" => {
            if let Some(td) = params.get("textDocument") {
                let uri = td["uri"].as_str().unwrap_or("");
                state.documents.remove(uri);
            }
            None
        }

        "textDocument/completion" => {
            let uri = get_uri(&params);
            let (line, col) = get_position(&params);
            let items = state.get_completions_at(&uri, line, col);
            let lsp_items: Vec<Value> = items.iter().map(|item| {
                json!({
                    "label": item.label,
                    "kind": item.kind,
                    "detail": item.detail,
                    "insertText": item.insert_text,
                    "insertTextFormat": item.insert_text_format,
                })
            }).collect();
            Some(make_response(id, json!(lsp_items)))
        }

        "textDocument/hover" => {
            let uri = get_uri(&params);
            let (line, col) = get_position(&params);
            match state.get_hover(&uri, line, col) {
                Some(content) => Some(make_response(id, json!({
                    "contents": {
                        "kind": "markdown",
                        "value": content,
                    }
                }))),
                None => Some(make_response(id, json!(null))),
            }
        }

        "textDocument/definition" => {
            let uri = get_uri(&params);
            let (line, col) = get_position(&params);
            match state.get_definition(&uri, line, col) {
                Some((target_uri, target_line, target_col)) => {
                    Some(make_response(id, json!({
                        "uri": target_uri,
                        "range": {
                            "start": { "line": target_line.saturating_sub(1), "character": target_col.saturating_sub(1) },
                            "end": { "line": target_line.saturating_sub(1), "character": target_col }
                        }
                    })))
                }
                None => Some(make_response(id, json!(null))),
            }
        }

        "textDocument/documentSymbol" => {
            let uri = get_uri(&params);
            let symbols = state.get_document_symbols(&uri);
            let lsp_symbols: Vec<Value> = symbols.iter().map(|sym| {
                let kind = match sym.kind {
                    crate::state::SymbolKind::Function | crate::state::SymbolKind::Coroutine => 12,
                    crate::state::SymbolKind::Variable => 13,
                    crate::state::SymbolKind::Constant => 14,
                    crate::state::SymbolKind::Struct => 23,
                    crate::state::SymbolKind::Enum => 10,
                    crate::state::SymbolKind::Field => 8,
                    crate::state::SymbolKind::Method => 6,
                    crate::state::SymbolKind::Parameter => 13,
                };
                json!({
                    "name": sym.name,
                    "kind": kind,
                    "detail": sym.detail,
                    "range": {
                        "start": { "line": sym.line.saturating_sub(1), "character": sym.col.saturating_sub(1) },
                        "end": { "line": sym.line.saturating_sub(1), "character": sym.col + sym.name.len() }
                    },
                    "selectionRange": {
                        "start": { "line": sym.line.saturating_sub(1), "character": sym.col.saturating_sub(1) },
                        "end": { "line": sym.line.saturating_sub(1), "character": sym.col + sym.name.len() }
                    }
                })
            }).collect();
            Some(make_response(id, json!(lsp_symbols)))
        }

        "textDocument/formatting" => {
            let uri = get_uri(&params);
            match state.format_document(&uri) {
                Some(formatted) => {
                    let doc = state.documents.get(&uri);
                    let line_count = doc.map(|d| d.content.lines().count()).unwrap_or(1);
                    Some(make_response(id, json!([{
                        "range": {
                            "start": { "line": 0, "character": 0 },
                            "end": { "line": line_count, "character": 0 }
                        },
                        "newText": formatted,
                    }])))
                }
                None => Some(make_response(id, json!([]))),
            }
        }

        _ => {
            eprintln!("[LSP] 未处理的方法: {}", method);
            if id.is_some() {
                Some(make_error_response(id, -32601, &format!("方法未实现: {}", method)))
            } else {
                None
            }
        }
    }
}

fn publish_diagnostics(state: &ServerState, uri: &str) -> Option<Value> {
    let doc = state.documents.get(uri)?;
    let diags: Vec<Value> = doc.diagnostics.iter().map(|d| {
        json!({
            "range": {
                "start": { "line": d.line, "character": d.col },
                "end": { "line": d.line, "character": d.end_col }
            },
            "severity": d.severity,
            "source": "longc",
            "message": d.message,
        })
    }).collect();

    Some(json!({
        "jsonrpc": "2.0",
        "method": "textDocument/publishDiagnostics",
        "params": {
            "uri": uri,
            "diagnostics": diags,
        }
    }))
}

fn get_uri(params: &Value) -> String {
    params.get("textDocument")
        .and_then(|td| td.get("uri"))
        .and_then(|u| u.as_str())
        .unwrap_or("")
        .to_string()
}

fn get_position(params: &Value) -> (usize, usize) {
    let empty = json!({});
    let pos = params.get("position").unwrap_or(&empty);
    let line = pos.get("line").and_then(|l| l.as_u64()).unwrap_or(0) as usize + 1;
    let col = pos.get("character").and_then(|c| c.as_u64()).unwrap_or(0) as usize + 1;
    (line, col)
}

fn make_response(id: Option<&Value>, result: Value) -> Value {
    json!({
        "jsonrpc": "2.0",
        "id": id.cloned().unwrap_or(json!(null)),
        "result": result,
    })
}

fn make_error_response(id: Option<&Value>, code: i32, message: &str) -> Value {
    json!({
        "jsonrpc": "2.0",
        "id": id.cloned().unwrap_or(json!(null)),
        "error": {
            "code": code,
            "message": message,
        }
    })
}
