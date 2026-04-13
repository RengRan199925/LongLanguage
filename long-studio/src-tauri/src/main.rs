#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod compiler;
mod project;
mod ai;
mod debug;

use std::io::{BufRead, BufReader, Write, Read as IoRead};
use std::net::TcpListener;
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};

fn json_error(code: u16, msg: &str) -> String {
    let resp = serde_json::json!({ "error": msg });
    json_response(code, &resp.to_string())
}

fn json_ok(data: &serde_json::Value) -> String {
    json_response(200, &data.to_string())
}

fn handle_request(request: &str) -> String {
    let body = request.split("\r\n\r\n").nth(1).unwrap_or("");

    if request.contains("POST /api/compile") {
        let req: compiler::CompileRequest = match serde_json::from_str(body) {
            Ok(r) => r,
            Err(e) => return json_error(400, &e.to_string()),
        };
        let resp = compiler::compile(req);
        json_response(200, &serde_json::to_string(&resp).unwrap_or_else(|_| "{}".into()))
    } else if request.contains("GET /api/templates") {
        let templates = project::get_templates();
        json_response(200, &serde_json::to_string(&templates).unwrap_or_else(|_| "[]".into()))
    } else if request.contains("POST /api/project/create") {
        #[derive(serde::Deserialize)]
        struct CreateReq { name: String, template: String, path: String }
        let req: CreateReq = match serde_json::from_str(body) {
            Ok(r) => r,
            Err(e) => return json_error(400, &e.to_string()),
        };
        match project::create_project(&req.name, &req.template, &req.path) {
            Ok(path) => {
                let resp = serde_json::json!({ "success": true, "path": path });
                json_response(200, &resp.to_string())
            }
            Err(e) => json_error(500, &e.to_string()),
        }
    } else if request.contains("POST /api/run") {
        #[derive(serde::Deserialize)]
        struct RunReq { path: String }
        let req: RunReq = match serde_json::from_str(body) {
            Ok(r) => r,
            Err(e) => return json_error(400, &e.to_string()),
        };
        match Command::new(&req.path).output() {
            Ok(output) => {
                let stdout = String::from_utf8_lossy(&output.stdout).to_string();
                let stderr = String::from_utf8_lossy(&output.stderr).to_string();
                let code = output.status.code().unwrap_or(-1);
                let resp = serde_json::json!({ "stdout": stdout, "stderr": stderr, "code": code });
                json_response(200, &resp.to_string())
            }
            Err(e) => {
                let resp = serde_json::json!({ "error": e.to_string() });
                json_response(500, &resp.to_string())
            }
        }
    } else if request.contains("POST /api/file/read") {
        #[derive(serde::Deserialize)]
        struct ReadReq { path: String }
        let req: ReadReq = match serde_json::from_str(body) {
            Ok(r) => r,
            Err(e) => return json_error(400, &e.to_string()),
        };
        match std::fs::read_to_string(&req.path) {
            Ok(content) => {
                let resp = serde_json::json!({ "content": content });
                json_response(200, &resp.to_string())
            }
            Err(e) => {
                let resp = serde_json::json!({ "error": e.to_string() });
                json_response(500, &resp.to_string())
            }
        }
    } else if request.contains("POST /api/file/write") {
        #[derive(serde::Deserialize)]
        struct WriteReq { path: String, content: String }
        let req: WriteReq = match serde_json::from_str(body) {
            Ok(r) => r,
            Err(e) => return json_error(400, &e.to_string()),
        };
        match std::fs::write(&req.path, &req.content) {
            Ok(_) => json_response(200, "{\"success\":true}"),
            Err(e) => json_error(500, &e.to_string()),
        }
    } else if request.contains("POST /api/file/listdir") {
        // Single-level directory listing (for folder browser — fast, no recursion)
        #[derive(serde::Deserialize)]
        struct ListReq { path: String }
        let req: ListReq = match serde_json::from_str(body) {
            Ok(r) => r,
            Err(e) => return json_error(400, &e.to_string()),
        };
        match list_dir_flat(&req.path) {
            Ok(json) => json_response(200, &json),
            Err(e) => json_error(500, &e.to_string()),
        }
    } else if request.contains("POST /api/file/list") {
        // Recursive listing (for project file tree)
        #[derive(serde::Deserialize)]
        struct ListReq { path: String }
        let req: ListReq = match serde_json::from_str(body) {
            Ok(r) => r,
            Err(e) => return json_error(400, &e.to_string()),
        };
        match list_dir_recursive(&req.path) {
            Ok(json) => json_response(200, &json),
            Err(e) => json_error(500, &e.to_string()),
        }
    } else if request.contains("POST /api/file/mkdir") {
        #[derive(serde::Deserialize)]
        struct MkdirReq { path: String }
        let req: MkdirReq = match serde_json::from_str(body) {
            Ok(r) => r,
            Err(e) => return json_error(400, &e.to_string()),
        };
        match std::fs::create_dir_all(&req.path) {
            Ok(_) => json_response(200, "{\"success\":true}"),
            Err(e) => json_error(500, &e.to_string()),
        }
    } else if request.contains("POST /api/file/delete") {
        #[derive(serde::Deserialize)]
        struct DeleteReq { path: String }
        let req: DeleteReq = match serde_json::from_str(body) {
            Ok(r) => r,
            Err(e) => return json_error(400, &e.to_string()),
        };
        let p = std::path::Path::new(&req.path);
        let result = if p.is_dir() { std::fs::remove_dir_all(p) } else { std::fs::remove_file(p) };
        match result {
            Ok(_) => json_response(200, "{\"success\":true}"),
            Err(e) => json_error(500, &e.to_string()),
        }
    } else if request.contains("POST /api/file/rename") {
        #[derive(serde::Deserialize)]
        struct RenameReq { from: String, to: String }
        let req: RenameReq = match serde_json::from_str(body) {
            Ok(r) => r,
            Err(e) => return json_error(400, &e.to_string()),
        };
        match std::fs::rename(&req.from, &req.to) {
            Ok(_) => json_response(200, "{\"success\":true}"),
            Err(e) => json_error(500, &e.to_string()),
        }
    } else if request.contains("POST /api/exec") {
        #[derive(serde::Deserialize)]
        struct ExecReq {
            #[serde(alias = "cmd")]
            command: String,
        }
        let req: ExecReq = match serde_json::from_str(body) {
            Ok(r) => r,
            Err(e) => {
                let resp = serde_json::json!({ "error": e.to_string() });
                return json_response(400, &resp.to_string());
            }
        };
        #[cfg(windows)]
        let cmd_result = Command::new("cmd").args(&["/c", &req.command]).output();
        #[cfg(not(windows))]
        let cmd_result = Command::new("sh").args(&["-c", &req.command]).output();
        match cmd_result {
            Ok(output) => {
                let stdout = String::from_utf8_lossy(&output.stdout).to_string();
                let stderr = String::from_utf8_lossy(&output.stderr).to_string();
                let code = output.status.code().unwrap_or(-1);
                let resp = serde_json::json!({ "stdout": stdout, "stderr": stderr, "code": code });
                json_response(200, &resp.to_string())
            }
            Err(e) => {
                let resp = serde_json::json!({ "error": e.to_string() });
                json_response(500, &resp.to_string())
            }
        }
    } else if request.contains("/api/debug/") {
        debug::handle_debug_request(request, body)
    } else if request.contains("POST /api/lsp") {
        handle_lsp_request(body)
    } else if request.contains("GET /api/drives") {
        let mut drives = Vec::new();
        #[cfg(windows)]
        for letter in b'A'..=b'Z' {
            let path = format!("{}:\\", letter as char);
            if std::path::Path::new(&path).exists() {
                drives.push(format!("\"{}\"", path));
            }
        }
        #[cfg(not(windows))]
        drives.push("\"/\"".to_string());
        json_response(200, &format!("[{}]", drives.join(",")))
    } else if request.contains("GET /api/recent") {
        get_recent_projects()
    } else if request.contains("POST /api/recent/add") {
        #[derive(serde::Deserialize)]
        struct AddRecentReq { path: String, name: String }
        let req: AddRecentReq = match serde_json::from_str(body) {
            Ok(r) => r,
            Err(e) => return json_error(400, &e.to_string()),
        };
        add_recent_project(&req.path, &req.name)
    } else if request.contains("GET /api/health") {
        json_response(200, "{\"status\":\"ok\",\"version\":\"0.1.0\"}")
    } else {
        json_response(404, "{\"error\":\"not found\"}")
    }
}

