use std::fmt;

#[derive(Debug)]
pub struct CompileError {
    pub kind: ErrorKind,
    pub message: String,
    pub line: usize,
    pub col: usize,
    pub file: Option<String>,
}

#[derive(Debug)]
pub enum ErrorKind {
    LexerError,
    ParseError,
    TypeError,
    NameError,
    CodegenError,
    LinkerError,
    IoError,
}

impl fmt::Display for CompileError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let kind_str = match self.kind {
            ErrorKind::LexerError => "词法错误",
            ErrorKind::ParseError => "语法错误",
            ErrorKind::TypeError => "类型错误",
            ErrorKind::NameError => "名称错误",
            ErrorKind::CodegenError => "代码生成错误",
            ErrorKind::LinkerError => "链接错误",
            ErrorKind::IoError => "文件错误",
        };
        if let Some(file) = &self.file {
            write!(f, "[{}] {}:{}:{}: {}", kind_str, file, self.line, self.col, self.message)
        } else {
            write!(f, "[{}] 第{}行第{}列: {}", kind_str, self.line, self.col, self.message)
        }
    }
}

impl std::error::Error for CompileError {}
