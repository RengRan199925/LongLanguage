use std::collections::HashMap;
use crate::parser::ast::*;
use super::*;

#[derive(Debug, Clone, PartialEq)]
enum ValType { Int, Float, Str, Bool, Array, Ptr, Void, Unknown }

struct LoopContext {
    cond_bb: usize,
    exit_bb: usize,
}

pub struct IrBuilder {
    module: Module,
    current_func: Option<usize>,
    current_block: usize,
    ptr_size: usize,
    var_scopes: Vec<HashMap<String, u32>>,
    struct_defs: HashMap<String, Vec<(String, IrType)>>,
    loop_stack: Vec<LoopContext>,
    reg_types: HashMap<u32, ValType>,
    global_inits: Vec<Statement>,
    global_names: Vec<String>,
    try_buf_stack: Vec<u32>,
    var_struct_types: HashMap<u32, String>,
    func_ret_types: HashMap<String, String>,
    current_line: usize,
    is_main_file_stmt: bool,
}

impl IrBuilder {
    pub fn new(name: &str, ptr_size: usize) -> Self {
        IrBuilder {
            module: Module {
                name: name.to_string(),
                functions: Vec::new(),
                extern_functions: Vec::new(),
                string_constants: Vec::new(),
                global_vars: Vec::new(),
                struct_debugs: Vec::new(),
            },
            current_func: None,
            current_block: 0,
            ptr_size,
            var_scopes: Vec::new(),
            struct_defs: HashMap::new(),
            loop_stack: Vec::new(),
            reg_types: HashMap::new(),
            global_inits: Vec::new(),
            global_names: Vec::new(),
            try_buf_stack: Vec::new(),
            var_struct_types: HashMap::new(),
            func_ret_types: HashMap::new(),
            current_line: 0,
            is_main_file_stmt: false,
        }
    }

    pub fn build(mut self, program: &Program) -> Module {
        // Pre-scan: build a map of function name → declared return type name
        for stmt in &program.statements {
            if let StmtKind::Function(f) = &stmt.kind {
                if let Some(ref rt) = f.return_type {
                    self.func_ret_types.insert(f.name.clone(), rt.kind.to_string_name());
                }
            }
        }
        let main_start = program.main_start_index;
        for (i, stmt) in program.statements.iter().enumerate() {
            self.is_main_file_stmt = i >= main_start;
            self.build_top_level(stmt);
        }
        self.module
    }

    fn push_scope(&mut self) { self.var_scopes.push(HashMap::new()); }
    fn pop_scope(&mut self) { self.var_scopes.pop(); }

    fn define_var(&mut self, name: &str, reg: u32) {
        if let Some(scope) = self.var_scopes.last_mut() {
            scope.insert(name.to_string(), reg);
        }
        if self.current_func.is_some() {
            self.func().var_names.push((name.to_string(), reg));
            if let Some(struct_name) = self.var_struct_types.get(&reg).cloned() {
                self.func().reg_struct_names.push((reg, struct_name));
            }
        }
    }

    fn lookup_var(&self, name: &str) -> Option<u32> {
        for scope in self.var_scopes.iter().rev() {
            if let Some(&reg) = scope.get(name) { return Some(reg); }
        }
        None
    }

    fn set_type(&mut self, reg: u32, ty: ValType) {
        self.reg_types.insert(reg, ty);
    }

    fn get_type(&self, reg: u32) -> ValType {
        self.reg_types.get(&reg).cloned().unwrap_or(ValType::Unknown)
    }

    fn func(&mut self) -> &mut Function {
        &mut self.module.functions[self.current_func.unwrap()]
    }

    fn emit(&mut self, inst: Instruction) {
        let block = self.current_block;
        let line = self.current_line;
        self.func().blocks[block].instructions.push(inst);
        self.func().blocks[block].inst_lines.push(line);
    }

    fn set_terminator(&mut self, term: Terminator) {
        let block = self.current_block;
        self.func().blocks[block].terminator = Some(term);
    }

    fn alloc_reg(&mut self) -> u32 { self.func().alloc_reg() }

    fn add_string(&mut self, s: &str) -> usize {
        let idx = self.module.string_constants.len();
        self.module.string_constants.push((idx, s.to_string()));
        idx
    }

    fn has_terminator(&self) -> bool {
        let idx = self.current_func.unwrap();
        self.module.functions[idx].blocks[self.current_block].terminator.is_some()
    }

    fn resolve_ir_type(&self, te: &TypeExpr) -> IrType {
        match &te.kind {
            TypeExprKind::Named(name) => match name.as_str() {
                "整数" => if self.ptr_size == 8 { IrType::I64 } else { IrType::I32 },
                "整数8" => IrType::I8, "整数16" => IrType::I16,
                "整数32" => IrType::I32, "整数64" => IrType::I64,
                "无符号整数" => if self.ptr_size == 8 { IrType::U64 } else { IrType::U32 },
                "无符号整数8" => IrType::U8, "无符号整数16" => IrType::U16,
                "无符号整数32" => IrType::U32, "无符号整数64" => IrType::U64,
                "小数" => IrType::F64, "小数32" => IrType::F32,
                "字符串" => IrType::Ptr, "布尔" => IrType::Bool, "指针" => IrType::Ptr,
                _ => IrType::Ptr,
            },
            TypeExprKind::Pointer(_) | TypeExprKind::Array(_) => IrType::Ptr,
            TypeExprKind::Channel(_) => IrType::Channel,
            TypeExprKind::Void => IrType::Void,
            _ => IrType::Ptr,
        }
    }

    fn type_name_to_valtype(&self, name: &str) -> ValType {
        match name {
            "整数" | "整数8" | "整数16" | "整数32" | "整数64"
            | "无符号整数" | "无符号整数8" | "无符号整数16" | "无符号整数32" | "无符号整数64" => ValType::Int,
            "小数" | "小数32" => ValType::Float,
            "字符串" => ValType::Str,
            "布尔" => ValType::Bool,
            _ => ValType::Ptr,
        }
    }

