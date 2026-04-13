pub mod ast;

use crate::lexer::token::{Token, TokenKind, Span};
use ast::*;

pub struct Parser {
    tokens: Vec<Token>,
    pos: usize,
}

impl Parser {
    pub fn new(tokens: Vec<Token>) -> Self {
        Parser { tokens, pos: 0 }
    }

    pub fn parse(&mut self) -> Result<Program, String> {
        let mut statements = Vec::new();
        while !self.is_at_end() {
            statements.push(self.parse_top_level()?);
        }
        Ok(Program { statements, main_start_index: 0 })
    }

    // ---- Helpers ----

    fn peek(&self) -> &Token {
        &self.tokens[self.pos]
    }

    fn peek_kind(&self) -> &TokenKind {
        &self.tokens[self.pos].kind
    }

    fn advance(&mut self) -> &Token {
        let tok = &self.tokens[self.pos];
        if self.pos < self.tokens.len() - 1 {
            self.pos += 1;
        }
        tok
    }

    fn is_at_end(&self) -> bool {
        self.peek_kind() == &TokenKind::Eof
    }

    fn expect(&mut self, kind: &TokenKind) -> Result<Token, String> {
        if self.peek_kind() == kind {
            Ok(self.advance().clone())
        } else {
            Err(format!(
                "第{}行第{}列：期望 '{}'，但遇到了 '{}'",
                self.peek().span.line,
                self.peek().span.col,
                kind,
                self.peek().kind,
            ))
        }
    }

    fn check(&self, kind: &TokenKind) -> bool {
        self.peek_kind() == kind
    }

    fn match_token(&mut self, kind: &TokenKind) -> bool {
        if self.check(kind) {
            self.advance();
            true
        } else {
            false
        }
    }

    fn current_span(&self) -> Span {
        self.peek().span
    }

    fn is_statement_start(&self) -> bool {
        matches!(
            self.peek_kind(),
            TokenKind::变量 | TokenKind::常量 | TokenKind::返回
            | TokenKind::跳出 | TokenKind::继续 | TokenKind::如果
            | TokenKind::当 | TokenKind::循环 | TokenKind::函数
            | TokenKind::协程 | TokenKind::结构 | TokenKind::实现
            | TokenKind::让出 | TokenKind::等待 | TokenKind::发送
            | TokenKind::接收 | TokenKind::引入 | TokenKind::模块
            | TokenKind::外部 | TokenKind::公开
            | TokenKind::线程 | TokenKind::尝试 | TokenKind::抛出
            | TokenKind::匹配
        )
    }

    // ---- Top Level ----

    fn parse_top_level(&mut self) -> Result<Statement, String> {
        let span = self.current_span();

        match self.peek_kind().clone() {
            TokenKind::函数 => self.parse_function_decl(false, false, false),
            TokenKind::协程 => self.parse_function_decl(false, false, true),
            TokenKind::变量 => self.parse_var_decl(),
            TokenKind::常量 => self.parse_const_decl(),
            TokenKind::结构 => self.parse_struct_decl(false),
            TokenKind::枚举 => self.parse_enum_decl(),
            TokenKind::实现 => self.parse_impl_block(),
            TokenKind::外部 => self.parse_extern_block(),
            TokenKind::引入 => self.parse_import(),
            TokenKind::模块 => self.parse_module(),
            TokenKind::公开 => {
                self.advance();
                match self.peek_kind().clone() {
                    TokenKind::导出 => {
                        self.advance();
                        self.parse_function_decl(true, true, false)
                    }
                    TokenKind::函数 => self.parse_function_decl(true, false, false),
                    TokenKind::协程 => self.parse_function_decl(true, false, true),
                    TokenKind::结构 => self.parse_struct_decl(true),
                    _ => Err(format!(
                        "第{}行：'公开' 后期望 '函数'、'协程'、'导出' 或 '结构'",
                        span.line,
                    )),
                }
            }
            _ => self.parse_statement(),
        }
    }

    // ---- Declarations ----

    fn parse_function_decl(&mut self, is_public: bool, is_export: bool, is_coroutine: bool) -> Result<Statement, String> {
        let span = self.current_span();
        if is_coroutine {
            self.expect(&TokenKind::协程)?;
        } else {
            self.expect(&TokenKind::函数)?;
        }
        let name_tok = self.expect(&TokenKind::Ident)?;
        let name = name_tok.literal.clone();

        self.expect(&TokenKind::LParen)?;
        let params = self.parse_params()?;
        self.expect(&TokenKind::RParen)?;

        let return_type = if self.match_token(&TokenKind::Arrow) {
            Some(self.parse_type()?)
        } else {
            None
        };

        self.expect(&TokenKind::LBrace)?;
        let body = self.parse_block_body()?;
        self.expect(&TokenKind::RBrace)?;

        Ok(Statement {
            kind: StmtKind::Function(FunctionDecl {
                name,
                params,
                return_type,
                body,
                is_public,
                is_export,
                is_coroutine,
            }),
            span,
        })
    }