fn list_dir_flat(path: &str) -> Result<String, String> {
    let mut entries: Vec<String> = std::fs::read_dir(path)
        .map_err(|e| e.to_string())?
        .filter_map(|e| e.ok())
        .filter(|e| {
            let name = e.file_name().to_string_lossy().to_string();
            !name.starts_with('.') && !name.starts_with('$')
        })
        .map(|e| {
            let name = e.file_name().to_string_lossy().to_string();
            let is_dir = e.file_type().map(|t| t.is_dir()).unwrap_or(false);
            format!("{{\"name\":\"{}\",\"is_dir\":{}}}", name.replace('"', "\\\""), is_dir)
        })
        .collect();
    entries.sort();
    Ok(format!("[{}]", entries.join(",")))
}

fn list_dir_recursive(path: &str) -> Result<String, String> {
    let mut entries: Vec<String> = std::fs::read_dir(path)
        .map_err(|e| e.to_string())?
        .filter_map(|e| e.ok())
        .filter(|e| {
            let name = e.file_name().to_string_lossy().to_string();
            !name.starts_with('.') && name != "node_modules" && name != "target" && !name.ends_with(".exe")
        })
        .map(|e| {
            let name = e.file_name().to_string_lossy().to_string();
            let is_dir = e.file_type().map(|t| t.is_dir()).unwrap_or(false);
            let full = format!("{}/{}", path, name).replace('\\', "/");
            if is_dir {
                let children = list_dir_recursive(&full.replace('/', "\\")).unwrap_or_else(|_| "[]".to_string());
                format!("{{\"name\":\"{}\",\"is_dir\":true,\"path\":\"{}\",\"children\":{}}}",
                    name.replace('"', "\\\""), full.replace('"', "\\\""), children)
            } else {
                format!("{{\"name\":\"{}\",\"is_dir\":false,\"path\":\"{}\"}}",
                    name.replace('"', "\\\""), full.replace('"', "\\\""))
            }
        })
        .collect();
    entries.sort();
    Ok(format!("[{}]", entries.join(",")))
}