    fn get_struct_field_index(&self, struct_name: &str, field_name: &str) -> u32 {
        if let Some(fields) = self.struct_defs.get(struct_name) {
            for (i, (name, _)) in fields.iter().enumerate() {
                // +1 because StructInit stores field count at index 0
                if name == field_name { return (i as u32) + 1; }
            }
        }
        field_name.as_bytes().iter().fold(0u32, |acc, &b| acc.wrapping_mul(31).wrapping_add(b as u32))
    }

    // ---- Top-level ----

    fn build_top_level(&mut self, stmt: &Statement) {
        match &stmt.kind {
            StmtKind::Function(f) => self.build_function_at(f, stmt.span.line),
            StmtKind::ExternBlock(eb) => self.build_extern_block(eb),
            StmtKind::ImplBlock(ib) => { for m in &ib.methods { self.build_function_at(m, stmt.span.line); } }
            StmtKind::StructDecl(s) => {
                let fields: Vec<(String, IrType)> = s.fields.iter()
                    .map(|f| (f.name.clone(), self.resolve_ir_type(&f.type_expr))).collect();
                self.struct_defs.insert(s.name.clone(), fields);
                self.module.struct_debugs.push(StructDebugInfo {
                    name: s.name.clone(),
                    fields: s.fields.iter().enumerate().map(|(i, f)| StructFieldDebug {
                        name: f.name.clone(),
                        index: (i as u32) + 1,
                        ty_name: f.type_expr.kind.to_string_name(),
                    }).collect(),
                });
            }
            StmtKind::VarDecl(v) => {
                self.global_names.push(v.name.clone());
                if !self.module.global_vars.contains(&v.name) {
                    self.module.global_vars.push(v.name.clone());
                }
                self.global_inits.push(stmt.clone());
            }
            StmtKind::ConstDecl(c) => {
                self.global_names.push(c.name.clone());
                if !self.module.global_vars.contains(&c.name) {
                    self.module.global_vars.push(c.name.clone());
                }
                self.global_inits.push(stmt.clone());
            }
            _ => {}
        }
    }

    fn build_function_at(&mut self, f: &FunctionDecl, line: usize) {
        let params: Vec<IrType> = f.params.iter().map(|p| self.resolve_ir_type(&p.type_expr)).collect();
        let ret = f.return_type.as_ref().map(|t| self.resolve_ir_type(t)).unwrap_or(IrType::Void);
        let mut func = Function::new(f.name.clone(), params, ret);
        func.is_export = f.is_export;
        func.is_entry = f.name == "主函数" || f.name == "窗口入口";
        func.is_coroutine = f.is_coroutine;
        func.source_line = line;
        func.is_main_file = self.is_main_file_stmt;
        let is_entry = func.is_entry;
        let idx = self.module.functions.len();
        self.module.functions.push(func);
        self.current_func = Some(idx);
        self.current_block = 0;
        self.push_scope();
        for (i, p) in f.params.iter().enumerate() {
            let reg = self.alloc_reg();
            self.define_var(&p.name, reg);
            let type_name = p.type_expr.kind.to_string_name();
            let vt = self.type_name_to_valtype(&type_name);
            self.set_type(reg, vt);
            if self.struct_defs.contains_key(&type_name) {
                self.var_struct_types.insert(reg, type_name);
            }
            let _ = i;
        }
        // Global variables: entry function evaluates and stores; others load from global
        let saved_line = self.current_line;
        let mut globals = self.global_inits.clone();
        let global_names = self.global_names.clone();
        // Zero out span lines so global init code doesn't pollute the source map
        for g in &mut globals {
            g.span.line = 0;
        }
        if is_entry {
            for g in &globals {
                self.current_line = 0;
                self.build_statement(g);
                self.current_line = 0;
            }
            // After building the init statements, emit GlobalStore for each global
            for name in &global_names {
                if let Some(reg) = self.lookup_var(name) {
                    self.emit(Instruction::GlobalStore { name: name.clone(), value: reg });
                }
            }
        } else {
            self.current_line = 0;
            for name in &global_names {
                let reg = self.alloc_reg();
                self.emit(Instruction::GlobalLoad { dst: reg, name: name.clone() });
                self.define_var(name, reg);
            }
        }
        self.current_line = saved_line;
        for stmt in &f.body { self.build_statement(stmt); }
        if !self.has_terminator() { self.set_terminator(Terminator::Return(None)); }
        self.pop_scope();
        self.current_func = None;
    }

    fn build_extern_block(&mut self, eb: &ExternBlock) {
        for func in &eb.functions {
            if self.module.extern_functions.iter().any(|f| f.name == func.name) {
                continue;
            }
            let params: Vec<IrType> = func.params.iter().map(|p| self.resolve_ir_type(&p.type_expr)).collect();
            let ret = func.return_type.as_ref().map(|t| self.resolve_ir_type(t)).unwrap_or(IrType::Void);
            self.module.extern_functions.push(ExternFunc {
                name: func.name.clone(), lib: eb.lib_name.clone(), params, ret,
                calling_convention: eb.calling_convention.clone(),
            });
        }
    }

    // ---- Statements ----

