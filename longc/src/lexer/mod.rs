pub mod token;

use token::{Token, TokenKind, Span};

pub struct Lexer {
    source: Vec<char>,
    pos: usize,
    line: usize,
    col: usize,
    pending: Vec<Token>,
}

impl Lexer {
    pub fn new(source: &str) -> Self {
        Lexer {
            source: source.chars().collect(),
            pos: 0,
            line: 1,
            col: 1,
            pending: Vec::new(),
        }
    }

    pub fn tokenize(&mut self) -> Result<Vec<Token>, String> {
        let mut tokens = Vec::new();
        loop {
            let tok = self.next_token()?;
            let is_eof = tok.kind == TokenKind::Eof;
            tokens.push(tok);
            if is_eof {
                break;
            }
        }
        Ok(tokens)
    }

    fn peek(&self) -> Option<char> {
        self.source.get(self.pos).copied()
    }

    fn peek_next(&self) -> Option<char> {
        self.source.get(self.pos + 1).copied()
    }

    fn advance(&mut self) -> Option<char> {
        let ch = self.source.get(self.pos).copied()?;
        self.pos += 1;
        if ch == '\n' {
            self.line += 1;
            self.col = 1;
        } else {
            self.col += 1;
        }
        Some(ch)
    }

    fn skip_whitespace(&mut self) {
        while let Some(ch) = self.peek() {
            if ch == ' ' || ch == '\t' || ch == '\r' || ch == '\n' {
                self.advance();
            } else {
                break;
            }
        }
    }

    fn skip_comment(&mut self) -> bool {
        if self.peek() == Some('/') {
            if self.peek_next() == Some('/') {
                while let Some(ch) = self.peek() {
                    if ch == '\n' {
                        break;
                    }
                    self.advance();
                }
                return true;
            }
            if self.peek_next() == Some('*') {
                self.advance();
                self.advance();
                let mut depth = 1;
                while depth > 0 {
                    match self.advance() {
                        Some('*') if self.peek() == Some('/') => {
                            self.advance();
                            depth -= 1;
                        }
                        Some('/') if self.peek() == Some('*') => {
                            self.advance();
                            depth += 1;
                        }
                        None => return true,
                        _ => {}
                    }
                }
                return true;
            }
        }
        false
    }

    fn make_token(&self, kind: TokenKind, literal: &str, start: usize, start_line: usize, start_col: usize) -> Token {
        Token {
            kind,
            span: Span {
                start,
                end: self.pos,
                line: start_line,
                col: start_col,
            },
            literal: literal.to_string(),
        }
    }

