use std::collections::HashMap;
use longc::lexer::Lexer;
use longc::parser::Parser;
use longc::parser::ast::*;
use longc::lexer::token::{Token, TokenKind};

pub struct ServerState {
    pub initialized: bool,
    pub shutdown_requested: bool,
    pub documents: HashMap<String, DocumentState>,
}

pub struct DocumentState {
    pub uri: String,
    pub content: String,
    pub version: i64,
    pub tokens: Vec<Token>,
    pub ast: Option<Program>,
    pub diagnostics: Vec<Diagnostic>,
    pub symbols: Vec<SymbolInfo>,
}

#[derive(Clone, serde::Serialize)]
pub struct Diagnostic {
    pub line: usize,
    pub col: usize,
    pub end_col: usize,
    pub severity: u8,
    pub message: String,
}

#[derive(Clone)]
pub struct SymbolInfo {
    pub name: String,
    pub kind: SymbolKind,
    pub line: usize,
    pub col: usize,
    pub detail: String,
}

#[derive(Clone, Copy)]
pub enum SymbolKind {
    Function,
    Variable,
    Constant,
    Struct,
    Enum,
    Field,
    Method,
    Coroutine,
    Parameter,
}

impl ServerState {
    pub fn new() -> Self {
        ServerState {
            initialized: false,
            shutdown_requested: false,
            documents: HashMap::new(),
        }
    }

    pub fn open_document(&mut self, uri: String, content: String, version: i64) {
        let mut doc = DocumentState {
            uri: uri.clone(),
            content,
            version,
            tokens: Vec::new(),
            ast: None,
            diagnostics: Vec::new(),
            symbols: Vec::new(),
        };
        self.analyze_document(&mut doc);
        self.documents.insert(uri, doc);
    }

    pub fn update_document(&mut self, uri: &str, content: String, version: i64) {
        if let Some(doc) = self.documents.get_mut(uri) {
            doc.content = content;
            doc.version = version;
            doc.diagnostics.clear();
            doc.symbols.clear();
            let mut updated = DocumentState {
                uri: doc.uri.clone(),
                content: doc.content.clone(),
                version: doc.version,
                tokens: Vec::new(),
                ast: None,
                diagnostics: Vec::new(),
                symbols: Vec::new(),
            };
            self.analyze_document(&mut updated);
            if let Some(d) = self.documents.get_mut(uri) {
                d.tokens = updated.tokens;
                d.ast = updated.ast;
                d.diagnostics = updated.diagnostics;
                d.symbols = updated.symbols;
            }
        }
    }

    fn analyze_document(&self, doc: &mut DocumentState) {
        let mut lexer = Lexer::new(&doc.content);
        match lexer.tokenize() {
            Ok(tokens) => {
                doc.tokens = tokens.clone();
                let mut parser = Parser::new(tokens);
                match parser.parse() {
                    Ok(program) => {
                        self.extract_symbols(&program, &mut doc.symbols);
                        doc.ast = Some(program);
                    }
                    Err(e) => {
                        doc.diagnostics.push(Diagnostic {
                            line: 0,
                            col: 0,
                            end_col: 1,
                            severity: 1,
                            message: e,
                        });
                    }
                }
            }
            Err(e) => {
                doc.diagnostics.push(Diagnostic {
                    line: 0,
                    col: 0,
                    end_col: 1,
                    severity: 1,
                    message: e,
                });
            }
        }
    }

    fn extract_symbols(&self, program: &Program, symbols: &mut Vec<SymbolInfo>) {
        for stmt in &program.statements {
            match &stmt.kind {
                StmtKind::Function(f) => {
                    let kind = if f.is_coroutine { SymbolKind::Coroutine } else { SymbolKind::Function };
                    let params_str: Vec<String> = f.params.iter()
                        .map(|p| format!("{}: {:?}", p.name, p.type_expr.kind))
                        .collect();
                    let ret_str = f.return_type.as_ref()
                        .map(|t| format!(" -> {:?}", t.kind))
                        .unwrap_or_default();
                    symbols.push(SymbolInfo {
                        name: f.name.clone(),
                        kind,
                        line: stmt.span.line,
                        col: stmt.span.col,
                        detail: format!("({}){}", params_str.join(", "), ret_str),
                    });
                    for p in &f.params {
                        symbols.push(SymbolInfo {
                            name: p.name.clone(),
                            kind: SymbolKind::Parameter,
                            line: p.span.line,
                            col: p.span.col,
                            detail: format!("{:?}", p.type_expr.kind),
                        });
                    }
                }
                StmtKind::VarDecl(v) => {
                    symbols.push(SymbolInfo {
                        name: v.name.clone(),
                        kind: SymbolKind::Variable,
                        line: stmt.span.line,
                        col: stmt.span.col,
                        detail: v.type_expr.as_ref().map(|t| format!("{:?}", t.kind)).unwrap_or("推断".into()),
                    });
                }
                StmtKind::ConstDecl(c) => {
                    symbols.push(SymbolInfo {
                        name: c.name.clone(),
                        kind: SymbolKind::Constant,
                        line: stmt.span.line,
                        col: stmt.span.col,
                        detail: c.type_expr.as_ref().map(|t| format!("{:?}", t.kind)).unwrap_or("推断".into()),
                    });
                }
                StmtKind::StructDecl(s) => {
                    symbols.push(SymbolInfo {
                        name: s.name.clone(),
                        kind: SymbolKind::Struct,
                        line: stmt.span.line,
                        col: stmt.span.col,
                        detail: format!("{} 个字段", s.fields.len()),
                    });
                    for f in &s.fields {
                        symbols.push(SymbolInfo {
                            name: f.name.clone(),
                            kind: SymbolKind::Field,
                            line: f.span.line,
                            col: f.span.col,
                            detail: format!("{:?}", f.type_expr.kind),
                        });
                    }
                }
                StmtKind::EnumDecl(e) => {
                    symbols.push(SymbolInfo {
                        name: e.name.clone(),
                        kind: SymbolKind::Enum,
                        line: stmt.span.line,
                        col: stmt.span.col,
                        detail: format!("{} 个变体", e.variants.len()),
                    });
                }
                StmtKind::ImplBlock(ib) => {
                    for m in &ib.methods {
                        symbols.push(SymbolInfo {
                            name: format!("{}.{}", ib.target, m.name),
                            kind: SymbolKind::Method,
                            line: stmt.span.line,
                            col: stmt.span.col,
                            detail: format!("方法"),
                        });
                    }
                }
                _ => {}
            }
        }
    }