    fn build_statement(&mut self, stmt: &Statement) {
        if self.has_terminator() { return; }
        self.current_line = stmt.span.line;
        match &stmt.kind {
            StmtKind::VarDecl(v) => {
                let reg = if let Some(init) = &v.init {
                    let src = self.build_expr(init);
                    // Always copy to a fresh register to avoid aliasing
                    // (e.g., `变量 i = x` must not share x's register)
                    let dst = self.alloc_reg();
                    self.emit(Instruction::Move { dst, src });
                    let vt = self.get_type(src);
                    self.set_type(dst, vt);
                    if let Some(sn) = self.var_struct_types.get(&src).cloned() {
                        self.var_struct_types.insert(dst, sn);
                    }
                    dst
                } else {
                    let r = self.alloc_reg();
                    self.emit(Instruction::NullConst { dst: r });
                    self.set_type(r, ValType::Ptr);
                    r
                };
                if let Some(te) = &v.type_expr {
                    let vt = self.type_name_to_valtype(&te.kind.to_string_name());
                    self.set_type(reg, vt);
                    if let TypeExprKind::Named(tn) = &te.kind {
                        if self.struct_defs.contains_key(tn.as_str()) {
                            self.var_struct_types.insert(reg, tn.clone());
                        }
                    }
                }
                if let Some(sname) = self.var_struct_types.get(&reg).cloned() {
                    self.var_struct_types.insert(reg, sname);
                }
                self.define_var(&v.name, reg);
            }
            StmtKind::ConstDecl(c) => {
                let reg = self.build_expr(&c.init);
                self.define_var(&c.name, reg);
            }
            StmtKind::Return(expr) => {
                let val = expr.as_ref().map(|e| self.build_expr(e));
                self.set_terminator(Terminator::Return(val));
            }
            StmtKind::Expression(e) => { self.build_expr(e); }
            StmtKind::Assignment(a) => self.build_assignment(a),
            StmtKind::If(i) => self.build_if(i),
            StmtKind::While(w) => self.build_while(w),
            StmtKind::ForIn(fi) => self.build_for_in(fi),
            StmtKind::Block(stmts) => {
                self.push_scope();
                for s in stmts { self.build_statement(s); }
                self.pop_scope();
            }
            StmtKind::Break => {
                if let Some(ctx) = self.loop_stack.last() {
                    let exit = ctx.exit_bb;
                    self.set_terminator(Terminator::Branch(exit));
                }
            }
            StmtKind::Continue => {
                if let Some(ctx) = self.loop_stack.last() {
                    let cond = ctx.cond_bb;
                    self.set_terminator(Terminator::Branch(cond));
                }
            }
            StmtKind::Yield(expr) => {
                let val = expr.as_ref().map(|e| self.build_expr(e));
                self.emit(Instruction::CoroYield { value: val });
            }
            StmtKind::Await(expr) => {
                let coro = self.build_expr(expr);
                let dst = self.alloc_reg();
                self.emit(Instruction::CoroAwait { dst, coro });
            }
            StmtKind::Spawn(expr) => { self.build_expr(expr); }
            StmtKind::Send(s) => {
                let chan = self.build_expr(&s.channel);
                let val = self.build_expr(&s.value);
                self.emit(Instruction::ChanSend { chan, value: val });
            }
            StmtKind::Receive(r) => {
                let chan = self.build_expr(&r.channel);
                let dst = self.alloc_reg();
                self.emit(Instruction::ChanRecv { dst, chan });
                self.define_var(&r.var_name, dst);
            }
            StmtKind::ThreadSpawn(ts) => {
                if let ExprKind::Call { callee, args } = &ts.expr.kind {
                    let arg_regs: Vec<u32> = args.iter().map(|a| self.build_expr(a)).collect();
                    let dst = self.alloc_reg();
                    if let ExprKind::Identifier(name) = &callee.kind {
                        self.emit(Instruction::ThreadCreate { dst, func: name.clone(), args: arg_regs });
                    }
                    self.set_type(dst, ValType::Ptr);
                    if let Some(ref vname) = ts.var_name { self.define_var(vname, dst); }
                } else {
                    let call_reg = self.build_expr(&ts.expr);
                    if let Some(ref name) = ts.var_name { self.define_var(name, call_reg); }
                }
            }
            StmtKind::TryCatch(tc) => self.build_try_catch(tc),
            StmtKind::Throw(expr) => {
                let val = self.build_expr(expr);
                if let Some(&buf) = self.try_buf_stack.last() {
                    self.emit(Instruction::LongJmp { buf, value: val });
                }
            }
            StmtKind::Match(m) => self.build_match(m),
            _ => {}
        }
    }

    fn build_assignment(&mut self, a: &AssignStmt) {
        let value_reg = self.build_expr(&a.value);

        let effective_value = match a.op {
            AssignOp::Assign => value_reg,
            _ => {
                let old_val = self.build_expr(&a.target);
                let old_type = self.get_type(old_val);
                let dst = self.alloc_reg();
                let inst = match (&a.op, &old_type) {
                    (AssignOp::AddAssign, ValType::Float) => Instruction::FAdd { dst, a: old_val, b: value_reg },
                    (AssignOp::AddAssign, ValType::Str) => Instruction::StrConcat { dst, a: old_val, b: value_reg },
                    (AssignOp::AddAssign, _) => Instruction::IAdd { dst, a: old_val, b: value_reg },
                    (AssignOp::SubAssign, ValType::Float) => Instruction::FSub { dst, a: old_val, b: value_reg },
                    (AssignOp::SubAssign, _) => Instruction::ISub { dst, a: old_val, b: value_reg },
                    (AssignOp::MulAssign, ValType::Float) => Instruction::FMul { dst, a: old_val, b: value_reg },
                    (AssignOp::MulAssign, _) => Instruction::IMul { dst, a: old_val, b: value_reg },
                    (AssignOp::DivAssign, ValType::Float) => Instruction::FDiv { dst, a: old_val, b: value_reg },
                    (AssignOp::DivAssign, _) => Instruction::IDiv { dst, a: old_val, b: value_reg },
                    _ => Instruction::IAdd { dst, a: old_val, b: value_reg },
                };
                self.emit(inst);
                self.set_type(dst, old_type);
                dst
            }
        };

        match &a.target.kind {
            ExprKind::Identifier(name) => {
                if let Some(old_reg) = self.lookup_var(name) {
                    self.emit(Instruction::Move { dst: old_reg, src: effective_value });
                    let vt = self.get_type(effective_value);
                    self.set_type(old_reg, vt);
                }
            }
            ExprKind::Index { object, index } => {
                let arr = self.build_expr(object);
                let idx = self.build_expr(index);
                self.emit(Instruction::SetIndex { arr, idx, value: effective_value });
            }
            ExprKind::FieldAccess { object, field } if field == "点击" => {
                let obj_id = self.build_expr(object);
                self.emit(Instruction::Call {
                    dst: None,
                    func: "__long_cb_register".into(),
                    args: vec![obj_id, effective_value],
                });
            }
            ExprKind::FieldAccess { object, field } => {
                let obj = self.build_expr(object);
                let struct_name = self.var_struct_types.get(&obj).cloned().unwrap_or_default();
                let field_idx = self.get_struct_field_index(&struct_name, field);
                self.emit(Instruction::SetField { obj, field_idx, value: effective_value });
            }
            _ => {}
        }
    }