    fn next_token(&mut self) -> Result<Token, String> {
        if !self.pending.is_empty() {
            return Ok(self.pending.remove(0));
        }

        loop {
            self.skip_whitespace();
            if !self.skip_comment() {
                break;
            }
        }

        let start = self.pos;
        let start_line = self.line;
        let start_col = self.col;

        let ch = match self.advance() {
            Some(ch) => ch,
            None => return Ok(self.make_token(TokenKind::Eof, "", start, start_line, start_col)),
        };

        match ch {
            '+' => {
                if self.peek() == Some('=') {
                    self.advance();
                    Ok(self.make_token(TokenKind::PlusAssign, "+=", start, start_line, start_col))
                } else {
                    Ok(self.make_token(TokenKind::Plus, "+", start, start_line, start_col))
                }
            }
            '-' => {
                if self.peek() == Some('>') {
                    self.advance();
                    Ok(self.make_token(TokenKind::Arrow, "->", start, start_line, start_col))
                } else if self.peek() == Some('=') {
                    self.advance();
                    Ok(self.make_token(TokenKind::MinusAssign, "-=", start, start_line, start_col))
                } else {
                    Ok(self.make_token(TokenKind::Minus, "-", start, start_line, start_col))
                }
            }
            '*' => {
                if self.peek() == Some('=') {
                    self.advance();
                    Ok(self.make_token(TokenKind::StarAssign, "*=", start, start_line, start_col))
                } else {
                    Ok(self.make_token(TokenKind::Star, "*", start, start_line, start_col))
                }
            }
            '/' => {
                if self.peek() == Some('=') {
                    self.advance();
                    Ok(self.make_token(TokenKind::SlashAssign, "/=", start, start_line, start_col))
                } else {
                    Ok(self.make_token(TokenKind::Slash, "/", start, start_line, start_col))
                }
            }
            '%' => Ok(self.make_token(TokenKind::Percent, "%", start, start_line, start_col)),
            '=' => {
                if self.peek() == Some('=') {
                    self.advance();
                    Ok(self.make_token(TokenKind::Eq, "==", start, start_line, start_col))
                } else if self.peek() == Some('>') {
                    self.advance();
                    Ok(self.make_token(TokenKind::FatArrow, "=>", start, start_line, start_col))
                } else {
                    Ok(self.make_token(TokenKind::Assign, "=", start, start_line, start_col))
                }
            }
            '!' => {
                if self.peek() == Some('=') {
                    self.advance();
                    Ok(self.make_token(TokenKind::Ne, "!=", start, start_line, start_col))
                } else {
                    Ok(self.make_token(TokenKind::Not, "!", start, start_line, start_col))
                }
            }
            '<' => {
                if self.peek() == Some('=') {
                    self.advance();
                    Ok(self.make_token(TokenKind::Le, "<=", start, start_line, start_col))
                } else if self.peek() == Some('<') {
                    self.advance();
                    Ok(self.make_token(TokenKind::Shl, "<<", start, start_line, start_col))
                } else {
                    Ok(self.make_token(TokenKind::Lt, "<", start, start_line, start_col))
                }
            }
            '>' => {
                if self.peek() == Some('=') {
                    self.advance();
                    Ok(self.make_token(TokenKind::Ge, ">=", start, start_line, start_col))
                } else if self.peek() == Some('>') {
                    self.advance();
                    Ok(self.make_token(TokenKind::Shr, ">>", start, start_line, start_col))
                } else {
                    Ok(self.make_token(TokenKind::Gt, ">", start, start_line, start_col))
                }
            }
            '&' => {
                if self.peek() == Some('&') {
                    self.advance();
                    Ok(self.make_token(TokenKind::And, "&&", start, start_line, start_col))
                } else {
                    Ok(self.make_token(TokenKind::Ampersand, "&", start, start_line, start_col))
                }
            }
            '|' => {
                if self.peek() == Some('|') {
                    self.advance();
                    Ok(self.make_token(TokenKind::Or, "||", start, start_line, start_col))
                } else {
                    Ok(self.make_token(TokenKind::Pipe, "|", start, start_line, start_col))
                }
            }
            '^' => Ok(self.make_token(TokenKind::Caret, "^", start, start_line, start_col)),
            '~' => Ok(self.make_token(TokenKind::Tilde, "~", start, start_line, start_col)),
            '(' => Ok(self.make_token(TokenKind::LParen, "(", start, start_line, start_col)),
            ')' => Ok(self.make_token(TokenKind::RParen, ")", start, start_line, start_col)),
            '{' => Ok(self.make_token(TokenKind::LBrace, "{", start, start_line, start_col)),
            '}' => Ok(self.make_token(TokenKind::RBrace, "}", start, start_line, start_col)),
            '[' => Ok(self.make_token(TokenKind::LBracket, "[", start, start_line, start_col)),
            ']' => Ok(self.make_token(TokenKind::RBracket, "]", start, start_line, start_col)),
            ',' => Ok(self.make_token(TokenKind::Comma, ",", start, start_line, start_col)),
            ':' => Ok(self.make_token(TokenKind::Colon, ":", start, start_line, start_col)),
            ';' => Ok(self.make_token(TokenKind::Semicolon, ";", start, start_line, start_col)),
            '.' => {
                if self.peek() == Some('.') {
                    self.advance();
                    Ok(self.make_token(TokenKind::DotDot, "..", start, start_line, start_col))
                } else {
                    Ok(self.make_token(TokenKind::Dot, ".", start, start_line, start_col))
                }
            }

            '"' => self.read_string(start, start_line, start_col),

            '\'' => self.read_char_literal(start, start_line, start_col),

            c if c.is_ascii_digit() => self.read_number(c, start, start_line, start_col),

            c if is_ident_start(c) => self.read_identifier(c, start, start_line, start_col),

            other => Err(format!("第{}行第{}列：未知字符 '{}'", start_line, start_col, other)),
        }
    }