    fn parse_params(&mut self) -> Result<Vec<Param>, String> {
        let mut params = Vec::new();
        if self.check(&TokenKind::RParen) {
            return Ok(params);
        }

        loop {
            let span = self.current_span();
            if self.check(&TokenKind::自身) {
                self.advance();
                params.push(Param {
                    name: "自身".to_string(),
                    type_expr: TypeExpr {
                        kind: TypeExprKind::Named("自身".to_string()),
                        span,
                    },
                    span,
                });
            } else {
                let name_tok = self.expect(&TokenKind::Ident)?;
                self.expect(&TokenKind::Colon)?;
                let type_expr = self.parse_type()?;
                params.push(Param {
                    name: name_tok.literal.clone(),
                    type_expr,
                    span,
                });
            }
            if !self.match_token(&TokenKind::Comma) {
                break;
            }
        }
        Ok(params)
    }

    fn parse_var_decl(&mut self) -> Result<Statement, String> {
        let span = self.current_span();
        self.expect(&TokenKind::变量)?;
        let name_tok = self.expect(&TokenKind::Ident)?;
        let name = name_tok.literal.clone();

        let type_expr = if self.match_token(&TokenKind::Colon) {
            Some(self.parse_type()?)
        } else {
            None
        };

        let init = if self.match_token(&TokenKind::Assign) {
            Some(self.parse_expression()?)
        } else {
            None
        };

        Ok(Statement {
            kind: StmtKind::VarDecl(VarDecl { name, type_expr, init }),
            span,
        })
    }

    fn parse_const_decl(&mut self) -> Result<Statement, String> {
        let span = self.current_span();
        self.expect(&TokenKind::常量)?;
        let name_tok = self.expect(&TokenKind::Ident)?;
        let name = name_tok.literal.clone();

        let type_expr = if self.match_token(&TokenKind::Colon) {
            Some(self.parse_type()?)
        } else {
            None
        };

        self.expect(&TokenKind::Assign)?;
        let init = self.parse_expression()?;

        Ok(Statement {
            kind: StmtKind::ConstDecl(ConstDecl { name, type_expr, init }),
            span,
        })
    }

    fn parse_struct_decl(&mut self, is_public: bool) -> Result<Statement, String> {
        let span = self.current_span();
        self.expect(&TokenKind::结构)?;
        let name_tok = self.expect(&TokenKind::Ident)?;
        let name = name_tok.literal.clone();

        self.expect(&TokenKind::LBrace)?;
        let mut fields = Vec::new();
        while !self.check(&TokenKind::RBrace) {
            let fspan = self.current_span();
            let fname_tok = self.expect(&TokenKind::Ident)?;
            self.expect(&TokenKind::Colon)?;
            let ftype = self.parse_type()?;
            self.match_token(&TokenKind::Comma);
            fields.push(FieldDecl {
                name: fname_tok.literal.clone(),
                type_expr: ftype,
                span: fspan,
            });
        }
        self.expect(&TokenKind::RBrace)?;

        Ok(Statement {
            kind: StmtKind::StructDecl(StructDecl { name, fields, is_public }),
            span,
        })
    }

    fn parse_enum_decl(&mut self) -> Result<Statement, String> {
        let span = self.current_span();
        self.expect(&TokenKind::枚举)?;
        let name_tok = self.expect(&TokenKind::Ident)?;
        let name = name_tok.literal.clone();

        self.expect(&TokenKind::LBrace)?;
        let mut variants = Vec::new();
        while !self.check(&TokenKind::RBrace) {
            let vname_tok = self.expect(&TokenKind::Ident)?;
            let fields = if self.match_token(&TokenKind::LParen) {
                let mut types = Vec::new();
                if !self.check(&TokenKind::RParen) {
                    loop {
                        types.push(self.parse_type()?);
                        if !self.match_token(&TokenKind::Comma) {
                            break;
                        }
                    }
                }
                self.expect(&TokenKind::RParen)?;
                Some(types)
            } else {
                None
            };
            self.match_token(&TokenKind::Comma);
            variants.push(EnumVariant {
                name: vname_tok.literal.clone(),
                fields,
            });
        }
        self.expect(&TokenKind::RBrace)?;

        Ok(Statement {
            kind: StmtKind::EnumDecl(EnumDecl { name, variants }),
            span,
        })
    }

    fn parse_impl_block(&mut self) -> Result<Statement, String> {
        let span = self.current_span();
        self.expect(&TokenKind::实现)?;
        let target_tok = self.expect(&TokenKind::Ident)?;
        let target = target_tok.literal.clone();

        self.expect(&TokenKind::LBrace)?;
        let mut methods = Vec::new();
        while !self.check(&TokenKind::RBrace) {
            let is_pub = self.match_token(&TokenKind::公开);
            let is_export = if is_pub { self.match_token(&TokenKind::导出) } else { false };
            let is_coro = self.check(&TokenKind::协程);
            let method_stmt = self.parse_function_decl(is_pub, is_export, is_coro)?;
            if let StmtKind::Function(f) = method_stmt.kind {
                methods.push(f);
            }
        }
        self.expect(&TokenKind::RBrace)?;

        Ok(Statement {
            kind: StmtKind::ImplBlock(ImplBlock { target, methods }),
            span,
        })
    }