    fn build_if(&mut self, i: &IfStmt) {
        let cond = self.build_expr(&i.condition);
        let then_bb = self.func().add_block("then".into());
        let else_bb = self.func().add_block("else".into());
        let merge_bb = self.func().add_block("merge".into());
        self.set_terminator(Terminator::CondBranch {
            cond, then_bb,
            else_bb: if i.else_body.is_some() { else_bb } else { merge_bb },
        });
        self.current_block = then_bb;
        self.push_scope();
        for s in &i.then_body { self.build_statement(s); }
        self.pop_scope();
        if !self.has_terminator() { self.set_terminator(Terminator::Branch(merge_bb)); }
        if let Some(else_body) = &i.else_body {
            self.current_block = else_bb;
            self.push_scope();
            for s in else_body { self.build_statement(s); }
            self.pop_scope();
            if !self.has_terminator() { self.set_terminator(Terminator::Branch(merge_bb)); }
        }
        self.current_block = merge_bb;
    }

    fn build_while(&mut self, w: &WhileStmt) {
        let cond_bb = self.func().add_block("while_cond".into());
        let body_bb = self.func().add_block("while_body".into());
        let exit_bb = self.func().add_block("while_exit".into());
        self.set_terminator(Terminator::Branch(cond_bb));
        self.current_block = cond_bb;
        let cond = self.build_expr(&w.condition);
        self.set_terminator(Terminator::CondBranch { cond, then_bb: body_bb, else_bb: exit_bb });
        self.loop_stack.push(LoopContext { cond_bb, exit_bb });
        self.current_block = body_bb;
        self.push_scope();
        for s in &w.body { self.build_statement(s); }
        self.pop_scope();
        if !self.has_terminator() { self.set_terminator(Terminator::Branch(cond_bb)); }
        self.loop_stack.pop();
        self.current_block = exit_bb;
    }

    fn build_for_in(&mut self, fi: &ForInStmt) {
        let iterable = self.build_expr(&fi.iterable);
        let iter_type = self.get_type(iterable);

        let cond_bb = self.func().add_block("for_cond".into());
        let body_bb = self.func().add_block("for_body".into());
        let inc_bb = self.func().add_block("for_inc".into());
        let exit_bb = self.func().add_block("for_exit".into());

        let idx_reg = self.alloc_reg();
        self.emit(Instruction::IConst { dst: idx_reg, value: 0 });
        self.set_type(idx_reg, ValType::Int);
        self.set_terminator(Terminator::Branch(cond_bb));

        self.current_block = cond_bb;
        let len_reg = self.alloc_reg();

        if iter_type == ValType::Str {
            self.emit(Instruction::StrLen { dst: len_reg, s: iterable });
        } else {
            self.emit(Instruction::ArrayLen { dst: len_reg, arr: iterable });
        }
        self.set_type(len_reg, ValType::Int);

        let cmp_reg = self.alloc_reg();
        self.emit(Instruction::ICmp { dst: cmp_reg, op: CmpOp::Lt, a: idx_reg, b: len_reg });
        self.set_terminator(Terminator::CondBranch { cond: cmp_reg, then_bb: body_bb, else_bb: exit_bb });

        // continue jumps to inc_bb (not cond_bb) to avoid skipping the index increment
        self.loop_stack.push(LoopContext { cond_bb: inc_bb, exit_bb });
        self.current_block = body_bb;
        self.push_scope();

        let elem_reg = self.alloc_reg();
        if iter_type == ValType::Str {
            self.emit(Instruction::Call { dst: Some(elem_reg), func: "__long_str_char_at".into(), args: vec![iterable, idx_reg] });
            self.set_type(elem_reg, ValType::Int);
        } else {
            self.emit(Instruction::GetIndex { dst: elem_reg, arr: iterable, idx: idx_reg });
            self.set_type(elem_reg, ValType::Unknown);
        }
        self.define_var(&fi.var_name, elem_reg);

        for s in &fi.body { self.build_statement(s); }

        self.pop_scope();
        if !self.has_terminator() { self.set_terminator(Terminator::Branch(inc_bb)); }

        // Increment block: idx++, then jump to cond
        self.current_block = inc_bb;
        let one_reg = self.alloc_reg();
        self.emit(Instruction::IConst { dst: one_reg, value: 1 });
        let new_idx = self.alloc_reg();
        self.emit(Instruction::IAdd { dst: new_idx, a: idx_reg, b: one_reg });
        self.emit(Instruction::Move { dst: idx_reg, src: new_idx });
        self.set_terminator(Terminator::Branch(cond_bb));

        self.loop_stack.pop();
        self.current_block = exit_bb;
    }