    fn read_string(&mut self, start: usize, start_line: usize, start_col: usize) -> Result<Token, String> {
        let mut s = String::new();
        let mut parts: Vec<String> = Vec::new();
        let mut expr_sources: Vec<String> = Vec::new();
        let mut has_interp = false;

        loop {
            match self.advance() {
                Some('"') => break,
                Some('\\') => {
                    match self.advance() {
                        Some('n') => s.push('\n'),
                        Some('t') => s.push('\t'),
                        Some('r') => s.push('\r'),
                        Some('\\') => s.push('\\'),
                        Some('"') => s.push('"'),
                        Some('0') => s.push('\0'),
                        Some('{') => s.push('{'),
                        Some('}') => s.push('}'),
                        Some(c) => return Err(format!("第{}行：无效的转义字符 '\\{}'", self.line, c)),
                        None => return Err(format!("第{}行：字符串未闭合", start_line)),
                    }
                }
                Some('{') => {
                    has_interp = true;
                    parts.push(std::mem::take(&mut s));
                    let mut depth = 1;
                    let mut expr = String::new();
                    loop {
                        match self.advance() {
                            Some('{') => { depth += 1; expr.push('{'); }
                            Some('}') => {
                                depth -= 1;
                                if depth == 0 { break; }
                                expr.push('}');
                            }
                            Some(c) => expr.push(c),
                            None => return Err(format!("第{}行：字符串插值未闭合", start_line)),
                        }
                    }
                    expr_sources.push(expr);
                }
                Some(c) => s.push(c),
                None => return Err(format!("第{}行：字符串未闭合", start_line)),
            }
        }

        if !has_interp {
            return Ok(self.make_token(TokenKind::StringLiteral, &s, start, start_line, start_col));
        }

        // Remaining string after last interpolation
        parts.push(s);

        // Build token sequence: "part0" + (expr0) + "part1" + (expr1) + "part2" ...
        let mk = |kind: TokenKind, lit: &str| Token {
            kind,
            span: Span { start, end: self.pos, line: start_line, col: start_col },
            literal: lit.to_string(),
        };

        let mut tokens: Vec<Token> = Vec::new();
        for (i, part) in parts.iter().enumerate() {
            if i > 0 {
                // Insert the expression tokens for expr_sources[i-1]
                tokens.push(mk(TokenKind::Plus, "+"));
                tokens.push(mk(TokenKind::LParen, "("));
                let mut sub_lexer = Lexer::new(&expr_sources[i - 1]);
                let sub_tokens = sub_lexer.tokenize()
                    .map_err(|e| format!("第{}行：字符串插值解析错误: {}", start_line, e))?;
                for st in sub_tokens {
                    if st.kind == TokenKind::Eof { break; }
                    tokens.push(Token {
                        kind: st.kind,
                        span: Span { start, end: self.pos, line: start_line, col: start_col },
                        literal: st.literal,
                    });
                }
                tokens.push(mk(TokenKind::RParen, ")"));
                if !part.is_empty() {
                    tokens.push(mk(TokenKind::Plus, "+"));
                }
            }
            if !part.is_empty() || i == 0 {
                tokens.push(mk(TokenKind::StringLiteral, part));
                if i < parts.len() - 1 && (i == 0 || !part.is_empty()) {
                    // Don't add Plus here; it's added before the next expression
                }
            }
        }

        // Clean up: ensure the sequence is correct
        // The first token is returned directly, rest go to pending
        // We need: part0 + (expr0) + part1 + (expr1) + part2
        // Rebuild properly:
        let mut result_tokens: Vec<Token> = Vec::new();
        let mut first = true;
        for (i, part) in parts.iter().enumerate() {
            if i > 0 {
                // Add expression
                if !first { result_tokens.push(mk(TokenKind::Plus, "+")); }
                result_tokens.push(mk(TokenKind::LParen, "("));
                let mut sub_lexer = Lexer::new(&expr_sources[i - 1]);
                let sub_tokens = sub_lexer.tokenize()
                    .map_err(|e| format!("第{}行：字符串插值解析错误: {}", start_line, e))?;
                for st in sub_tokens {
                    if st.kind == TokenKind::Eof { break; }
                    result_tokens.push(Token {
                        kind: st.kind,
                        span: Span { start, end: self.pos, line: start_line, col: start_col },
                        literal: st.literal,
                    });
                }
                result_tokens.push(mk(TokenKind::RParen, ")"));
                first = false;
            }
            if !part.is_empty() {
                if !first { result_tokens.push(mk(TokenKind::Plus, "+")); }
                result_tokens.push(mk(TokenKind::StringLiteral, part));
                first = false;
            }
        }

        if result_tokens.is_empty() {
            return Ok(mk(TokenKind::StringLiteral, ""));
        }

        let first_token = result_tokens.remove(0);
        self.pending = result_tokens;
        Ok(first_token)
    }