    pub fn get_completions_at(&self, uri: &str, line: usize, col: usize) -> Vec<CompletionItem> {
        let mut items = Vec::new();

        let keywords = [
            ("函数", "函数 ${1:名称}(${2:参数}) {\n\t${0}\n}", "定义函数"),
            ("协程", "协程 ${1:名称}(${2:参数}) {\n\t${0}\n}", "定义协程函数"),
            ("变量", "变量 ${1:名称} = ${0}", "声明变量"),
            ("常量", "常量 ${1:名称} = ${0}", "声明常量"),
            ("如果", "如果 ${1:条件} {\n\t${0}\n}", "条件判断"),
            ("否则", "否则 {\n\t${0}\n}", "否则分支"),
            ("循环", "循环 ${1:项} 在 ${2:集合} {\n\t${0}\n}", "for-in 循环"),
            ("当", "当 ${1:条件} {\n\t${0}\n}", "while 循环"),
            ("返回", "返回 ${0}", "返回值"),
            ("结构", "结构 ${1:名称} {\n\t${0}\n}", "定义结构体"),
            ("实现", "实现 ${1:类型} {\n\t${0}\n}", "实现方法"),
            ("引入", "引入 ${0}", "导入模块"),
            ("外部", "外部 \"${1:库名}\" {\n\t${0}\n}", "FFI 外部库声明"),
            ("让出", "让出", "协程让出执行权"),
            ("等待", "等待 ${0}", "等待协程完成"),
            ("异步", "异步 ${0}", "启动协程"),
            ("发送", "发送 ${1:值} -> ${2:通道}", "向通道发送数据"),
            ("接收", "接收 ${1:变量} -> ${2:通道}", "从通道接收数据"),
        ];
        for (label, snippet, doc) in &keywords {
            items.push(CompletionItem {
                label: label.to_string(),
                kind: 14, // Keyword
                detail: doc.to_string(),
                insert_text: snippet.to_string(),
                insert_text_format: 2, // Snippet
            });
        }

        let types = [
            "整数", "整数8", "整数16", "整数32", "整数64",
            "无符号整数", "无符号整数32", "无符号整数64",
            "小数", "小数32", "字符串", "布尔", "字符", "指针", "空类型",
            "通道",
        ];
        for ty in &types {
            items.push(CompletionItem {
                label: ty.to_string(),
                kind: 25, // TypeParameter
                detail: "内置类型".into(),
                insert_text: ty.to_string(),
                insert_text_format: 1,
            });
        }

        let builtins = [
            ("输出行", "输出行(${0})", "输出一行文本"),
            ("输出", "输出(${0})", "输出文本（不换行）"),
            ("转文字", "转文字(${0})", "将值转换为字符串"),
        ];
        for (name, snippet, doc) in &builtins {
            items.push(CompletionItem {
                label: name.to_string(),
                kind: 3, // Function
                detail: doc.to_string(),
                insert_text: snippet.to_string(),
                insert_text_format: 2,
            });
        }

        if let Some(doc) = self.documents.get(uri) {
            for sym in &doc.symbols {
                let kind = match sym.kind {
                    SymbolKind::Function | SymbolKind::Method => 3,
                    SymbolKind::Coroutine => 3,
                    SymbolKind::Variable => 6,
                    SymbolKind::Constant => 21,
                    SymbolKind::Struct => 22,
                    SymbolKind::Enum => 13,
                    SymbolKind::Field | SymbolKind::Parameter => 5,
                };
                items.push(CompletionItem {
                    label: sym.name.clone(),
                    kind,
                    detail: sym.detail.clone(),
                    insert_text: sym.name.clone(),
                    insert_text_format: 1,
                });
            }
        }

        items
    }