    fn parse_extern_block(&mut self) -> Result<Statement, String> {
        let span = self.current_span();
        self.expect(&TokenKind::外部)?;
        let lib_tok = self.expect(&TokenKind::StringLiteral)?;
        let lib_name = lib_tok.literal.clone();

        let calling_convention = if self.check(&TokenKind::调用约定) {
            self.advance();
            self.expect(&TokenKind::LParen)?;
            let conv_tok = self.expect(&TokenKind::StringLiteral)?;
            self.expect(&TokenKind::RParen)?;
            Some(conv_tok.literal.clone())
        } else {
            None
        };

        self.expect(&TokenKind::LBrace)?;
        let mut functions = Vec::new();
        while !self.check(&TokenKind::RBrace) {
            self.expect(&TokenKind::函数)?;
            let fname_tok = self.expect(&TokenKind::Ident)?;
            self.expect(&TokenKind::LParen)?;
            let params = self.parse_params()?;
            self.expect(&TokenKind::RParen)?;
            let return_type = if self.match_token(&TokenKind::Arrow) {
                Some(self.parse_type()?)
            } else {
                None
            };
            functions.push(ExternFuncDecl {
                name: fname_tok.literal.clone(),
                params,
                return_type,
            });
        }
        self.expect(&TokenKind::RBrace)?;

        Ok(Statement {
            kind: StmtKind::ExternBlock(ExternBlock {
                lib_name,
                calling_convention,
                functions,
            }),
            span,
        })
    }

    fn parse_import(&mut self) -> Result<Statement, String> {
        let span = self.current_span();
        self.expect(&TokenKind::引入)?;
        let mut path = Vec::new();
        let first = self.expect(&TokenKind::Ident)?;
        path.push(first.literal.clone());
        while self.match_token(&TokenKind::Dot) {
            let part = self.expect(&TokenKind::Ident)?;
            path.push(part.literal.clone());
        }
        Ok(Statement {
            kind: StmtKind::Import(ImportStmt { path }),
            span,
        })
    }

    fn parse_module(&mut self) -> Result<Statement, String> {
        let span = self.current_span();
        self.expect(&TokenKind::模块)?;
        let name_tok = self.expect(&TokenKind::Ident)?;
        Ok(Statement {
            kind: StmtKind::Module(ModuleStmt { name: name_tok.literal.clone() }),
            span,
        })
    }

    // ---- Statements ----

    fn parse_statement(&mut self) -> Result<Statement, String> {
        let span = self.current_span();
        match self.peek_kind().clone() {
            TokenKind::变量 => self.parse_var_decl(),
            TokenKind::常量 => self.parse_const_decl(),
            TokenKind::返回 => {
                self.advance();
                if self.is_statement_start() || self.check(&TokenKind::RBrace) || self.check(&TokenKind::Eof) {
                    Ok(Statement { kind: StmtKind::Return(None), span })
                } else {
                    let expr = self.parse_expression()?;
                    Ok(Statement { kind: StmtKind::Return(Some(expr)), span })
                }
            }
            TokenKind::跳出 => {
                self.advance();
                Ok(Statement { kind: StmtKind::Break, span })
            }
            TokenKind::继续 => {
                self.advance();
                Ok(Statement { kind: StmtKind::Continue, span })
            }
            TokenKind::让出 => {
                self.advance();
                Ok(Statement { kind: StmtKind::Yield(None), span })
            }
            TokenKind::等待 => {
                self.advance();
                let expr = self.parse_expression()?;
                Ok(Statement { kind: StmtKind::Await(expr), span })
            }
            TokenKind::发送 => {
                self.advance();
                let value = self.parse_expression()?;
                self.expect(&TokenKind::Arrow)?;
                let channel = self.parse_expression()?;
                Ok(Statement {
                    kind: StmtKind::Send(SendStmt { channel, value }),
                    span,
                })
            }
            TokenKind::接收 => {
                self.advance();
                let var_tok = self.expect(&TokenKind::Ident)?;
                self.expect(&TokenKind::Arrow)?;
                let channel = self.parse_expression()?;
                Ok(Statement {
                    kind: StmtKind::Receive(ReceiveStmt {
                        var_name: var_tok.literal.clone(),
                        channel,
                    }),
                    span,
                })
            }
            TokenKind::如果 => self.parse_if(),
            TokenKind::当 => self.parse_while(),
            TokenKind::循环 => self.parse_for_in(),
            TokenKind::线程 => self.parse_thread_spawn(),
            TokenKind::尝试 => self.parse_try_catch(),
            TokenKind::抛出 => {
                self.advance();
                let expr = self.parse_expression()?;
                Ok(Statement { kind: StmtKind::Throw(expr), span })
            }
            TokenKind::匹配 => self.parse_match(),
            TokenKind::LBrace => {
                self.advance();
                let body = self.parse_block_body()?;
                self.expect(&TokenKind::RBrace)?;
                Ok(Statement { kind: StmtKind::Block(body), span })
            }
            _ => {
                let expr = self.parse_expression()?;
                if let Some(op) = self.try_assign_op() {
                    let value = self.parse_expression()?;
                    Ok(Statement {
                        kind: StmtKind::Assignment(AssignStmt {
                            target: expr,
                            op,
                            value,
                        }),
                        span,
                    })
                } else {
                    Ok(Statement { kind: StmtKind::Expression(expr), span })
                }
            }
        }
    }

