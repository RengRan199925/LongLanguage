pub mod types;
pub mod scope;

use crate::parser::ast::*;
use types::Type;
use scope::Scope;

pub struct TypeChecker {
    scopes: Vec<Scope>,
    errors: Vec<String>,
}

impl TypeChecker {
    pub fn new() -> Self {
        let mut checker = TypeChecker {
            scopes: Vec::new(),
            errors: Vec::new(),
        };
        checker.push_scope();
        checker.register_builtins();
        checker
    }

    fn register_builtins(&mut self) {
        self.define("输出行".into(), Type::Function {
            params: vec![Type::String],
            ret: Box::new(Type::Void),
        });
        self.define("输出".into(), Type::Function {
            params: vec![Type::String],
            ret: Box::new(Type::Void),
        });
        self.define("转文字".into(), Type::Function {
            params: vec![Type::Int64],
            ret: Box::new(Type::String),
        });
        self.define("消息框".into(), Type::Function {
            params: vec![Type::String, Type::String],
            ret: Box::new(Type::Void),
        });
        self.define("字符串长度".into(), Type::Function {
            params: vec![Type::String],
            ret: Box::new(Type::Int64),
        });
        self.define("字符串包含".into(), Type::Function {
            params: vec![Type::String, Type::String],
            ret: Box::new(Type::Bool),
        });
        self.define("字符串替换".into(), Type::Function {
            params: vec![Type::String, Type::String, Type::String],
            ret: Box::new(Type::String),
        });
        self.define("字符串分割".into(), Type::Function {
            params: vec![Type::String, Type::String],
            ret: Box::new(Type::Array(Box::new(Type::String))),
        });
        self.define("子串".into(), Type::Function {
            params: vec![Type::String, Type::Int64, Type::Int64],
            ret: Box::new(Type::String),
        });
        self.define("数组长度".into(), Type::Function {
            params: vec![Type::Array(Box::new(Type::Unknown))],
            ret: Box::new(Type::Int64),
        });
        self.define("数组添加".into(), Type::Function {
            params: vec![Type::Array(Box::new(Type::Unknown)), Type::Unknown],
            ret: Box::new(Type::Void),
        });
        self.define("__写入指针".into(), Type::Function {
            params: vec![Type::Pointer(None), Type::Int64, Type::Int64],
            ret: Box::new(Type::Void),
        });
        self.define("__读取指针".into(), Type::Function {
            params: vec![Type::Pointer(None), Type::Int64],
            ret: Box::new(Type::Int64),
        });
        self.define("__写入32位".into(), Type::Function {
            params: vec![Type::Pointer(None), Type::Int64, Type::Int64],
            ret: Box::new(Type::Void),
        });
        self.define("__读取32位".into(), Type::Function {
            params: vec![Type::Pointer(None), Type::Int64],
            ret: Box::new(Type::Int64),
        });
        self.define("转整数".into(), Type::Function {
            params: vec![Type::String],
            ret: Box::new(Type::Int64),
        });
        self.define("__转宽字符".into(), Type::Function {
            params: vec![Type::String],
            ret: Box::new(Type::Pointer(None)),
        });
        self.define("创建窗口".into(), Type::Function {
            params: vec![Type::String, Type::Int64, Type::Int64, Type::Pointer(None)],
            ret: Box::new(Type::Pointer(None)),
        });
        self.define("按钮".into(), Type::Function {
            params: vec![Type::Pointer(None), Type::String, Type::Int64, Type::Int64, Type::Int64, Type::Int64, Type::Int64],
            ret: Box::new(Type::Pointer(None)),
        });
        self.define("标签".into(), Type::Function {
            params: vec![Type::Pointer(None), Type::String, Type::Int64, Type::Int64, Type::Int64, Type::Int64],
            ret: Box::new(Type::Pointer(None)),
        });
        self.define("运行".into(), Type::Function {
            params: vec![Type::Pointer(None)],
            ret: Box::new(Type::Void),
        });
        self.define("退出窗口".into(), Type::Function {
            params: vec![],
            ret: Box::new(Type::Void),
        });
        self.define("蜂鸣".into(), Type::Function {
            params: vec![Type::Int64, Type::Int64],
            ret: Box::new(Type::Void),
        });
    }