    pub fn get_hover(&self, uri: &str, line: usize, col: usize) -> Option<String> {
        let doc = self.documents.get(uri)?;

        for sym in &doc.symbols {
            if sym.line == line {
                let kind_str = match sym.kind {
                    SymbolKind::Function => "函数",
                    SymbolKind::Coroutine => "协程",
                    SymbolKind::Variable => "变量",
                    SymbolKind::Constant => "常量",
                    SymbolKind::Struct => "结构",
                    SymbolKind::Enum => "枚举",
                    SymbolKind::Field => "字段",
                    SymbolKind::Method => "方法",
                    SymbolKind::Parameter => "参数",
                };
                return Some(format!("**{}** `{}`\n\n{}", kind_str, sym.name, sym.detail));
            }
        }

        let word = self.get_word_at(doc, line, col)?;
        match word.as_str() {
            "函数" => Some("**关键字** `函数`\n\n定义一个函数。\n```\n函数 名称(参数: 类型) -> 返回类型 { }\n```".into()),
            "协程" => Some("**关键字** `协程`\n\n定义一个协程函数，支持 `让出` 和通道通信。\n```\n协程 名称(参数: 类型) { 让出 }\n```".into()),
            "变量" => Some("**关键字** `变量`\n\n声明一个可变变量。\n```\n变量 名称 = 值\n变量 名称: 类型 = 值\n```".into()),
            "常量" => Some("**关键字** `常量`\n\n声明一个不可变常量。\n```\n常量 名称 = 值\n```".into()),
            "如果" => Some("**关键字** `如果`\n\n条件判断。\n```\n如果 条件 { } 否则 { }\n```".into()),
            "让出" => Some("**关键字** `让出`\n\n在协程中主动让出执行权，允许其他协程运行。".into()),
            "等待" => Some("**关键字** `等待`\n\n等待一个协程完成并获取其结果。\n```\n变量 结果 = 等待 协程句柄\n```".into()),
            "异步" => Some("**关键字** `异步`\n\n启动一个协程，返回协程句柄。\n```\n变量 句柄 = 异步 函数名(参数)\n```".into()),
            "通道" => Some("**类型** `通道<T>`\n\n类型化的协程间通信通道。\n```\n变量 管道 = 通道(整数, 10)\n发送 值 -> 管道\n接收 数据 -> 管道\n```".into()),
            "结构" => Some("**关键字** `结构`\n\n定义结构体。\n```\n结构 名称 { 字段: 类型, }\n```".into()),
            "外部" => Some("**关键字** `外部`\n\nFFI 外部库声明。\n```\n外部 \"库名.dll\" { 函数 名称(参数: 类型) -> 返回类型 }\n```".into()),
            _ => None,
        }
    }

    fn get_word_at(&self, doc: &DocumentState, line: usize, col: usize) -> Option<String> {
        let text_line = doc.content.lines().nth(line.saturating_sub(1))?;
        let chars: Vec<char> = text_line.chars().collect();
        if col == 0 || col > chars.len() {
            return None;
        }
        let mut start = col.saturating_sub(1);
        while start > 0 && (chars[start - 1].is_alphanumeric() || chars[start - 1] == '_' || chars[start - 1] > '\x7F') {
            start -= 1;
        }
        let mut end = col.saturating_sub(1);
        while end < chars.len() && (chars[end].is_alphanumeric() || chars[end] == '_' || chars[end] > '\x7F') {
            end += 1;
        }
        if start == end { return None; }
        Some(chars[start..end].iter().collect())
    }

    pub fn get_definition(&self, uri: &str, line: usize, col: usize) -> Option<(String, usize, usize)> {
        let doc = self.documents.get(uri)?;
        let word = self.get_word_at(doc, line, col)?;

        for sym in &doc.symbols {
            if sym.name == word {
                return Some((uri.to_string(), sym.line, sym.col));
            }
        }
        None
    }

    pub fn get_document_symbols(&self, uri: &str) -> Vec<&SymbolInfo> {
        self.documents.get(uri).map(|d| d.symbols.iter().collect()).unwrap_or_default()
    }

    pub fn format_document(&self, uri: &str) -> Option<String> {
        let doc = self.documents.get(uri)?;
        let mut result = String::new();
        let mut indent: usize = 0;

        for line in doc.content.lines() {
            let trimmed = line.trim();
            if trimmed.is_empty() {
                result.push('\n');
                continue;
            }

            if trimmed.starts_with('}') || trimmed.starts_with(']') {
                indent = indent.saturating_sub(1);
            }

            for _ in 0..indent {
                result.push_str("    ");
            }
            result.push_str(trimmed);
            result.push('\n');

            if trimmed.ends_with('{') || trimmed.ends_with('[') {
                indent += 1;
            }
        }

        Some(result)
    }
}

pub struct CompletionItem {
    pub label: String,
    pub kind: u32,
    pub detail: String,
    pub insert_text: String,
    pub insert_text_format: u32,
}