    fn try_assign_op(&mut self) -> Option<AssignOp> {
        let op = match self.peek_kind() {
            TokenKind::Assign => AssignOp::Assign,
            TokenKind::PlusAssign => AssignOp::AddAssign,
            TokenKind::MinusAssign => AssignOp::SubAssign,
            TokenKind::StarAssign => AssignOp::MulAssign,
            TokenKind::SlashAssign => AssignOp::DivAssign,
            _ => return None,
        };
        self.advance();
        Some(op)
    }

    fn parse_if(&mut self) -> Result<Statement, String> {
        let span = self.current_span();
        self.expect(&TokenKind::如果)?;
        let condition = self.parse_expression()?;
        self.expect(&TokenKind::LBrace)?;
        let then_body = self.parse_block_body()?;
        self.expect(&TokenKind::RBrace)?;

        let else_body = if self.match_token(&TokenKind::否则) {
            if self.check(&TokenKind::如果) {
                let else_if = self.parse_if()?;
                Some(vec![else_if])
            } else {
                self.expect(&TokenKind::LBrace)?;
                let body = self.parse_block_body()?;
                self.expect(&TokenKind::RBrace)?;
                Some(body)
            }
        } else {
            None
        };

        Ok(Statement {
            kind: StmtKind::If(IfStmt { condition, then_body, else_body }),
            span,
        })
    }

    fn parse_while(&mut self) -> Result<Statement, String> {
        let span = self.current_span();
        self.expect(&TokenKind::当)?;
        let condition = self.parse_expression()?;
        self.expect(&TokenKind::LBrace)?;
        let body = self.parse_block_body()?;
        self.expect(&TokenKind::RBrace)?;

        Ok(Statement {
            kind: StmtKind::While(WhileStmt { condition, body }),
            span,
        })
    }

    fn parse_for_in(&mut self) -> Result<Statement, String> {
        let span = self.current_span();
        self.expect(&TokenKind::循环)?;
        let var_tok = self.expect(&TokenKind::Ident)?;
        self.expect(&TokenKind::在)?;
        let iterable = self.parse_expression()?;
        self.expect(&TokenKind::LBrace)?;
        let body = self.parse_block_body()?;
        self.expect(&TokenKind::RBrace)?;

        Ok(Statement {
            kind: StmtKind::ForIn(ForInStmt {
                var_name: var_tok.literal.clone(),
                iterable,
                body,
            }),
            span,
        })
    }

    fn parse_thread_spawn(&mut self) -> Result<Statement, String> {
        let span = self.current_span();
        self.expect(&TokenKind::线程)?;
        let var_name = if self.check(&TokenKind::Ident) && {
            let saved = self.pos;
            self.advance();
            let is_assign = self.check(&TokenKind::Assign);
            self.pos = saved;
            is_assign
        } {
            let name = self.expect(&TokenKind::Ident)?.literal.clone();
            self.expect(&TokenKind::Assign)?;
            Some(name)
        } else {
            None
        };
        let expr = self.parse_expression()?;
        Ok(Statement {
            kind: StmtKind::ThreadSpawn(ThreadSpawnStmt { var_name, expr }),
            span,
        })
    }

    fn parse_try_catch(&mut self) -> Result<Statement, String> {
        let span = self.current_span();
        self.expect(&TokenKind::尝试)?;
        self.expect(&TokenKind::LBrace)?;
        let try_body = self.parse_block_body()?;
        self.expect(&TokenKind::RBrace)?;
        self.expect(&TokenKind::捕获)?;
        let catch_var = if self.check(&TokenKind::Ident) {
            let name = self.advance().literal.clone();
            Some(name)
        } else {
            None
        };
        self.expect(&TokenKind::LBrace)?;
        let catch_body = self.parse_block_body()?;
        self.expect(&TokenKind::RBrace)?;
        Ok(Statement {
            kind: StmtKind::TryCatch(TryCatchStmt { try_body, catch_var, catch_body }),
            span,
        })
    }

    fn parse_match(&mut self) -> Result<Statement, String> {
        let span = self.current_span();
        self.expect(&TokenKind::匹配)?;
        let expr = self.parse_expression()?;
        self.expect(&TokenKind::LBrace)?;
        let mut arms = Vec::new();
        let mut default = None;
        while !self.check(&TokenKind::RBrace) && !self.is_at_end() {
            if self.match_token(&TokenKind::默认) {
                if !self.match_token(&TokenKind::FatArrow) {
                    self.expect(&TokenKind::Arrow)?;
                }
                self.expect(&TokenKind::LBrace)?;
                default = Some(self.parse_block_body()?);
                self.expect(&TokenKind::RBrace)?;
            } else {
                let pattern = self.parse_expression()?;
                if !self.match_token(&TokenKind::FatArrow) {
                    self.expect(&TokenKind::Arrow)?;
                }
                self.expect(&TokenKind::LBrace)?;
                let body = self.parse_block_body()?;
                self.expect(&TokenKind::RBrace)?;
                arms.push(MatchArm { pattern, body });
            }
        }
        self.expect(&TokenKind::RBrace)?;
        Ok(Statement {
            kind: StmtKind::Match(MatchStmt { expr, arms, default }),
            span,
        })
    }