    pub fn check(&mut self, program: &Program) -> Result<(), Vec<String>> {
        for stmt in &program.statements {
            self.check_statement(stmt);
        }
        if self.errors.is_empty() {
            Ok(())
        } else {
            Err(self.errors.clone())
        }
    }

    fn push_scope(&mut self) {
        self.scopes.push(Scope::new());
    }

    fn pop_scope(&mut self) {
        self.scopes.pop();
    }

    fn define(&mut self, name: String, ty: Type) {
        if let Some(scope) = self.scopes.last_mut() {
            scope.define(name, ty);
        }
    }

    fn lookup(&self, name: &str) -> Option<&Type> {
        for scope in self.scopes.iter().rev() {
            if let Some(ty) = scope.lookup(name) {
                return Some(ty);
            }
        }
        None
    }

    fn check_statement(&mut self, stmt: &Statement) {
        match &stmt.kind {
            StmtKind::Function(f) => self.check_function(f),
            StmtKind::VarDecl(v) => self.check_var_decl(v),
            StmtKind::ConstDecl(c) => self.check_const_decl(c),
            StmtKind::StructDecl(s) => self.check_struct_decl(s),
            StmtKind::ImplBlock(ib) => self.check_impl_block(ib),
            StmtKind::ExternBlock(eb) => self.check_extern_block(eb),
            StmtKind::If(i) => self.check_if(i),
            StmtKind::While(w) => self.check_while(w),
            StmtKind::ForIn(fi) => self.check_for_in(fi),
            StmtKind::Return(expr) => { if let Some(e) = expr { self.infer_expr(e); } }
            StmtKind::Expression(e) => { self.infer_expr(e); }
            StmtKind::Assignment(a) => { self.infer_expr(&a.target); self.infer_expr(&a.value); }
            StmtKind::Block(stmts) => {
                self.push_scope();
                for s in stmts { self.check_statement(s); }
                self.pop_scope();
            }
            StmtKind::Yield(expr) => { if let Some(e) = expr { self.infer_expr(e); } }
            StmtKind::Await(e) => { self.infer_expr(e); }
            StmtKind::Spawn(e) => { self.infer_expr(e); }
            StmtKind::Send(s) => { self.infer_expr(&s.channel); self.infer_expr(&s.value); }
            StmtKind::Receive(r) => {
                let ch_type = self.infer_expr(&r.channel);
                let elem_type = if let Type::Channel(inner) = ch_type { *inner } else { Type::Unknown };
                self.define(r.var_name.clone(), elem_type);
            }
            StmtKind::ThreadSpawn(ts) => {
                let t = self.infer_expr(&ts.expr);
                if let Some(ref name) = ts.var_name { self.define(name.clone(), t); }
            }
            StmtKind::TryCatch(tc) => {
                self.push_scope();
                for s in &tc.try_body { self.check_statement(s); }
                self.pop_scope();
                self.push_scope();
                if let Some(ref var) = tc.catch_var { self.define(var.clone(), Type::Unknown); }
                for s in &tc.catch_body { self.check_statement(s); }
                self.pop_scope();
            }
            StmtKind::Throw(e) => { self.infer_expr(e); }
            StmtKind::Match(m) => {
                self.infer_expr(&m.expr);
                for arm in &m.arms {
                    self.infer_expr(&arm.pattern);
                    self.push_scope();
                    for s in &arm.body { self.check_statement(s); }
                    self.pop_scope();
                }
                if let Some(ref def) = m.default {
                    self.push_scope();
                    for s in def { self.check_statement(s); }
                    self.pop_scope();
                }
            }
            _ => {}
        }
    }