fn json_response(status: u16, body: &str) -> String {
    let status_text = match status {
        200 => "OK",
        400 => "Bad Request",
        404 => "Not Found",
        500 => "Internal Server Error",
        _ => "Unknown",
    };
    format!(
        "HTTP/1.1 {} {}\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nAccess-Control-Allow-Methods: GET, POST, OPTIONS\r\nAccess-Control-Allow-Headers: Content-Type\r\nContent-Length: {}\r\n\r\n{}",
        status, status_text, body.len(), body
    )
}

fn handle_lsp_request(body: &str) -> String {
    static LSP_PROCESS: std::sync::LazyLock<Arc<Mutex<Option<std::process::Child>>>> =
        std::sync::LazyLock::new(|| Arc::new(Mutex::new(None)));

    let mut proc_guard = match LSP_PROCESS.lock() {
        Ok(g) => g,
        Err(_) => return json_error(500, "LSP mutex poisoned"),
    };
    if proc_guard.is_none() {
        let lsp_name = if cfg!(windows) { "long-lsp.exe" } else { "long-lsp" };
        let lsp_path = std::env::current_exe().ok()
            .and_then(|p| p.parent().map(|d| d.join(lsp_name)))
            .unwrap_or_else(|| std::path::PathBuf::from(lsp_name));

        if lsp_path.exists() {
            match Command::new(&lsp_path)
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .spawn()
            {
                Ok(child) => { *proc_guard = Some(child); }
                Err(e) => return json_response(500, &format!("{{\"error\":\"LSP启动失败: {}\"}}", e)),
            }
        } else {
            return json_response(200, "{\"result\":null,\"info\":\"LSP未找到\"}");
        }
    }

    if let Some(ref mut child) = *proc_guard {
        if let Some(ref mut stdin) = child.stdin {
            let msg = format!("Content-Length: {}\r\n\r\n{}", body.len(), body);
            if stdin.write_all(msg.as_bytes()).is_err() {
                return json_response(500, "{\"error\":\"LSP写入失败\"}");
            }
            let _ = stdin.flush();
        }

        if let Some(ref mut stdout) = child.stdout {
            let mut reader = BufReader::new(stdout);
            let mut header = String::new();
            let mut content_len = 0usize;
            loop {
                header.clear();
                if reader.read_line(&mut header).unwrap_or(0) == 0 { break; }
                if header.trim().is_empty() { break; }
                if header.to_lowercase().starts_with("content-length:") {
                    content_len = header.split(':').nth(1)
                        .and_then(|s| s.trim().parse().ok())
                        .unwrap_or(0);
                }
            }
            if content_len > 0 {
                let mut body_buf = vec![0u8; content_len];
                if IoRead::read_exact(&mut reader, &mut body_buf).is_ok() {
                    let resp_body = String::from_utf8_lossy(&body_buf);
                    return json_response(200, &resp_body);
                }
            }
        }
    }

    json_response(200, "{\"result\":null}")
}