    fn build_try_catch(&mut self, tc: &TryCatchStmt) {
        let try_bb = self.func().add_block("try".into());
        let catch_bb = self.func().add_block("catch".into());
        let merge_bb = self.func().add_block("try_merge".into());
        let buf_reg = self.alloc_reg();
        self.emit(Instruction::StackAlloc { dst: buf_reg, ty: IrType::Ptr });
        let setjmp_result = self.alloc_reg();
        self.emit(Instruction::SetJmp { dst: setjmp_result, buf: buf_reg });
        self.set_terminator(Terminator::CondBranch { cond: setjmp_result, then_bb: catch_bb, else_bb: try_bb });
        self.current_block = try_bb;
        self.push_scope();
        self.try_buf_stack.push(buf_reg);
        for s in &tc.try_body { self.build_statement(s); }
        self.try_buf_stack.pop();
        self.pop_scope();
        if !self.has_terminator() { self.set_terminator(Terminator::Branch(merge_bb)); }
        self.current_block = catch_bb;
        self.push_scope();
        if let Some(ref var_name) = tc.catch_var { self.define_var(var_name, setjmp_result); }
        for s in &tc.catch_body { self.build_statement(s); }
        self.pop_scope();
        if !self.has_terminator() { self.set_terminator(Terminator::Branch(merge_bb)); }
        self.current_block = merge_bb;
    }

    fn build_match(&mut self, m: &MatchStmt) {
        let val = self.build_expr(&m.expr);
        let merge_bb = self.func().add_block("match_merge".into());
        for (i, arm) in m.arms.iter().enumerate() {
            let arm_bb = self.func().add_block(format!("match_arm_{}", i));
            let next_bb = if i + 1 < m.arms.len() || m.default.is_some() {
                self.func().add_block(format!("match_next_{}", i))
            } else { merge_bb };
            let pattern_val = self.build_expr(&arm.pattern);
            let cmp = self.alloc_reg();
            self.emit(Instruction::ICmp { dst: cmp, op: CmpOp::Eq, a: val, b: pattern_val });
            self.set_terminator(Terminator::CondBranch { cond: cmp, then_bb: arm_bb, else_bb: next_bb });
            self.current_block = arm_bb;
            self.push_scope();
            for s in &arm.body { self.build_statement(s); }
            self.pop_scope();
            if !self.has_terminator() { self.set_terminator(Terminator::Branch(merge_bb)); }
            self.current_block = next_bb;
        }
        if let Some(ref default_body) = m.default {
            self.push_scope();
            for s in default_body { self.build_statement(s); }
            self.pop_scope();
            if !self.has_terminator() { self.set_terminator(Terminator::Branch(merge_bb)); }
        } else if self.current_block != merge_bb {
            if !self.has_terminator() { self.set_terminator(Terminator::Branch(merge_bb)); }
        }
        self.current_block = merge_bb;
    }

    // ---- Short-circuit boolean ----

    fn build_short_circuit(&mut self, op: &BinOp, left: &Expr, right: &Expr) -> u32 {
        let result = self.alloc_reg();
        self.set_type(result, ValType::Bool);
        let a = self.build_expr(left);

        let eval_right_bb = self.func().add_block("sc_right".into());
        let merge_bb = self.func().add_block("sc_merge".into());

        match op {
            BinOp::And => {
                // a && b: if a is false, result = 0 (skip b)
                let false_bb = self.func().add_block("sc_false".into());
                self.set_terminator(Terminator::CondBranch { cond: a, then_bb: eval_right_bb, else_bb: false_bb });
                self.current_block = false_bb;
                self.emit(Instruction::IConst { dst: result, value: 0 });
                self.set_terminator(Terminator::Branch(merge_bb));
                self.current_block = eval_right_bb;
                let b = self.build_expr(right);
                self.emit(Instruction::Move { dst: result, src: b });
                self.set_terminator(Terminator::Branch(merge_bb));
            }
            BinOp::Or => {
                // a || b: if a is true, result = 1 (skip b)
                let true_bb = self.func().add_block("sc_true".into());
                self.set_terminator(Terminator::CondBranch { cond: a, then_bb: true_bb, else_bb: eval_right_bb });
                self.current_block = true_bb;
                self.emit(Instruction::IConst { dst: result, value: 1 });
                self.set_terminator(Terminator::Branch(merge_bb));
                self.current_block = eval_right_bb;
                let b = self.build_expr(right);
                self.emit(Instruction::Move { dst: result, src: b });
                self.set_terminator(Terminator::Branch(merge_bb));
            }
            _ => unreachable!()
        }

        self.current_block = merge_bb;
        result
    }

    // ---- Expressions ----