    fn check_function(&mut self, f: &FunctionDecl) {
        let param_types: Vec<Type> = f.params.iter().map(|p| self.resolve_type(&p.type_expr)).collect();
        let ret_type = f.return_type.as_ref().map(|t| self.resolve_type(t)).unwrap_or(Type::Void);
        self.define(f.name.clone(), Type::Function {
            params: param_types.clone(),
            ret: Box::new(ret_type),
        });

        self.push_scope();
        for (i, p) in f.params.iter().enumerate() {
            self.define(p.name.clone(), param_types[i].clone());
        }
        for stmt in &f.body {
            self.check_statement(stmt);
        }
        self.pop_scope();
    }

    fn check_var_decl(&mut self, v: &VarDecl) {
        let ty = if let Some(te) = &v.type_expr {
            self.resolve_type(te)
        } else if let Some(init) = &v.init {
            self.infer_expr(init)
        } else {
            self.errors.push(format!("变量 '{}' 需要类型标注或初始值", v.name));
            Type::Unknown
        };
        self.define(v.name.clone(), ty);
    }

    fn check_const_decl(&mut self, c: &ConstDecl) {
        let ty = if let Some(te) = &c.type_expr {
            self.resolve_type(te)
        } else {
            self.infer_expr(&c.init)
        };
        self.define(c.name.clone(), ty);
    }

    fn check_struct_decl(&mut self, s: &StructDecl) {
        let field_types: Vec<(String, Type)> = s.fields.iter()
            .map(|f| (f.name.clone(), self.resolve_type(&f.type_expr)))
            .collect();
        self.define(s.name.clone(), Type::Struct {
            name: s.name.clone(),
            fields: field_types,
        });
    }

    fn check_impl_block(&mut self, ib: &ImplBlock) {
        for method in &ib.methods {
            self.check_function(method);
        }
    }

    fn check_extern_block(&mut self, eb: &ExternBlock) {
        for func in &eb.functions {
            let param_types: Vec<Type> = func.params.iter().map(|p| self.resolve_type(&p.type_expr)).collect();
            let ret = func.return_type.as_ref().map(|t| self.resolve_type(t)).unwrap_or(Type::Void);
            self.define(func.name.clone(), Type::Function {
                params: param_types,
                ret: Box::new(ret),
            });
        }
    }

    fn check_if(&mut self, i: &IfStmt) {
        self.infer_expr(&i.condition);
        self.push_scope();
        for s in &i.then_body { self.check_statement(s); }
        self.pop_scope();
        if let Some(else_body) = &i.else_body {
            self.push_scope();
            for s in else_body { self.check_statement(s); }
            self.pop_scope();
        }
    }

    fn check_while(&mut self, w: &WhileStmt) {
        self.infer_expr(&w.condition);
        self.push_scope();
        for s in &w.body { self.check_statement(s); }
        self.pop_scope();
    }

    fn check_for_in(&mut self, fi: &ForInStmt) {
        self.infer_expr(&fi.iterable);
        self.push_scope();
        self.define(fi.var_name.clone(), Type::Unknown);
        for s in &fi.body { self.check_statement(s); }
        self.pop_scope();
    }