fn recent_projects_path() -> std::path::PathBuf {
    let mut p = std::env::temp_dir();
    p.push("longc_recent.json");
    p
}

fn get_recent_projects() -> String {
    let path = recent_projects_path();
    match std::fs::read_to_string(&path) {
        Ok(content) => json_response(200, &content),
        Err(_) => json_response(200, "[]"),
    }
}

fn add_recent_project(path: &str, name: &str) -> String {
    let file = recent_projects_path();
    let mut projects: Vec<serde_json::Value> = std::fs::read_to_string(&file)
        .ok()
        .and_then(|c| serde_json::from_str(&c).ok())
        .unwrap_or_default();

    // Remove duplicate
    projects.retain(|p| p["path"].as_str() != Some(path));

    // Add to front
    let now = chrono_simple_now();
    projects.insert(0, serde_json::json!({
        "path": path,
        "name": name,
        "time": now,
    }));

    // Keep max 20
    projects.truncate(20);

    let _ = std::fs::write(&file, serde_json::to_string_pretty(&projects).unwrap_or_default());
    json_response(200, "{\"success\":true}")
}

fn chrono_simple_now() -> String {
    let d = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default();
    let secs = d.as_secs();
    let days = secs / 86400;
    let h = (secs % 86400) / 3600;
    let m = (secs % 3600) / 60;
    format!("{}-{:02}:{:02}", days, h, m)
}

fn start_backend_server() {
    let port = std::env::var("LONG_STUDIO_PORT").unwrap_or_else(|_| "9527".to_string());
    let addr = format!("127.0.0.1:{}", port);

    println!("龙工坊 IDE 后端 v0.1.0");
    println!("启动服务: http://{}", addr);
    println!("支持平台: x86_64-windows, x86-windows, x86_64-linux, x86-linux, arm64-android");

    let listener = match TcpListener::bind(&addr) {
        Ok(listener) => listener,
        Err(e) => {
            eprintln!("后端端口绑定失败 ({}): {}", addr, e);
            return;
        }
    };
    println!("服务已启动，等待连接...");

    for stream in listener.incoming() {
        match stream {
            Ok(mut stream) => {
                let cloned = match stream.try_clone() {
                    Ok(c) => c,
                    Err(_) => continue,
                };
                let mut reader = BufReader::new(cloned);
                let mut request = String::new();
                let mut content_length = 0usize;

                loop {
                    let mut line = String::new();
                    if reader.read_line(&mut line).unwrap_or(0) == 0 { break; }
                    if line.to_lowercase().starts_with("content-length:") {
                        content_length = line.split(':').nth(1)
                            .and_then(|s| s.trim().parse().ok())
                            .unwrap_or(0);
                    }
                    request.push_str(&line);
                    if line == "\r\n" { break; }
                }

                if content_length > 0 {
                    let mut body = vec![0u8; content_length];
                    std::io::Read::read_exact(&mut reader, &mut body).ok();
                    request.push_str(&String::from_utf8_lossy(&body));
                }

                if request.contains("OPTIONS") {
                    let resp = "HTTP/1.1 200 OK\r\nAccess-Control-Allow-Origin: *\r\nAccess-Control-Allow-Methods: GET, POST, OPTIONS\r\nAccess-Control-Allow-Headers: Content-Type\r\nContent-Length: 0\r\n\r\n";
                    stream.write_all(resp.as_bytes()).ok();
                } else {
                    let response = handle_request(&request);
                    stream.write_all(response.as_bytes()).ok();
                }
            }
            Err(e) => eprintln!("连接错误: {}", e),
        }
    }
}

fn main() {
    std::thread::spawn(start_backend_server);

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .run(tauri::generate_context!())
        .expect("启动龙工坊窗口失败");
}