    fn parse_block_body(&mut self) -> Result<Vec<Statement>, String> {
        let mut stmts = Vec::new();
        while !self.check(&TokenKind::RBrace) && !self.is_at_end() {
            stmts.push(self.parse_statement()?);
        }
        Ok(stmts)
    }

    // ---- Expressions (Pratt parser) ----

    fn parse_expression(&mut self) -> Result<Expr, String> {
        self.parse_or_expr()
    }

    fn parse_or_expr(&mut self) -> Result<Expr, String> {
        let mut left = self.parse_and_expr()?;
        while self.check(&TokenKind::Or) || self.check(&TokenKind::或) {
            self.advance();
            let right = self.parse_and_expr()?;
            let span = left.span;
            left = Expr {
                kind: ExprKind::BinaryOp {
                    op: BinOp::Or,
                    left: Box::new(left),
                    right: Box::new(right),
                },
                span,
            };
        }
        Ok(left)
    }

    fn parse_and_expr(&mut self) -> Result<Expr, String> {
        let mut left = self.parse_bitor_expr()?;
        while self.check(&TokenKind::And) || self.check(&TokenKind::且) {
            self.advance();
            let right = self.parse_bitor_expr()?;
            let span = left.span;
            left = Expr {
                kind: ExprKind::BinaryOp {
                    op: BinOp::And,
                    left: Box::new(left),
                    right: Box::new(right),
                },
                span,
            };
        }
        Ok(left)
    }

    fn parse_bitor_expr(&mut self) -> Result<Expr, String> {
        let mut left = self.parse_bitxor_expr()?;
        while self.check(&TokenKind::Pipe) {
            self.advance();
            let right = self.parse_bitxor_expr()?;
            let span = left.span;
            left = Expr {
                kind: ExprKind::BinaryOp { op: BinOp::BitOr, left: Box::new(left), right: Box::new(right) },
                span,
            };
        }
        Ok(left)
    }

    fn parse_bitxor_expr(&mut self) -> Result<Expr, String> {
        let mut left = self.parse_bitand_expr()?;
        while self.check(&TokenKind::Caret) {
            self.advance();
            let right = self.parse_bitand_expr()?;
            let span = left.span;
            left = Expr {
                kind: ExprKind::BinaryOp { op: BinOp::BitXor, left: Box::new(left), right: Box::new(right) },
                span,
            };
        }
        Ok(left)
    }

    fn parse_bitand_expr(&mut self) -> Result<Expr, String> {
        let mut left = self.parse_equality()?;
        while self.check(&TokenKind::Ampersand) {
            self.advance();
            let right = self.parse_equality()?;
            let span = left.span;
            left = Expr {
                kind: ExprKind::BinaryOp { op: BinOp::BitAnd, left: Box::new(left), right: Box::new(right) },
                span,
            };
        }
        Ok(left)
    }

    fn parse_equality(&mut self) -> Result<Expr, String> {
        let mut left = self.parse_comparison()?;
        loop {
            let op = match self.peek_kind() {
                TokenKind::Eq => BinOp::Eq,
                TokenKind::Ne => BinOp::Ne,
                _ => break,
            };
            self.advance();
            let right = self.parse_comparison()?;
            let span = left.span;
            left = Expr {
                kind: ExprKind::BinaryOp { op, left: Box::new(left), right: Box::new(right) },
                span,
            };
        }
        Ok(left)
    }

    fn parse_comparison(&mut self) -> Result<Expr, String> {
        let mut left = self.parse_shift_expr()?;
        loop {
            let op = match self.peek_kind() {
                TokenKind::Lt => BinOp::Lt,
                TokenKind::Gt => BinOp::Gt,
                TokenKind::Le => BinOp::Le,
                TokenKind::Ge => BinOp::Ge,
                _ => break,
            };
            self.advance();
            let right = self.parse_addition()?;
            let span = left.span;
            left = Expr {
                kind: ExprKind::BinaryOp { op, left: Box::new(left), right: Box::new(right) },
                span,
            };
        }
        Ok(left)
    }

    fn parse_shift_expr(&mut self) -> Result<Expr, String> {
        let mut left = self.parse_addition()?;
        loop {
            let op = match self.peek_kind() {
                TokenKind::Shl => BinOp::Shl,
                TokenKind::Shr => BinOp::Shr,
                _ => break,
            };
            self.advance();
            let right = self.parse_addition()?;
            let span = left.span;
            left = Expr {
                kind: ExprKind::BinaryOp { op, left: Box::new(left), right: Box::new(right) },
                span,
            };
        }
        Ok(left)
    }