    fn build_expr(&mut self, expr: &Expr) -> u32 {
        match &expr.kind {
            ExprKind::IntLiteral(v) => {
                let dst = self.alloc_reg();
                self.emit(Instruction::IConst { dst, value: *v });
                self.set_type(dst, ValType::Int);
                dst
            }
            ExprKind::FloatLiteral(v) => {
                let dst = self.alloc_reg();
                self.emit(Instruction::FConst { dst, value: *v });
                self.set_type(dst, ValType::Float);
                dst
            }
            ExprKind::StringLiteral(s) => {
                let idx = self.add_string(s);
                let dst = self.alloc_reg();
                self.emit(Instruction::SConst { dst, idx });
                self.set_type(dst, ValType::Str);
                dst
            }
            ExprKind::BoolLiteral(v) => {
                let dst = self.alloc_reg();
                self.emit(Instruction::BConst { dst, value: *v });
                self.set_type(dst, ValType::Bool);
                dst
            }
            ExprKind::CharLiteral(c) => {
                let dst = self.alloc_reg();
                self.emit(Instruction::IConst { dst, value: *c as i64 });
                self.set_type(dst, ValType::Int);
                dst
            }
            ExprKind::NullLiteral => {
                let dst = self.alloc_reg();
                self.emit(Instruction::NullConst { dst });
                self.set_type(dst, ValType::Ptr);
                dst
            }
            ExprKind::Identifier(name) => {
                if let Some(reg) = self.lookup_var(name) {
                    reg
                } else {
                    let dst = self.alloc_reg();
                    self.emit(Instruction::IConst { dst, value: 0 });
                    self.set_type(dst, ValType::Int);
                    dst
                }
            }
            ExprKind::SelfRef => {
                if let Some(reg) = self.lookup_var("自身") { reg }
                else {
                    let dst = self.alloc_reg();
                    self.emit(Instruction::NullConst { dst });
                    self.set_type(dst, ValType::Ptr);
                    dst
                }
            }
            ExprKind::BinaryOp { op, left, right } => {
                if *op == BinOp::And || *op == BinOp::Or {
                    return self.build_short_circuit(op, left, right);
                }
                let a = self.build_expr(left);
                let b = self.build_expr(right);
                let ta = self.get_type(a);
                let tb = self.get_type(b);
                let dst = self.alloc_reg();

                let is_str = ta == ValType::Str || tb == ValType::Str;
                let is_float = ta == ValType::Float || tb == ValType::Float;

                if is_str && *op == BinOp::Add {
                    // Auto-convert non-string side: Int/Float → I2S, Ptr/Unknown → treat as C string
                    let sa = if ta == ValType::Int || ta == ValType::Float || ta == ValType::Bool {
                        let conv = self.alloc_reg();
                        self.emit(Instruction::I2S { dst: conv, src: a });
                        self.set_type(conv, ValType::Str);
                        conv
                    } else { a };
                    let sb = if tb == ValType::Int || tb == ValType::Float || tb == ValType::Bool {
                        let conv = self.alloc_reg();
                        self.emit(Instruction::I2S { dst: conv, src: b });
                        self.set_type(conv, ValType::Str);
                        conv
                    } else { b };
                    self.emit(Instruction::StrConcat { dst, a: sa, b: sb });
                    self.set_type(dst, ValType::Str);
                } else if is_float {
                    let inst = match op {
                        BinOp::Add => Instruction::FAdd { dst, a, b },
                        BinOp::Sub => Instruction::FSub { dst, a, b },
                        BinOp::Mul => Instruction::FMul { dst, a, b },
                        BinOp::Div => Instruction::FDiv { dst, a, b },
                        BinOp::Eq => Instruction::FCmp { dst, op: CmpOp::Eq, a, b },
                        BinOp::Ne => Instruction::FCmp { dst, op: CmpOp::Ne, a, b },
                        BinOp::Lt => Instruction::FCmp { dst, op: CmpOp::Lt, a, b },
                        BinOp::Gt => Instruction::FCmp { dst, op: CmpOp::Gt, a, b },
                        BinOp::Le => Instruction::FCmp { dst, op: CmpOp::Le, a, b },
                        BinOp::Ge => Instruction::FCmp { dst, op: CmpOp::Ge, a, b },
                        _ => Instruction::FAdd { dst, a, b },
                    };
                    self.emit(inst);
                    self.set_type(dst, if matches!(op, BinOp::Eq|BinOp::Ne|BinOp::Lt|BinOp::Gt|BinOp::Le|BinOp::Ge) { ValType::Bool } else { ValType::Float });
                } else {
                    let inst = match op {
                        BinOp::Add => Instruction::IAdd { dst, a, b },
                        BinOp::Sub => Instruction::ISub { dst, a, b },
                        BinOp::Mul => Instruction::IMul { dst, a, b },
                        BinOp::Div => Instruction::IDiv { dst, a, b },
                        BinOp::Mod => Instruction::IMod { dst, a, b },
                        BinOp::Eq => Instruction::ICmp { dst, op: CmpOp::Eq, a, b },
                        BinOp::Ne => Instruction::ICmp { dst, op: CmpOp::Ne, a, b },
                        BinOp::Lt => Instruction::ICmp { dst, op: CmpOp::Lt, a, b },
                        BinOp::Gt => Instruction::ICmp { dst, op: CmpOp::Gt, a, b },
                        BinOp::Le => Instruction::ICmp { dst, op: CmpOp::Le, a, b },
                        BinOp::Ge => Instruction::ICmp { dst, op: CmpOp::Ge, a, b },
                        BinOp::And => Instruction::BoolAnd { dst, a, b },
                        BinOp::Or => Instruction::BoolOr { dst, a, b },
                        BinOp::BitAnd => Instruction::IBitAnd { dst, a, b },
                        BinOp::BitOr => Instruction::IBitOr { dst, a, b },
                        BinOp::BitXor => Instruction::IBitXor { dst, a, b },
                        BinOp::Shl => Instruction::IShl { dst, a, b },
                        BinOp::Shr => Instruction::IShr { dst, a, b },
                    };
                    self.emit(inst);
                    self.set_type(dst, if matches!(op, BinOp::Eq|BinOp::Ne|BinOp::Lt|BinOp::Gt|BinOp::Le|BinOp::Ge|BinOp::And|BinOp::Or) { ValType::Bool } else { ValType::Int });
                }
                dst
            }
            ExprKind::UnaryOp { op, operand } => {
                let src = self.build_expr(operand);
                let src_type = self.get_type(src);
                let dst = self.alloc_reg();
                match op {
                    UnaryOp::Neg => {
                        if src_type == ValType::Float {
                            self.emit(Instruction::FNeg { dst, src });
                            self.set_type(dst, ValType::Float);
                        } else {
                            self.emit(Instruction::INeg { dst, src });
                            self.set_type(dst, ValType::Int);
                        }
                    }
                    UnaryOp::Not => {
                        self.emit(Instruction::BoolNot { dst, src });
                        self.set_type(dst, ValType::Bool);
                    }
                    UnaryOp::BitNot => {
                        self.emit(Instruction::IBitNot { dst, src });
                        self.set_type(dst, ValType::Int);
                    }
                }
                dst
            }
            ExprKind::Call { callee, args } => {
                let arg_regs: Vec<u32> = args.iter().map(|a| self.build_expr(a)).collect();
                let dst = self.alloc_reg();
                if let ExprKind::Identifier(name) = &callee.kind {
                    let is_extern = self.module.extern_functions.iter().any(|f| f.name == *name);
                    let is_var = self.lookup_var(name).is_some();
                    let is_known_func = self.module.functions.iter().any(|f| f.name == *name);
                    if is_extern {
                        self.emit(Instruction::ExternCall { dst: Some(dst), func: name.clone(), args: arg_regs });
                    } else if is_var && !is_known_func {
                        let addr = self.lookup_var(name).unwrap();
                        self.emit(Instruction::CallIndirect { dst: Some(dst), addr, args: arg_regs });
                    } else {
                        self.emit(Instruction::Call { dst: Some(dst), func: name.clone(), args: arg_regs });
                    }
                    // Infer return type from function declaration + builtin names
                    let ret_type = if let Some(rt_name) = self.func_ret_types.get(name.as_str()) {
                        self.type_name_to_valtype(rt_name)
                    } else {
                        match name.as_str() {
                            "转文字" | "__long_strcat" | "__子串" => ValType::Str,
                            "字符串长度" | "数组长度" | "转整数" => ValType::Int,
                            _ => ValType::Unknown,
                        }
                    };
                    self.set_type(dst, ret_type);
                    // Propagate struct type if return type is a known struct
                    if let Some(rt_name) = self.func_ret_types.get(name.as_str()).cloned() {
                        if self.struct_defs.contains_key(&rt_name) {
                            self.var_struct_types.insert(dst, rt_name);
                        }
                    }
                } else if let ExprKind::FieldAccess { object, field } = &callee.kind {
                    let obj = self.build_expr(object);
                    let mut full_args = vec![obj];
                    full_args.extend(arg_regs);
                    self.emit(Instruction::Call { dst: Some(dst), func: field.clone(), args: full_args });
                    self.set_type(dst, ValType::Unknown);
                } else {
                    // Indirect call through expression (function pointer)
                    let addr = self.build_expr(callee);
                    self.emit(Instruction::CallIndirect { dst: Some(dst), addr, args: arg_regs });
                    self.set_type(dst, ValType::Unknown);
                }
                dst
            }
            ExprKind::FieldAccess { object, field } => {
                let obj = self.build_expr(object);
                let dst = self.alloc_reg();
                let struct_name = self.var_struct_types.get(&obj).cloned().unwrap_or_default();
                let field_idx = self.get_struct_field_index(&struct_name, field);
                self.emit(Instruction::GetField { dst, obj, field_idx });
                self.set_type(dst, ValType::Unknown);
                dst
            }
            ExprKind::Index { object, index } => {
                let obj = self.build_expr(object);
                let idx = self.build_expr(index);
                let dst = self.alloc_reg();
                self.emit(Instruction::GetIndex { dst, arr: obj, idx });
                self.set_type(dst, ValType::Unknown);
                dst
            }
            ExprKind::StructInit { name, fields } => {
                let num_fields = fields.len();
                let size_reg = self.alloc_reg();
                self.emit(Instruction::IConst { dst: size_reg, value: ((num_fields + 1) * 8) as i64 });
                let dst = self.alloc_reg();
                self.emit(Instruction::Call { dst: Some(dst), func: "__long_heap_alloc".into(), args: vec![size_reg] });
                let fc_reg = self.alloc_reg();
                self.emit(Instruction::IConst { dst: fc_reg, value: num_fields as i64 });
                self.emit(Instruction::SetField { obj: dst, field_idx: 0, value: fc_reg });
                for (i, (_, val)) in fields.iter().enumerate() {
                    let val_reg = self.build_expr(val);
                    self.emit(Instruction::SetField { obj: dst, field_idx: (i as u32) + 1, value: val_reg });
                }
                self.set_type(dst, ValType::Ptr);
                self.var_struct_types.insert(dst, name.clone());
                dst
            }
            ExprKind::ArrayLiteral(elems) => {
                let len = elems.len();
                let size_reg = self.alloc_reg();
                self.emit(Instruction::IConst { dst: size_reg, value: ((len + 2) * 8) as i64 });
                let dst = self.alloc_reg();
                self.emit(Instruction::Call { dst: Some(dst), func: "__long_heap_alloc".into(), args: vec![size_reg] });
                let len_reg = self.alloc_reg();
                self.emit(Instruction::IConst { dst: len_reg, value: len as i64 });
                self.emit(Instruction::SetField { obj: dst, field_idx: 0, value: len_reg });
                let cap_reg = self.alloc_reg();
                self.emit(Instruction::IConst { dst: cap_reg, value: len as i64 });
                self.emit(Instruction::SetField { obj: dst, field_idx: 1, value: cap_reg });
                for (i, e) in elems.iter().enumerate() {
                    let val = self.build_expr(e);
                    self.emit(Instruction::SetField { obj: dst, field_idx: (i as u32) + 2, value: val });
                }
                self.set_type(dst, ValType::Array);
                dst
            }
            ExprKind::Range { start, end, inclusive: _ } => {
                // Build range as an array [start, start+1, ..., end-1]
                let s = self.build_expr(start);
                let e = self.build_expr(end);
                // Compute length = end - start
                let len_reg = self.alloc_reg();
                self.emit(Instruction::ISub { dst: len_reg, a: e, b: s });
                // Allocate array: (len + 2) * 8
                let two_reg = self.alloc_reg();
                self.emit(Instruction::IConst { dst: two_reg, value: 2 });
                let total_elems = self.alloc_reg();
                self.emit(Instruction::IAdd { dst: total_elems, a: len_reg, b: two_reg });
                let eight_reg = self.alloc_reg();
                self.emit(Instruction::IConst { dst: eight_reg, value: 8 });
                let size_reg = self.alloc_reg();
                self.emit(Instruction::IMul { dst: size_reg, a: total_elems, b: eight_reg });
                let dst = self.alloc_reg();
                self.emit(Instruction::Call { dst: Some(dst), func: "__long_heap_alloc".into(), args: vec![size_reg] });
                // Set length and capacity
                self.emit(Instruction::SetField { obj: dst, field_idx: 0, value: len_reg });
                self.emit(Instruction::SetField { obj: dst, field_idx: 1, value: len_reg });
                // Fill elements using a loop: we generate IR loop inline
                // For simplicity, just store the range info — the for-in will use ArrayLen + GetIndex
                // Actually, we need to fill it. Use a while-style IR:
                let cond_bb = self.func().add_block("range_cond".into());
                let body_bb = self.func().add_block("range_body".into());
                let exit_bb = self.func().add_block("range_exit".into());
                let idx = self.alloc_reg();
                self.emit(Instruction::IConst { dst: idx, value: 0 });
                self.set_terminator(Terminator::Branch(cond_bb));
                self.current_block = cond_bb;
                let cmp = self.alloc_reg();
                self.emit(Instruction::ICmp { dst: cmp, op: CmpOp::Lt, a: idx, b: len_reg });
                self.set_terminator(Terminator::CondBranch { cond: cmp, then_bb: body_bb, else_bb: exit_bb });
                self.current_block = body_bb;
                // val = start + idx
                let val = self.alloc_reg();
                self.emit(Instruction::IAdd { dst: val, a: s, b: idx });
                // arr[16 + idx*8] = val  → use SetField with field_idx = idx + 2
                // But SetField uses compile-time field_idx. Use SetIndex instead.
                self.emit(Instruction::SetIndex { arr: dst, idx, value: val });
                let one = self.alloc_reg();
                self.emit(Instruction::IConst { dst: one, value: 1 });
                let new_idx = self.alloc_reg();
                self.emit(Instruction::IAdd { dst: new_idx, a: idx, b: one });
                self.emit(Instruction::Move { dst: idx, src: new_idx });
                self.set_terminator(Terminator::Branch(cond_bb));
                self.current_block = exit_bb;
                self.set_type(dst, ValType::Array);
                dst
            }
            ExprKind::Cast { expr, target_type } => {
                let src = self.build_expr(expr);
                let src_type = self.get_type(src);
                let target_name = target_type.kind.to_string_name();
                let target_vt = self.type_name_to_valtype(&target_name);

                if src_type == target_vt { return src; }

                let dst = self.alloc_reg();
                match (&src_type, &target_vt) {
                    (ValType::Int, ValType::Float) => self.emit(Instruction::I2F { dst, src }),
                    (ValType::Float, ValType::Int) => self.emit(Instruction::F2I { dst, src }),
                    (ValType::Int, ValType::Str) => self.emit(Instruction::I2S { dst, src }),
                    (ValType::Str, ValType::Int) => self.emit(Instruction::S2I { dst, src }),
                    _ => self.emit(Instruction::Move { dst, src }),
                }
                self.set_type(dst, target_vt);
                dst
            }
            ExprKind::AwaitExpr(inner) => {
                let coro = self.build_expr(inner);
                let dst = self.alloc_reg();
                self.emit(Instruction::CoroAwait { dst, coro });
                self.set_type(dst, ValType::Unknown);
                dst
            }
            ExprKind::SpawnExpr(inner) => {
                if let ExprKind::Call { callee, args } = &inner.kind {
                    let arg_regs: Vec<u32> = args.iter().map(|a| self.build_expr(a)).collect();
                    let dst = self.alloc_reg();
                    if let ExprKind::Identifier(name) = &callee.kind {
                        self.emit(Instruction::CoroSpawn { dst, func: name.clone(), args: arg_regs });
                    }
                    self.set_type(dst, ValType::Ptr);
                    dst
                } else {
                    let dst = self.alloc_reg();
                    self.emit(Instruction::NullConst { dst });
                    self.set_type(dst, ValType::Ptr);
                    dst
                }
            }
            ExprKind::ReceiveExpr(ch) => {
                let chan = self.build_expr(ch);
                let dst = self.alloc_reg();
                self.emit(Instruction::ChanRecv { dst, chan });
                self.set_type(dst, ValType::Unknown);
                dst
            }
            ExprKind::ChannelCreate(_, capacity) => {
                let cap_reg = capacity.as_ref().map(|c| self.build_expr(c));
                let dst = self.alloc_reg();
                self.emit(Instruction::ChanCreate { dst, capacity: cap_reg });
                self.set_type(dst, ValType::Ptr);
                dst
            }
            ExprKind::Lambda { params, body } => {
                let name = format!("__lambda_{}", self.module.functions.len());
                let param_types: Vec<IrType> = params.iter().map(|p| self.resolve_ir_type(&p.type_expr)).collect();
                let mut func = Function::new(name.clone(), param_types, IrType::Ptr);
                func.is_export = false;
                func.is_entry = false;
                let idx = self.module.functions.len();
                self.module.functions.push(func);
                let saved_func = self.current_func;
                let saved_block = self.current_block;
                self.current_func = Some(idx);
                self.current_block = 0;
                self.push_scope();
                for (i, p) in params.iter().enumerate() {
                    let reg = self.alloc_reg();
                    self.define_var(&p.name, reg);
                    let _ = i;
                }
                for s in body { self.build_statement(s); }
                if !self.has_terminator() { self.set_terminator(Terminator::Return(None)); }
                self.pop_scope();
                self.current_func = saved_func;
                self.current_block = saved_block;
                let dst = self.alloc_reg();
                self.emit(Instruction::FuncAddr { dst, func: name });
                self.set_type(dst, ValType::Ptr);
                dst
            }
            ExprKind::FuncRef(name) => {
                let dst = self.alloc_reg();
                self.emit(Instruction::FuncAddr { dst, func: name.clone() });
                self.set_type(dst, ValType::Ptr);
                dst
            }
        }
    }
}

// Helper to get type name from TypeExprKind
impl TypeExprKind {
    fn to_string_name(&self) -> String {
        match self {
            TypeExprKind::Named(n) => n.clone(),
            TypeExprKind::Pointer(_) => "指针".to_string(),
            TypeExprKind::Array(_) => "数组".to_string(),
            TypeExprKind::Void => "空类型".to_string(),
            _ => "指针".to_string(),
        }
    }
}
