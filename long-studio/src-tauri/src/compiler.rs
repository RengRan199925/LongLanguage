use longc::Compiler;
use longc::codegen::Target;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::path::Path;

#[derive(Deserialize)]
pub struct CompileRequest {
    pub source: String,
    pub filename: String,
    pub target: String,
    pub output_type: String,
}

#[derive(Serialize)]
pub struct CompileResponse {
    pub success: bool,
    pub message: String,
    pub output_path: Option<String>,
    pub binary_size: Option<usize>,
    pub errors: Vec<String>,
    pub error_lines: Vec<ErrorLine>,
}

fn parse_project_config(config_path: &Path) -> (Option<String>, Vec<String>) {
    let content = match std::fs::read_to_string(config_path) {
        Ok(c) => c,
        Err(_) => return (None, vec![]),
    };

    let mut output_dir: Option<String> = None;
    let mut dlls: Vec<String> = vec![];
    let mut in_refs = false;

    for raw in content.lines() {
        let line = raw.trim();
        if line.starts_with('[') {
            in_refs = line == "[引用]";
        }
        if let Some(v) = line.strip_prefix("输出目录 = ") {
            output_dir = Some(v.trim_matches('"').to_string());
        }
        if in_refs {
            if let Some(v) = line.strip_prefix("动态库 = ") {
                let inner = v.trim();
                if inner.starts_with('[') && inner.ends_with(']') {
                    let body = &inner[1..inner.len()-1];
                    for item in body.split(',') {
                        let item = item.trim().trim_matches('"');
                        if !item.is_empty() {
                            dlls.push(item.to_string());
                        }
                    }
                }
            }
        }
    }

    (output_dir, dlls)
}

#[derive(Serialize, Clone)]
pub struct ErrorLine {
    pub line: usize,
    pub col: usize,
    pub message: String,
}

fn parse_error_lines(error: &str) -> Vec<ErrorLine> {
    let mut result = Vec::new();
    for part in error.split('\n') {
        if let Some(rest) = part.strip_prefix("第") {
            if let Some(line_end) = rest.find("行") {
                if let Ok(line) = rest[..line_end].parse::<usize>() {
                    let after_line = &rest[line_end + "行".len()..];
                    let col = if let Some(col_rest) = after_line.strip_prefix("第") {
                        if let Some(col_end) = col_rest.find("列") {
                            col_rest[..col_end].parse::<usize>().unwrap_or(1)
                        } else { 1 }
                    } else { 1 };
                    let msg = if let Some(idx) = part.find("：") {
                        part[idx + "：".len()..].to_string()
                    } else {
                        part.to_string()
                    };
                    result.push(ErrorLine { line, col, message: msg });
                }
            }
        }
    }
    result
}