    fn parse_addition(&mut self) -> Result<Expr, String> {
        let mut left = self.parse_multiplication()?;
        loop {
            if self.check(&TokenKind::DotDot) {
                self.advance();
                let right = self.parse_multiplication()?;
                let span = left.span;
                left = Expr {
                    kind: ExprKind::Range { start: Box::new(left), end: Box::new(right), inclusive: false },
                    span,
                };
                break;
            }
            let op = match self.peek_kind() {
                TokenKind::Plus => BinOp::Add,
                TokenKind::Minus => BinOp::Sub,
                _ => break,
            };
            self.advance();
            let right = self.parse_multiplication()?;
            let span = left.span;
            left = Expr {
                kind: ExprKind::BinaryOp { op, left: Box::new(left), right: Box::new(right) },
                span,
            };
        }
        Ok(left)
    }

    fn parse_multiplication(&mut self) -> Result<Expr, String> {
        let mut left = self.parse_unary()?;
        loop {
            let op = match self.peek_kind() {
                TokenKind::Star => BinOp::Mul,
                TokenKind::Slash => BinOp::Div,
                TokenKind::Percent => BinOp::Mod,
                _ => break,
            };
            self.advance();
            let right = self.parse_unary()?;
            let span = left.span;
            left = Expr {
                kind: ExprKind::BinaryOp { op, left: Box::new(left), right: Box::new(right) },
                span,
            };
        }
        Ok(left)
    }

    fn parse_unary(&mut self) -> Result<Expr, String> {
        let span = self.current_span();
        match self.peek_kind().clone() {
            TokenKind::Minus => {
                self.advance();
                let operand = self.parse_unary()?;
                Ok(Expr {
                    kind: ExprKind::UnaryOp { op: UnaryOp::Neg, operand: Box::new(operand) },
                    span,
                })
            }
            TokenKind::Not | TokenKind::非 => {
                self.advance();
                let operand = self.parse_unary()?;
                Ok(Expr {
                    kind: ExprKind::UnaryOp { op: UnaryOp::Not, operand: Box::new(operand) },
                    span,
                })
            }
            TokenKind::Tilde => {
                self.advance();
                let operand = self.parse_unary()?;
                Ok(Expr {
                    kind: ExprKind::UnaryOp { op: UnaryOp::BitNot, operand: Box::new(operand) },
                    span,
                })
            }
            TokenKind::Ampersand => {
                self.advance();
                let name_tok = self.expect(&TokenKind::Ident)?;
                Ok(Expr {
                    kind: ExprKind::FuncRef(name_tok.literal.clone()),
                    span,
                })
            }
            _ => self.parse_postfix(),
        }
    }

    fn parse_postfix(&mut self) -> Result<Expr, String> {
        let mut expr = self.parse_primary()?;
        loop {
            match self.peek_kind() {
                TokenKind::LParen => {
                    self.advance();
                    let args = self.parse_call_args()?;
                    self.expect(&TokenKind::RParen)?;
                    let span = expr.span;
                    expr = Expr {
                        kind: ExprKind::Call { callee: Box::new(expr), args },
                        span,
                    };
                }
                TokenKind::Dot => {
                    self.advance();
                    let field_tok = self.expect(&TokenKind::Ident)?;
                    let span = expr.span;
                    expr = Expr {
                        kind: ExprKind::FieldAccess {
                            object: Box::new(expr),
                            field: field_tok.literal.clone(),
                        },
                        span,
                    };
                }
                TokenKind::LBracket => {
                    self.advance();
                    let index = self.parse_expression()?;
                    self.expect(&TokenKind::RBracket)?;
                    let span = expr.span;
                    expr = Expr {
                        kind: ExprKind::Index { object: Box::new(expr), index: Box::new(index) },
                        span,
                    };
                }
                TokenKind::作为 => {
                    self.advance();
                    let target_type = self.parse_type()?;
                    let span = expr.span;
                    expr = Expr {
                        kind: ExprKind::Cast { expr: Box::new(expr), target_type },
                        span,
                    };
                }
                _ => break,
            }
        }
        Ok(expr)
    }

    fn parse_call_args(&mut self) -> Result<Vec<Expr>, String> {
        let mut args = Vec::new();
        if self.check(&TokenKind::RParen) {
            return Ok(args);
        }
        loop {
            args.push(self.parse_expression()?);
            if !self.match_token(&TokenKind::Comma) {
                break;
            }
        }
        Ok(args)
    }

