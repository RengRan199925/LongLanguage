use std::fmt;

#[derive(Debug, Clone, PartialEq)]
pub struct Token {
    pub kind: TokenKind,
    pub span: Span,
    pub literal: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Span {
    pub start: usize,
    pub end: usize,
    pub line: usize,
    pub col: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum TokenKind {
    // Literals
    IntLiteral,
    FloatLiteral,
    StringLiteral,
    CharLiteral,

    // Identifier
    Ident,

    // Chinese keywords
    函数,    // function
    变量,    // let/var
    常量,    // const
    如果,    // if
    否则,    // else
    循环,    // for
    当,      // while
    返回,    // return
    跳出,    // break
    继续,    // continue
    结构,    // struct
    枚举,    // enum
    接口,    // interface
    实现,    // impl
    引入,    // import
    模块,    // module
    公开,    // pub
    外部,    // extern
    导出,    // export
    真,      // true
    假,      // false
    空,      // null
    且,      // && (word form)
    或,      // || (word form)
    非,      // ! (word form)
    自身,    // self
    在,      // in (for-in)
    调用约定, // calling convention

    // Coroutine keywords
    协程,    // coroutine function
    等待,    // await
    让出,    // yield
    异步,    // async
    发送,    // send to channel
    接收,    // receive from channel

    // Thread keywords
    线程,    // thread

    // Error handling keywords
    尝试,    // try
    捕获,    // catch
    抛出,    // throw

    // Pattern matching
    匹配,    // match
    默认,    // default

    // Type conversion
    作为,    // as (type cast)

    // Type keywords
    通道,    // channel type
    整数,
    整数8,
    整数16,
    整数32,
    整数64,
    无符号整数,
    无符号整数8,
    无符号整数16,
    无符号整数32,
    无符号整数64,
    小数,
    小数32,
    字符串Type,
    布尔,
    字符Type,
    指针,
    空类型,

    // Operators
    Plus,         // +
    Minus,        // -
    Star,         // *
    Slash,        // /
    Percent,      // %
    Assign,       // =
    PlusAssign,   // +=
    MinusAssign,  // -=
    StarAssign,   // *=
    SlashAssign,  // /=
    Eq,           // ==
    Ne,           // !=
    Lt,           // <
    Gt,           // >
    Le,           // <=
    Ge,           // >=
    And,          // &&
    Or,           // ||
    Not,          // !
    Ampersand,    // &
    Pipe,         // |
    Caret,        // ^
    Tilde,        // ~
    Shl,          // <<
    Shr,          // >>
    DotDot,       // ..
    Arrow,        // ->
    FatArrow,     // =>
    Dot,          // .

    // Delimiters
    LParen,       // (
    RParen,       // )
    LBrace,       // {
    RBrace,       // }
    LBracket,     // [
    RBracket,     // ]
    Comma,        // ,
    Colon,        // :
    Semicolon,    // ;

    // Special
    Newline,
    Eof,
}

impl TokenKind {
    pub fn lookup_keyword(word: &str) -> Option<TokenKind> {
        match word {
            "函数" => Some(TokenKind::函数),
            "变量" => Some(TokenKind::变量),
            "常量" => Some(TokenKind::常量),
            "如果" => Some(TokenKind::如果),
            "否则" => Some(TokenKind::否则),
            "循环" => Some(TokenKind::循环),
            "当" => Some(TokenKind::当),
            "返回" => Some(TokenKind::返回),
            "跳出" => Some(TokenKind::跳出),
            "继续" => Some(TokenKind::继续),
            "结构" => Some(TokenKind::结构),
            "枚举" => Some(TokenKind::枚举),
            "接口" => Some(TokenKind::接口),
            "实现" => Some(TokenKind::实现),
            "引入" => Some(TokenKind::引入),
            "模块" => Some(TokenKind::模块),
            "公开" => Some(TokenKind::公开),
            "外部" => Some(TokenKind::外部),
            "导出" => Some(TokenKind::导出),
            "真" => Some(TokenKind::真),
            "假" => Some(TokenKind::假),
            "空" => Some(TokenKind::空),
            "且" => Some(TokenKind::且),
            "或" => Some(TokenKind::或),
            "非" => Some(TokenKind::非),
            "自身" => Some(TokenKind::自身),
            "在" => Some(TokenKind::在),
            "调用约定" => Some(TokenKind::调用约定),
            "协程" => Some(TokenKind::协程),
            "等待" => Some(TokenKind::等待),
            "让出" => Some(TokenKind::让出),
            "异步" => Some(TokenKind::异步),
            "发送" => Some(TokenKind::发送),
            "接收" => Some(TokenKind::接收),
            "线程" => Some(TokenKind::线程),
            "尝试" => Some(TokenKind::尝试),
            "捕获" => Some(TokenKind::捕获),
            "抛出" => Some(TokenKind::抛出),
            "匹配" => Some(TokenKind::匹配),
            "默认" => Some(TokenKind::默认),
            "作为" => Some(TokenKind::作为),
            "通道" => Some(TokenKind::通道),
            "整数" => Some(TokenKind::整数),
            "整数8" => Some(TokenKind::整数8),
            "整数16" => Some(TokenKind::整数16),
            "整数32" => Some(TokenKind::整数32),
            "整数64" => Some(TokenKind::整数64),
            "无符号整数" => Some(TokenKind::无符号整数),
            "无符号整数8" => Some(TokenKind::无符号整数8),
            "无符号整数16" => Some(TokenKind::无符号整数16),
            "无符号整数32" => Some(TokenKind::无符号整数32),
            "无符号整数64" => Some(TokenKind::无符号整数64),
            "小数" => Some(TokenKind::小数),
            "小数32" => Some(TokenKind::小数32),
            "字符串" => Some(TokenKind::字符串Type),
            "布尔" => Some(TokenKind::布尔),
            "字符" => Some(TokenKind::字符Type),
            "指针" => Some(TokenKind::指针),
            "空类型" => Some(TokenKind::空类型),
            _ => None,
        }
    }
}

impl fmt::Display for TokenKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TokenKind::函数 => write!(f, "函数"),
            TokenKind::变量 => write!(f, "变量"),
            TokenKind::常量 => write!(f, "常量"),
            TokenKind::如果 => write!(f, "如果"),
            TokenKind::否则 => write!(f, "否则"),
            TokenKind::循环 => write!(f, "循环"),
            TokenKind::当 => write!(f, "当"),
            TokenKind::返回 => write!(f, "返回"),
            TokenKind::跳出 => write!(f, "跳出"),
            TokenKind::继续 => write!(f, "继续"),
            TokenKind::结构 => write!(f, "结构"),
            TokenKind::枚举 => write!(f, "枚举"),
            TokenKind::接口 => write!(f, "接口"),
            TokenKind::实现 => write!(f, "实现"),
            TokenKind::引入 => write!(f, "引入"),
            TokenKind::模块 => write!(f, "模块"),
            TokenKind::公开 => write!(f, "公开"),
            TokenKind::外部 => write!(f, "外部"),
            TokenKind::导出 => write!(f, "导出"),
            TokenKind::协程 => write!(f, "协程"),
            TokenKind::等待 => write!(f, "等待"),
            TokenKind::让出 => write!(f, "让出"),
            TokenKind::异步 => write!(f, "异步"),
            TokenKind::发送 => write!(f, "发送"),
            TokenKind::接收 => write!(f, "接收"),
            TokenKind::线程 => write!(f, "线程"),
            TokenKind::尝试 => write!(f, "尝试"),
            TokenKind::捕获 => write!(f, "捕获"),
            TokenKind::抛出 => write!(f, "抛出"),
            TokenKind::匹配 => write!(f, "匹配"),
            TokenKind::默认 => write!(f, "默认"),
            TokenKind::作为 => write!(f, "作为"),
            TokenKind::Ampersand => write!(f, "&"),
            TokenKind::Pipe => write!(f, "|"),
            TokenKind::Caret => write!(f, "^"),
            TokenKind::Tilde => write!(f, "~"),
            TokenKind::Shl => write!(f, "<<"),
            TokenKind::Shr => write!(f, ">>"),
            TokenKind::DotDot => write!(f, ".."),
            TokenKind::通道 => write!(f, "通道"),
            TokenKind::Plus => write!(f, "+"),
            TokenKind::Minus => write!(f, "-"),
            TokenKind::Star => write!(f, "*"),
            TokenKind::Slash => write!(f, "/"),
            TokenKind::Assign => write!(f, "="),
            TokenKind::Eq => write!(f, "=="),
            TokenKind::Arrow => write!(f, "->"),
            TokenKind::FatArrow => write!(f, "=>"),
            TokenKind::LParen => write!(f, "("),
            TokenKind::RParen => write!(f, ")"),
            TokenKind::LBrace => write!(f, "{{"),
            TokenKind::RBrace => write!(f, "}}"),
            TokenKind::Comma => write!(f, ","),
            TokenKind::Colon => write!(f, ":"),
            TokenKind::Eof => write!(f, "EOF"),
            other => write!(f, "{:?}", other),
        }
    }
}
