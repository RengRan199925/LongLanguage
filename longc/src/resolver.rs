use std::collections::HashSet;
use std::path::{Path, PathBuf};
use crate::parser::ast::*;
use crate::parser::Parser;
use crate::lexer::Lexer;

pub struct ModuleResolver {
    resolved: HashSet<PathBuf>,
    search_paths: Vec<PathBuf>,
}

impl ModuleResolver {
    pub fn new(source_dir: &Path) -> Self {
        let mut search_paths = vec![source_dir.to_path_buf()];

        // Add stdlib paths relative to the compiler executable
        if let Ok(exe) = std::env::current_exe() {
            if let Some(exe_dir) = exe.parent() {
                search_paths.push(exe_dir.join("stdlib"));
                search_paths.push(exe_dir.join("..").join("stdlib"));
                search_paths.push(exe_dir.join("..").join("..").join("stdlib"));
            }
        }

        // Also search relative to CWD
        if let Ok(cwd) = std::env::current_dir() {
            search_paths.push(cwd.join("stdlib"));
        }

        ModuleResolver {
            resolved: HashSet::new(),
            search_paths,
        }
    }

    pub fn resolve_and_merge(&mut self, main_source: &str, main_path: &Path) -> Result<Program, String> {
        let mut all_statements = Vec::new();
        self.resolved.insert(main_path.canonicalize().unwrap_or_else(|_| main_path.to_path_buf()));

        let mut lexer = Lexer::new(main_source);
        let tokens = lexer.tokenize().map_err(|e| format!("[词法错误] {}", e))?;
        let mut parser = Parser::new(tokens);
        let program = parser.parse().map_err(|e| format!("[语法错误] {}", e))?;

        // First pass: collect and resolve imports
        for stmt in &program.statements {
            if let StmtKind::Import(imp) = &stmt.kind {
                self.resolve_import(&imp.path, &mut all_statements)?;
            }
        }

        // Mark where main file statements begin
        let main_start_index = all_statements.len();

        // Add main program statements, skipping Import statements (already resolved)
        for stmt in program.statements {
            if !matches!(&stmt.kind, StmtKind::Import(_)) {
                all_statements.push(stmt);
            }
        }

        Ok(Program { statements: all_statements, main_start_index })
    }

    fn resolve_import(&mut self, path_parts: &[String], out: &mut Vec<Statement>) -> Result<(), String> {
        // Convert import path to file path: 标准库.网络 -> 标准库/网络.long
        let rel_path = path_parts.join(std::path::MAIN_SEPARATOR_STR);
        let filename = format!("{}.long", rel_path);

        // Search in all search paths
        let mut found_path = None;
        for search_dir in &self.search_paths {
            let candidate = search_dir.join(&filename);
            if candidate.exists() {
                found_path = Some(candidate);
                break;
            }
        }

        let file_path = match found_path {
            Some(p) => p,
            None => return Ok(()), // Silently skip unresolvable imports for now
        };

        let canonical = file_path.canonicalize().unwrap_or_else(|_| file_path.clone());
        if self.resolved.contains(&canonical) {
            return Ok(());
        }
        self.resolved.insert(canonical);

        let source = std::fs::read_to_string(&file_path)
            .map_err(|e| format!("无法读取模块 '{}': {}", file_path.display(), e))?;

        let mut lexer = Lexer::new(&source);
        let tokens = lexer.tokenize()
            .map_err(|e| format!("[模块 {}] 词法错误: {}", file_path.display(), e))?;
        let mut parser = Parser::new(tokens);
        let program = parser.parse()
            .map_err(|e| format!("[模块 {}] 语法错误: {}", file_path.display(), e))?;

        // Recursively resolve imports from this module
        for stmt in &program.statements {
            if let StmtKind::Import(imp) = &stmt.kind {
                self.resolve_import(&imp.path, out)?;
            }
        }

        // Add non-import statements from module
        for stmt in program.statements {
            if !matches!(&stmt.kind, StmtKind::Import(_)) {
                out.push(stmt);
            }
        }
        Ok(())
    }
}