pub fn compile(req: CompileRequest) -> CompileResponse {
    let target = match Target::parse(&req.target) {
        Some(t) => t,
        None => return CompileResponse {
            success: false,
            message: format!("不支持的目标平台: {}", req.target),
            output_path: None,
            binary_size: None,
            errors: vec![format!("不支持的目标平台: {}", req.target)],
            error_lines: vec![],
        },
    };

    let compiler = Compiler::new(target);

    // Determine output path: prefer project-configured output dir if compiling inside a project
    let mut output_dir = std::env::temp_dir().join("longc_output");
    let source_path = PathBuf::from(&req.filename);
    let source_dir = source_path.parent().unwrap_or_else(|| Path::new("."));
    let candidate_project_files = [
        source_dir.join("龙项目.toml"),
        source_dir.parent().unwrap_or(source_dir).join("龙项目.toml"),
    ];

    let mut referenced_dlls: Vec<String> = vec![];
    for candidate in &candidate_project_files {
        if candidate.exists() {
            let (cfg_output_dir, dlls) = parse_project_config(&candidate);
            referenced_dlls = dlls;
            if let Some(dir) = cfg_output_dir {
                let project_root = candidate.parent().unwrap_or_else(|| Path::new("."));
                output_dir = project_root.join(dir);
            }
            break;
        }
    }

    std::fs::create_dir_all(&output_dir).ok();
    let base_name = PathBuf::from(&req.filename)
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| "output".to_string());
    let ext = if req.target.contains("windows") { "exe" } else { "out" };
    let output_path = output_dir.join(format!("{}.{}", base_name, ext));
    let output_path_str = output_path.to_string_lossy().to_string();

    match compiler.compile_source_debug(&req.source, &req.filename) {
        Ok((binary, source_map, var_locs)) => {
            // Save source map alongside the binary (filter out line=0 from global init code)
            let map_path = output_path.with_extension("map");
            let map_json: Vec<String> = source_map.iter()
                .filter(|(_, line)| *line > 0)
                .map(|(off, line)| format!("{{\"offset\":{},\"line\":{}}}", off, line))
                .collect();
            let _ = std::fs::write(&map_path, format!("[{}]", map_json.join(",")));

            // Save variable locations for debugger
            let vars_path = output_path.with_extension("vars");
            let vars_json: Vec<String> = var_locs.iter()
                .map(|(name, func, offset, struct_name, fields)| {
                    let struct_part = match struct_name {
                        Some(s) => format!(",\"struct_name\":\"{}\"", s),
                        None => String::new(),
                    };
                    let fields_json = if fields.is_empty() {
                        "[]".to_string()
                    } else {
                        let inner: Vec<String> = fields
                            .iter()
                            .map(|(fname, index, ty_name)| {
                                format!(
                                    "{{\"name\":\"{}\",\"index\":{},\"ty\":\"{}\"}}",
                                    fname, index, ty_name
                                )
                            })
                            .collect();
                        format!("[{}]", inner.join(","))
                    };
                    format!(
                        "{{\"name\":\"{}\",\"func\":\"{}\",\"offset\":{}{},\"fields\":{}}}",
                        name, func, offset, struct_part, fields_json
                    )
                })
                .collect();
            let _ = std::fs::write(&vars_path, format!("[{}]", vars_json.join(",")));

            if let Err(e) = std::fs::write(&output_path, &binary) {
                return CompileResponse {
                    success: false,
                    message: format!("写入文件失败: {}", e),
                    output_path: None,
                    binary_size: None,
                    errors: vec![e.to_string()],
                    error_lines: vec![],
                };
            }

            // Copy referenced DLLs next to the output binary
            let project_root = candidate_project_files.iter()
                .find(|p| p.exists())
                .and_then(|p| p.parent().map(|d| d.to_path_buf()));

            for dll in &referenced_dlls {
                let dll_filename = PathBuf::from(dll);
                let fname = match dll_filename.file_name() {
                    Some(n) => n.to_owned(),
                    None => continue,
                };
                let target_path = output_dir.join(&fname);
                if target_path.exists() { continue; }

                let mut search_dirs: Vec<PathBuf> = Vec::new();

                if let Some(ref root) = project_root {
                    search_dirs.push(root.clone());
                    search_dirs.push(root.join("build"));
                }
                search_dirs.push(source_dir.to_path_buf());
                if let Some(parent) = source_dir.parent() {
                    search_dirs.push(parent.to_path_buf());
                    search_dirs.push(parent.join("build"));
                }

                if let Ok(exe) = std::env::current_exe() {
                    if let Some(exe_dir) = exe.parent() {
                        search_dirs.push(exe_dir.to_path_buf());
                        for ancestor in [exe_dir.to_path_buf(),
                                         exe_dir.parent().map(|p| p.to_path_buf()).unwrap_or_default(),
                                         exe_dir.parent().and_then(|p| p.parent()).map(|p| p.to_path_buf()).unwrap_or_default(),
                                         exe_dir.parent().and_then(|p| p.parent()).and_then(|p| p.parent()).map(|p| p.to_path_buf()).unwrap_or_default()] {
                            if ancestor.as_os_str().is_empty() { continue; }
                            search_dirs.push(ancestor.join("runtime_c").join("longui"));
                            search_dirs.push(ancestor.join("examples").join("完整项目"));
                            search_dirs.push(ancestor.clone());
                        }
                    }
                }

                let found = search_dirs.iter()
                    .map(|d| d.join(&fname))
                    .find(|p| p.exists());

                if let Some(src_path) = found {
                    let _ = std::fs::copy(&src_path, &target_path);
                } else if dll_filename.exists() {
                    let _ = std::fs::copy(&dll_filename, &target_path);
                }
            }

            CompileResponse {
                success: true,
                message: format!("编译成功！({} 字节)", binary.len()),
                output_path: Some(output_path_str),
                binary_size: Some(binary.len()),
                errors: vec![],
                error_lines: vec![],
            }
        }
        Err(e) => {
            let error_lines = parse_error_lines(&e);
            CompileResponse {
                success: false,
                message: format!("编译失败: {}", e),
                output_path: None,
                binary_size: None,
                errors: vec![e.clone()],
                error_lines,
            }
        },
    }
}