    fn parse_primary(&mut self) -> Result<Expr, String> {
        let span = self.current_span();
        let tok = self.advance().clone();
        match tok.kind {
            TokenKind::IntLiteral => {
                let val: i64 = tok.literal.replace('_', "").parse().map_err(|_| {
                    format!("第{}行：无效的整数 '{}'", span.line, tok.literal)
                })?;
                Ok(Expr { kind: ExprKind::IntLiteral(val), span })
            }
            TokenKind::FloatLiteral => {
                let val: f64 = tok.literal.replace('_', "").parse().map_err(|_| {
                    format!("第{}行：无效的小数 '{}'", span.line, tok.literal)
                })?;
                Ok(Expr { kind: ExprKind::FloatLiteral(val), span })
            }
            TokenKind::StringLiteral => {
                Ok(Expr { kind: ExprKind::StringLiteral(tok.literal.clone()), span })
            }
            TokenKind::CharLiteral => {
                let ch = tok.literal.chars().next().unwrap_or('\0');
                Ok(Expr { kind: ExprKind::CharLiteral(ch), span })
            }
            TokenKind::真 => Ok(Expr { kind: ExprKind::BoolLiteral(true), span }),
            TokenKind::假 => Ok(Expr { kind: ExprKind::BoolLiteral(false), span }),
            TokenKind::空 => Ok(Expr { kind: ExprKind::NullLiteral, span }),
            TokenKind::自身 => Ok(Expr { kind: ExprKind::SelfRef, span }),
            TokenKind::Ident => {
                if self.check(&TokenKind::LBrace) {
                    let saved = self.pos;
                    self.advance();
                    if self.check(&TokenKind::Ident) {
                        let name_pos = self.pos;
                        self.advance();
                        if self.check(&TokenKind::Colon) {
                            self.pos = saved;
                            self.advance();
                            return self.parse_struct_init(tok.literal.clone(), span);
                        }
                        self.pos = saved;
                    } else {
                        self.pos = saved;
                    }
                }

                if self.check(&TokenKind::LBracket) && tok.literal == "数组" {
                    self.advance();
                    let mut elements = Vec::new();
                    if !self.check(&TokenKind::RBracket) {
                        loop {
                            elements.push(self.parse_expression()?);
                            if !self.match_token(&TokenKind::Comma) {
                                break;
                            }
                        }
                    }
                    self.expect(&TokenKind::RBracket)?;
                    return Ok(Expr { kind: ExprKind::ArrayLiteral(elements), span });
                }

                Ok(Expr { kind: ExprKind::Identifier(tok.literal.clone()), span })
            }
            TokenKind::LBracket => {
                let mut elements = Vec::new();
                if !self.check(&TokenKind::RBracket) {
                    loop {
                        elements.push(self.parse_expression()?);
                        if !self.match_token(&TokenKind::Comma) { break; }
                    }
                }
                self.expect(&TokenKind::RBracket)?;
                Ok(Expr { kind: ExprKind::ArrayLiteral(elements), span })
            }
            TokenKind::LBrace => {
                let body = self.parse_block_body()?;
                self.expect(&TokenKind::RBrace)?;
                Ok(Expr {
                    kind: ExprKind::Lambda { params: vec![], body },
                    span,
                })
            }
            TokenKind::LParen => {
                let expr = self.parse_expression()?;
                self.expect(&TokenKind::RParen)?;
                Ok(expr)
            }
            TokenKind::等待 => {
                let expr = self.parse_postfix()?;
                Ok(Expr { kind: ExprKind::AwaitExpr(Box::new(expr)), span })
            }
            TokenKind::异步 => {
                let expr = self.parse_postfix()?;
                Ok(Expr { kind: ExprKind::SpawnExpr(Box::new(expr)), span })
            }
            TokenKind::接收 => {
                let ch = self.parse_postfix()?;
                Ok(Expr { kind: ExprKind::ReceiveExpr(Box::new(ch)), span })
            }
            TokenKind::通道 => {
                self.expect(&TokenKind::LParen)?;
                let type_expr = self.parse_type()?;
                let capacity = if self.match_token(&TokenKind::Comma) {
                    Some(Box::new(self.parse_expression()?))
                } else {
                    None
                };
                self.expect(&TokenKind::RParen)?;
                Ok(Expr { kind: ExprKind::ChannelCreate(Box::new(type_expr), capacity), span })
            }
            _ => Err(format!(
                "第{}行第{}列：未期望的标记 '{}'",
                span.line, span.col, tok.kind,
            )),
        }
    }

    fn parse_struct_init(&mut self, name: String, span: Span) -> Result<Expr, String> {
        let mut fields = Vec::new();
        while !self.check(&TokenKind::RBrace) {
            let fname_tok = self.expect(&TokenKind::Ident)?;
            self.expect(&TokenKind::Colon)?;
            let value = self.parse_expression()?;
            self.match_token(&TokenKind::Comma);
            fields.push((fname_tok.literal.clone(), value));
        }
        self.expect(&TokenKind::RBrace)?;
        Ok(Expr {
            kind: ExprKind::StructInit { name, fields },
            span,
        })
    }

    // ---- Types ----