    fn read_char_literal(&mut self, start: usize, start_line: usize, start_col: usize) -> Result<Token, String> {
        let c = match self.advance() {
            Some('\\') => {
                match self.advance() {
                    Some('n') => '\n',
                    Some('t') => '\t',
                    Some('r') => '\r',
                    Some('\\') => '\\',
                    Some('\'') => '\'',
                    Some('0') => '\0',
                    _ => return Err(format!("第{}行：无效的字符字面量", start_line)),
                }
            }
            Some(c) => c,
            None => return Err(format!("第{}行：字符字面量未闭合", start_line)),
        };
        if self.advance() != Some('\'') {
            return Err(format!("第{}行：字符字面量未闭合", start_line));
        }
        Ok(self.make_token(TokenKind::CharLiteral, &c.to_string(), start, start_line, start_col))
    }

    fn read_number(&mut self, first: char, start: usize, start_line: usize, start_col: usize) -> Result<Token, String> {
        let mut num = String::new();
        num.push(first);
        let mut is_float = false;

        if first == '0' && self.peek() == Some('x') {
            num.push(self.advance().unwrap());
            while let Some(c) = self.peek() {
                if c.is_ascii_hexdigit() || c == '_' {
                    num.push(self.advance().unwrap());
                } else {
                    break;
                }
            }
            return Ok(self.make_token(TokenKind::IntLiteral, &num, start, start_line, start_col));
        }

        while let Some(c) = self.peek() {
            if c.is_ascii_digit() || c == '_' {
                num.push(self.advance().unwrap());
            } else if c == '.' && !is_float {
                if let Some(next) = self.peek_next() {
                    if next.is_ascii_digit() {
                        is_float = true;
                        num.push(self.advance().unwrap());
                    } else {
                        break;
                    }
                } else {
                    break;
                }
            } else {
                break;
            }
        }

        let kind = if is_float { TokenKind::FloatLiteral } else { TokenKind::IntLiteral };
        Ok(self.make_token(kind, &num, start, start_line, start_col))
    }

    fn read_identifier(&mut self, first: char, start: usize, start_line: usize, start_col: usize) -> Result<Token, String> {
        let mut ident = String::new();
        ident.push(first);

        while let Some(c) = self.peek() {
            if is_ident_continue(c) {
                ident.push(self.advance().unwrap());
            } else {
                break;
            }
        }

        let kind = TokenKind::lookup_keyword(&ident).unwrap_or(TokenKind::Ident);
        Ok(self.make_token(kind, &ident, start, start_line, start_col))
    }
}

fn is_ident_start(c: char) -> bool {
    c.is_alphabetic() || c == '_'
}

fn is_ident_continue(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_hello_world() {
        let source = r#"函数 主函数() {
    输出行("你好，世界！")
}"#;
        let mut lexer = Lexer::new(source);
        let tokens = lexer.tokenize().unwrap();
        assert_eq!(tokens[0].kind, TokenKind::函数);
        assert_eq!(tokens[1].kind, TokenKind::Ident);
        assert_eq!(tokens[1].literal, "主函数");
        assert_eq!(tokens[2].kind, TokenKind::LParen);
        assert_eq!(tokens[3].kind, TokenKind::RParen);
        assert_eq!(tokens[4].kind, TokenKind::LBrace);
    }

    #[test]
    fn test_operators() {
        let source = "a + b == c && d >= e";
        let mut lexer = Lexer::new(source);
        let tokens = lexer.tokenize().unwrap();
        assert_eq!(tokens[1].kind, TokenKind::Plus);
        assert_eq!(tokens[3].kind, TokenKind::Eq);
        assert_eq!(tokens[5].kind, TokenKind::And);
        assert_eq!(tokens[7].kind, TokenKind::Ge);
    }

    #[test]
    fn test_chinese_keywords() {
        let source = "变量 数字 = 42";
        let mut lexer = Lexer::new(source);
        let tokens = lexer.tokenize().unwrap();
        assert_eq!(tokens[0].kind, TokenKind::变量);
        assert_eq!(tokens[1].kind, TokenKind::Ident);
        assert_eq!(tokens[2].kind, TokenKind::Assign);
        assert_eq!(tokens[3].kind, TokenKind::IntLiteral);
    }

    #[test]
    fn test_function_with_types() {
        let source = "函数 计算(宽: 小数, 高: 小数) -> 小数 { 返回 宽 * 高 }";
        let mut lexer = Lexer::new(source);
        let tokens = lexer.tokenize().unwrap();
        assert_eq!(tokens[0].kind, TokenKind::函数);
        // 函数 计算 ( 宽 : 小数 , 高 : 小数 ) -> 小数
        // 0    1   2 3 4 5    6 7 8 9    10 11 12
        assert_eq!(tokens[5].kind, TokenKind::小数);
        assert_eq!(tokens[11].kind, TokenKind::Arrow);
        assert_eq!(tokens[12].kind, TokenKind::小数);
    }
}