    fn infer_expr(&mut self, expr: &Expr) -> Type {
        match &expr.kind {
            ExprKind::IntLiteral(_) => Type::Int64,
            ExprKind::FloatLiteral(_) => Type::Float64,
            ExprKind::StringLiteral(_) => Type::String,
            ExprKind::CharLiteral(_) => Type::Char,
            ExprKind::BoolLiteral(_) => Type::Bool,
            ExprKind::NullLiteral => Type::Null,
            ExprKind::Identifier(name) => {
                self.lookup(name).cloned().unwrap_or_else(|| {
                    self.errors.push(format!("未定义的标识符 '{}'", name));
                    Type::Unknown
                })
            }
            ExprKind::BinaryOp { op, left, right } => {
                let lt = self.infer_expr(left);
                let _rt = self.infer_expr(right);
                match op {
                    BinOp::Eq | BinOp::Ne | BinOp::Lt | BinOp::Gt | BinOp::Le | BinOp::Ge
                    | BinOp::And | BinOp::Or => Type::Bool,
                    _ => lt,
                }
            }
            ExprKind::UnaryOp { op, operand } => {
                let t = self.infer_expr(operand);
                match op {
                    UnaryOp::Not => Type::Bool,
                    UnaryOp::Neg => t,
                    UnaryOp::BitNot => t,
                }
            }
            ExprKind::Call { callee, args } => {
                let ct = self.infer_expr(callee);
                for a in args { self.infer_expr(a); }
                if let Type::Function { ret, .. } = ct {
                    *ret
                } else {
                    Type::Unknown
                }
            }
            ExprKind::FieldAccess { object, .. } => {
                self.infer_expr(object);
                Type::Unknown
            }
            ExprKind::Index { object, index } => {
                self.infer_expr(object);
                self.infer_expr(index);
                Type::Unknown
            }
            ExprKind::StructInit { .. } => Type::Unknown,
            ExprKind::ArrayLiteral(elems) => {
                for e in elems { self.infer_expr(e); }
                Type::Unknown
            }
            ExprKind::SelfRef => Type::Unknown,
            ExprKind::Cast { target_type, .. } => self.resolve_type(target_type),
            ExprKind::AwaitExpr(inner) => {
                let t = self.infer_expr(inner);
                if let Type::Coroutine(ret) = t { *ret } else { Type::Unknown }
            }
            ExprKind::SpawnExpr(inner) => {
                let t = self.infer_expr(inner);
                Type::Coroutine(Box::new(t))
            }
            ExprKind::ReceiveExpr(ch) => {
                let t = self.infer_expr(ch);
                if let Type::Channel(inner) = t { *inner } else { Type::Unknown }
            }
            ExprKind::ChannelCreate(type_expr, cap) => {
                if let Some(c) = cap { self.infer_expr(c); }
                let inner = self.resolve_type(type_expr);
                Type::Channel(Box::new(inner))
            }
            ExprKind::Range { start, end, .. } => {
                self.infer_expr(start);
                self.infer_expr(end);
                Type::Array(Box::new(Type::Int64))
            }
            ExprKind::FuncRef(name) => {
                self.lookup(name).cloned().unwrap_or(Type::Pointer(None))
            }
            ExprKind::Lambda { params, body } => {
                let param_types: Vec<Type> = params.iter().map(|p| self.resolve_type(&p.type_expr)).collect();
                self.push_scope();
                for (i, p) in params.iter().enumerate() {
                    self.define(p.name.clone(), param_types[i].clone());
                }
                let mut ret_type = Type::Void;
                for s in body {
                    self.check_statement(s);
                    if let StmtKind::Return(Some(e)) = &s.kind {
                        ret_type = self.infer_expr(e);
                    }
                }
                self.pop_scope();
                Type::Function { params: param_types, ret: Box::new(ret_type) }
            }
        }
    }

    fn resolve_type(&self, te: &TypeExpr) -> Type {
        match &te.kind {
            TypeExprKind::Named(name) => match name.as_str() {
                "整数" => Type::IntPlatform,
                "整数8" => Type::Int8,
                "整数16" => Type::Int16,
                "整数32" => Type::Int32,
                "整数64" => Type::Int64,
                "无符号整数" => Type::UintPlatform,
                "无符号整数8" => Type::Uint8,
                "无符号整数16" => Type::Uint16,
                "无符号整数32" => Type::Uint32,
                "无符号整数64" => Type::Uint64,
                "小数" => Type::Float64,
                "小数32" => Type::Float32,
                "字符串" => Type::String,
                "布尔" => Type::Bool,
                "字符" => Type::Char,
                other => Type::UserDefined(other.to_string()),
            },
            TypeExprKind::Pointer(inner) => Type::Pointer(
                inner.as_ref().map(|t| Box::new(self.resolve_type(t)))
            ),
            TypeExprKind::Array(inner) => Type::Array(Box::new(self.resolve_type(inner))),
            TypeExprKind::Channel(inner) => Type::Channel(Box::new(self.resolve_type(inner))),
            TypeExprKind::Dict(k, v) => Type::Dict(
                Box::new(self.resolve_type(k)),
                Box::new(self.resolve_type(v)),
            ),
            TypeExprKind::Void => Type::Void,
        }
    }
}