    fn parse_type(&mut self) -> Result<TypeExpr, String> {
        let span = self.current_span();
        let tok = self.advance().clone();

        match tok.kind {
            TokenKind::整数 => Ok(TypeExpr { kind: TypeExprKind::Named("整数".into()), span }),
            TokenKind::整数8 => Ok(TypeExpr { kind: TypeExprKind::Named("整数8".into()), span }),
            TokenKind::整数16 => Ok(TypeExpr { kind: TypeExprKind::Named("整数16".into()), span }),
            TokenKind::整数32 => Ok(TypeExpr { kind: TypeExprKind::Named("整数32".into()), span }),
            TokenKind::整数64 => Ok(TypeExpr { kind: TypeExprKind::Named("整数64".into()), span }),
            TokenKind::无符号整数 => Ok(TypeExpr { kind: TypeExprKind::Named("无符号整数".into()), span }),
            TokenKind::无符号整数8 => Ok(TypeExpr { kind: TypeExprKind::Named("无符号整数8".into()), span }),
            TokenKind::无符号整数16 => Ok(TypeExpr { kind: TypeExprKind::Named("无符号整数16".into()), span }),
            TokenKind::无符号整数32 => Ok(TypeExpr { kind: TypeExprKind::Named("无符号整数32".into()), span }),
            TokenKind::无符号整数64 => Ok(TypeExpr { kind: TypeExprKind::Named("无符号整数64".into()), span }),
            TokenKind::小数 => Ok(TypeExpr { kind: TypeExprKind::Named("小数".into()), span }),
            TokenKind::小数32 => Ok(TypeExpr { kind: TypeExprKind::Named("小数32".into()), span }),
            TokenKind::字符串Type => Ok(TypeExpr { kind: TypeExprKind::Named("字符串".into()), span }),
            TokenKind::布尔 => Ok(TypeExpr { kind: TypeExprKind::Named("布尔".into()), span }),
            TokenKind::字符Type => Ok(TypeExpr { kind: TypeExprKind::Named("字符".into()), span }),
            TokenKind::空类型 => Ok(TypeExpr { kind: TypeExprKind::Void, span }),
            TokenKind::指针 => {
                if self.match_token(&TokenKind::Lt) {
                    let inner = self.parse_type()?;
                    self.expect(&TokenKind::Gt)?;
                    Ok(TypeExpr { kind: TypeExprKind::Pointer(Some(Box::new(inner))), span })
                } else {
                    Ok(TypeExpr { kind: TypeExprKind::Pointer(None), span })
                }
            }
            TokenKind::通道 => {
                self.expect(&TokenKind::Lt)?;
                let inner = self.parse_type()?;
                self.expect(&TokenKind::Gt)?;
                Ok(TypeExpr { kind: TypeExprKind::Channel(Box::new(inner)), span })
            }
            TokenKind::Ident => {
                let name = tok.literal.clone();
                if name == "数组" {
                    if self.match_token(&TokenKind::Lt) {
                        let inner = self.parse_type()?;
                        self.expect(&TokenKind::Gt)?;
                        Ok(TypeExpr { kind: TypeExprKind::Array(Box::new(inner)), span })
                    } else {
                        Ok(TypeExpr { kind: TypeExprKind::Named(name), span })
                    }
                } else if name == "字典" {
                    if self.match_token(&TokenKind::Lt) {
                        let key = self.parse_type()?;
                        self.expect(&TokenKind::Comma)?;
                        let val = self.parse_type()?;
                        self.expect(&TokenKind::Gt)?;
                        Ok(TypeExpr { kind: TypeExprKind::Dict(Box::new(key), Box::new(val)), span })
                    } else {
                        Ok(TypeExpr { kind: TypeExprKind::Named(name), span })
                    }
                } else {
                    Ok(TypeExpr { kind: TypeExprKind::Named(name), span })
                }
            }
            _ => Err(format!("第{}行：期望类型，但遇到了 '{}'", span.line, tok.kind)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lexer::Lexer;

    fn parse_source(source: &str) -> Result<Program, String> {
        let mut lexer = Lexer::new(source);
        let tokens = lexer.tokenize()?;
        let mut parser = Parser::new(tokens);
        parser.parse()
    }

    #[test]
    fn test_parse_hello_world() {
        let program = parse_source(r#"函数 主函数() {
            输出行("你好，世界！")
        }"#).unwrap();
        assert_eq!(program.statements.len(), 1);
        if let StmtKind::Function(f) = &program.statements[0].kind {
            assert_eq!(f.name, "主函数");
            assert!(f.params.is_empty());
        } else {
            panic!("expected function");
        }
    }

    #[test]
    fn test_parse_var_and_arithmetic() {
        let program = parse_source("变量 x = 1 + 2 * 3").unwrap();
        assert_eq!(program.statements.len(), 1);
        if let StmtKind::VarDecl(v) = &program.statements[0].kind {
            assert_eq!(v.name, "x");
        } else {
            panic!("expected var decl");
        }
    }

    #[test]
    fn test_parse_struct() {
        let program = parse_source("结构 人 { 名字: 字符串, 年龄: 整数 }").unwrap();
        if let StmtKind::StructDecl(s) = &program.statements[0].kind {
            assert_eq!(s.name, "人");
            assert_eq!(s.fields.len(), 2);
        } else {
            panic!("expected struct");
        }
    }

    #[test]
    fn test_parse_extern_block() {
        let program = parse_source(r#"外部 "kernel32.dll" {
            函数 Sleep(毫秒: 无符号整数32)
        }"#).unwrap();
        if let StmtKind::ExternBlock(e) = &program.statements[0].kind {
            assert_eq!(e.lib_name, "kernel32.dll");
            assert_eq!(e.functions.len(), 1);
            assert_eq!(e.functions[0].name, "Sleep");
        } else {
            panic!("expected extern block");
        }
    }

    #[test]
    fn test_parse_if_else() {
        let program = parse_source(r#"如果 x > 0 {
            返回 x
        } 否则 {
            返回 0
        }"#).unwrap();
        if let StmtKind::If(i) = &program.statements[0].kind {
            assert!(i.else_body.is_some());
        } else {
            panic!("expected if");
        }
    }
}
