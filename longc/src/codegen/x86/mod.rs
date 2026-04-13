use std::collections::HashMap;
use crate::ir::{Module, Function, Instruction, Terminator, CmpOp};
use super::*;

pub fn generate(module: &Module, target: &Target) -> Result<CodegenResult, String> {
    let mut gen = X86Codegen::new(target);
    gen.compile(module)?;
    Ok(gen.into_result())
}

struct X86Codegen<'a> {
    target: &'a Target,
    code: Vec<u8>,
    data: Vec<u8>,
    exports: Vec<ExportEntry>,
    relocations: Vec<Relocation>,
    entry_offset: Option<usize>,
    func_offsets: HashMap<String, usize>,
    call_patches: Vec<(usize, String)>,
    branch_patches: Vec<(usize, usize, usize)>,
    block_offsets: Vec<Vec<usize>>,
    str_offsets: Vec<usize>,
    newline_offset: usize,
    current_num_regs: u32,
}

impl<'a> X86Codegen<'a> {
    fn new(target: &'a Target) -> Self {
        X86Codegen {
            target, code: Vec::new(), data: Vec::new(),
            exports: Vec::new(), relocations: Vec::new(),
            entry_offset: None, func_offsets: HashMap::new(),
            call_patches: Vec::new(), branch_patches: Vec::new(),
            block_offsets: Vec::new(), str_offsets: Vec::new(),
            newline_offset: 0, current_num_regs: 0,
        }
    }

    fn is_linux(&self) -> bool { self.target.os == TargetOS::Linux }
    fn slot(&self, reg: u32) -> i32 { -((reg as i32 + 1) * 4) }
    fn frame_size(&self) -> i32 {
        let n = self.current_num_regs.max(4) as i32;
        let size = n * 4 + 32;
        (size + 15) & !15
    }

    fn compile(&mut self, module: &Module) -> Result<(), String> {
        for (_idx, s) in &module.string_constants {
            self.str_offsets.push(self.data.len());
            self.data.extend_from_slice(s.as_bytes());
            self.data.push(0);
        }
        self.newline_offset = self.data.len();
        if self.is_linux() { self.data.extend_from_slice(b"\n\0"); }
        else { self.data.extend_from_slice(b"\r\n\0"); }

        for (fi, func) in module.functions.iter().enumerate() {
            let offset = self.code.len();
            self.func_offsets.insert(func.name.clone(), offset);
            if func.is_entry { self.entry_offset = Some(offset); }
            if func.is_export { self.exports.push(ExportEntry { name: func.name.clone(), offset }); }
            self.compile_function(func, fi)?;
        }

        // Builtins
        let itoa_off = self.code.len();
        self.func_offsets.insert("转文字".into(), itoa_off);
        self.emit_builtin_itoa();

        let print_off = self.code.len();
        self.func_offsets.insert("__long_print".into(), print_off);
        self.emit_builtin_print();

        let println_off = self.code.len();
        self.func_offsets.insert("输出行".into(), println_off);
        self.emit_builtin_println();

        let praw_off = self.code.len();
        self.func_offsets.insert("输出".into(), praw_off);
        self.emit_builtin_print_raw();

        // Patch calls
        for (patch_off, name) in &self.call_patches {
            if let Some(&tgt) = self.func_offsets.get(name.as_str()) {
                let rel = tgt as i32 - (*patch_off as i32 + 4);
                self.code[*patch_off..*patch_off + 4].copy_from_slice(&rel.to_le_bytes());
            }
        }
        for &(patch_off, fi, bi) in &self.branch_patches {
            if fi < self.block_offsets.len() && bi < self.block_offsets[fi].len() {
                let tgt = self.block_offsets[fi][bi];
                let rel = tgt as i32 - (patch_off as i32 + 4);
                self.code[patch_off..patch_off + 4].copy_from_slice(&rel.to_le_bytes());
            }
        }
        Ok(())
    }

    fn compile_function(&mut self, func: &Function, fi: usize) -> Result<(), String> {
        self.current_num_regs = func.blocks.iter()
            .flat_map(|b| b.instructions.iter())
            .filter_map(|i| self.max_reg(i))
            .max().map(|m| m + 1).unwrap_or(4);
        let frame = self.frame_size();
        let is_entry = func.is_entry;

        self.e(&[0x55]); // push ebp
        self.e(&[0x89, 0xE5]); // mov ebp, esp
        self.e(&[0x81, 0xEC]); self.e32(frame); // sub esp, frame

        // cdecl: params on stack at [ebp+8], [ebp+12], ...
        for i in 0..func.params.len().min(8) {
            let param_off = 8 + (i as i32) * 4;
            self.e(&[0x8B, 0x85]); self.e32(param_off); // mov eax, [ebp+param_off]
            self.e(&[0x89, 0x85]); self.e32(self.slot(i as u32)); // mov [ebp+slot], eax
        }

        let mut blk_off = vec![0usize; func.blocks.len()];
        for (bi, block) in func.blocks.iter().enumerate() {
            blk_off[bi] = self.code.len();
            for inst in &block.instructions { self.compile_inst(inst, fi); }
            if let Some(term) = &block.terminator { self.compile_term(term, fi, is_entry); }
        }
        while self.block_offsets.len() <= fi { self.block_offsets.push(Vec::new()); }
        self.block_offsets[fi] = blk_off;
        Ok(())
    }

    fn compile_inst(&mut self, inst: &Instruction, fi: usize) {
        match inst {
            Instruction::IConst { dst, value } => {
                self.e(&[0xB8]); self.e32(*value as i32); // mov eax, imm32
                self.e(&[0x89, 0x85]); self.e32(self.slot(*dst));
            }
            Instruction::SConst { dst, idx } => {
                self.e(&[0x8D, 0x05]); // lea eax, [disp32] (absolute for 32-bit)
                let p = self.code.len();
                self.e32(0);
                let soff = self.str_offsets.get(*idx).copied().unwrap_or(0);
                self.relocations.push(Relocation { offset: p, kind: RelocKind::Abs32, symbol: format!("__data_{}", soff) });
                self.e(&[0x89, 0x85]); self.e32(self.slot(*dst));
            }
            Instruction::BConst { dst, value } => {
                let v = if *value { 1i32 } else { 0 };
                self.e(&[0xB8]); self.e32(v);
                self.e(&[0x89, 0x85]); self.e32(self.slot(*dst));
            }
            Instruction::NullConst { dst } => {
                self.e(&[0x31, 0xC0]); // xor eax, eax
                self.e(&[0x89, 0x85]); self.e32(self.slot(*dst));
            }
            Instruction::IAdd { dst, a, b } => {
                self.load_eax(self.slot(*a));
                self.e(&[0x03, 0x85]); self.e32(self.slot(*b)); // add eax, [ebp+slot]
                self.e(&[0x89, 0x85]); self.e32(self.slot(*dst));
            }
            Instruction::ISub { dst, a, b } => {
                self.load_eax(self.slot(*a));
                self.e(&[0x2B, 0x85]); self.e32(self.slot(*b));
                self.e(&[0x89, 0x85]); self.e32(self.slot(*dst));
            }
            Instruction::IMul { dst, a, b } => {
                self.load_eax(self.slot(*a));
                self.e(&[0x0F, 0xAF, 0x85]); self.e32(self.slot(*b));
                self.e(&[0x89, 0x85]); self.e32(self.slot(*dst));
            }
            Instruction::IDiv { dst, a, b } => {
                self.load_eax(self.slot(*a));
                self.e(&[0x99]); // cdq
                self.e(&[0x8B, 0x8D]); self.e32(self.slot(*b)); // mov ecx, [ebp+slot]
                self.e(&[0xF7, 0xF9]); // idiv ecx
                self.e(&[0x89, 0x85]); self.e32(self.slot(*dst));
            }
            Instruction::IMod { dst, a, b } => {
                self.load_eax(self.slot(*a));
                self.e(&[0x99]);
                self.e(&[0x8B, 0x8D]); self.e32(self.slot(*b));
                self.e(&[0xF7, 0xF9]);
                self.e(&[0x89, 0x95]); self.e32(self.slot(*dst)); // mov [slot], edx
            }
            Instruction::INeg { dst, src } => {
                self.load_eax(self.slot(*src));
                self.e(&[0xF7, 0xD8]); // neg eax
                self.e(&[0x89, 0x85]); self.e32(self.slot(*dst));
            }
            Instruction::ICmp { dst, op, a, b } => {
                self.load_eax(self.slot(*a));
                self.e(&[0x3B, 0x85]); self.e32(self.slot(*b)); // cmp eax, [ebp+slot]
                let setcc = match op {
                    CmpOp::Eq => [0x0F, 0x94, 0xC0],
                    CmpOp::Ne => [0x0F, 0x95, 0xC0],
                    CmpOp::Lt => [0x0F, 0x9C, 0xC0],
                    CmpOp::Gt => [0x0F, 0x9F, 0xC0],
                    CmpOp::Le => [0x0F, 0x9E, 0xC0],
                    CmpOp::Ge => [0x0F, 0x9D, 0xC0],
                };
                self.e(&setcc);
                self.e(&[0x0F, 0xB6, 0xC0]); // movzx eax, al
                self.e(&[0x89, 0x85]); self.e32(self.slot(*dst));
            }
            Instruction::BoolAnd { dst, a, b } => {
                self.load_eax(self.slot(*a));
                self.e(&[0x23, 0x85]); self.e32(self.slot(*b));
                self.e(&[0x89, 0x85]); self.e32(self.slot(*dst));
            }
            Instruction::BoolOr { dst, a, b } => {
                self.load_eax(self.slot(*a));
                self.e(&[0x0B, 0x85]); self.e32(self.slot(*b));
                self.e(&[0x89, 0x85]); self.e32(self.slot(*dst));
            }
            Instruction::BoolNot { dst, src } => {
                self.load_eax(self.slot(*src));
                self.e(&[0x83, 0xF0, 0x01]); // xor eax, 1
                self.e(&[0x89, 0x85]); self.e32(self.slot(*dst));
            }
            Instruction::Move { dst, src } => {
                self.load_eax(self.slot(*src));
                self.e(&[0x89, 0x85]); self.e32(self.slot(*dst));
            }
            Instruction::Call { dst, func, args } => {
                // cdecl: push args right-to-left
                for i in (0..args.len()).rev() {
                    self.load_eax(self.slot(args[i]));
                    self.e(&[0x50]); // push eax
                }
                self.e(&[0xE8]);
                let p = self.code.len(); self.e32(0);
                self.call_patches.push((p, func.clone()));
                if args.len() > 0 {
                    let cleanup = (args.len() as i32) * 4;
                    self.e(&[0x81, 0xC4]); self.e32(cleanup); // add esp, N
                }
                if let Some(d) = dst {
                    self.e(&[0x89, 0x85]); self.e32(self.slot(*d));
                }
            }
            _ => {}
        }
    }

    fn compile_term(&mut self, term: &Terminator, fi: usize, is_entry: bool) {
        match term {
            Terminator::Return(val) => {
                if let Some(r) = val { self.load_eax(self.slot(*r)); }
                if is_entry {
                    if self.is_linux() {
                        self.e(&[0x31, 0xDB]); // xor ebx, ebx
                        self.e(&[0xB8, 0x01, 0x00, 0x00, 0x00]); // mov eax, 1 (exit)
                        self.e(&[0xCD, 0x80]); // int 0x80
                    } else {
                        self.e(&[0x31, 0xC0]); // xor eax, eax
                        self.e(&[0x50]); // push 0
                        // Would need to call ExitProcess via IAT for PE32
                        self.e(&[0xC9, 0xC3]); // leave; ret (fallback)
                    }
                } else {
                    self.e(&[0xC9, 0xC3]); // leave; ret
                }
            }
            Terminator::Branch(tgt) => {
                self.e(&[0xE9]);
                let p = self.code.len(); self.e32(0);
                self.branch_patches.push((p, fi, *tgt));
            }
            Terminator::CondBranch { cond, then_bb, else_bb } => {
                self.load_eax(self.slot(*cond));
                self.e(&[0x85, 0xC0]); // test eax, eax
                self.e(&[0x0F, 0x85]);
                let p1 = self.code.len(); self.e32(0);
                self.branch_patches.push((p1, fi, *then_bb));
                self.e(&[0xE9]);
                let p2 = self.code.len(); self.e32(0);
                self.branch_patches.push((p2, fi, *else_bb));
            }
        }
    }

    fn emit_builtin_itoa(&mut self) {
        // Minimal itoa for 32-bit: writes to static buffer in data
        let buf_off = self.data.len();
        self.data.extend_from_slice(&[0u8; 16]);
        self.e(&[0x55, 0x89, 0xE5]);
        self.e(&[0x8B, 0x45, 0x08]); // mov eax, [ebp+8] (first cdecl arg)
        // Store '0' + null at buf end, return pointer to buf start as stub
        self.e(&[0xB8]); // mov eax, buf_addr (absolute reloc)
        let p = self.code.len(); self.e32(0);
        self.relocations.push(Relocation { offset: p, kind: RelocKind::Abs32, symbol: format!("__data_{}", buf_off) });
        self.e(&[0xC6, 0x00, 0x30]); // mov byte [eax], '0'
        self.e(&[0xC6, 0x40, 0x01, 0x00]); // mov byte [eax+1], 0
        self.e(&[0xC9, 0xC3]); // leave; ret
    }

    fn emit_builtin_print(&mut self) {
        // __long_print(ptr, len) — cdecl: [ebp+8]=ptr, [ebp+12]=len
        self.e(&[0x55, 0x89, 0xE5]);
        if self.is_linux() {
            // write(1, buf, len): eax=4, ebx=1, ecx=buf, edx=len, int 0x80
            self.e(&[0xBB, 0x01, 0x00, 0x00, 0x00]); // mov ebx, 1
            self.e(&[0x8B, 0x4D, 0x08]); // mov ecx, [ebp+8]
            self.e(&[0x8B, 0x55, 0x0C]); // mov edx, [ebp+12]
            self.e(&[0xB8, 0x04, 0x00, 0x00, 0x00]); // mov eax, 4
            self.e(&[0xCD, 0x80]);
        }
        self.e(&[0xC9, 0xC3]);
    }

    fn emit_builtin_println(&mut self) {
        // 输出行(str) — cdecl: [ebp+8]=str ptr (null terminated)
        self.e(&[0x55, 0x89, 0xE5]);
        self.e(&[0x83, 0xEC, 0x10]); // sub esp, 16
        // strlen
        self.e(&[0x8B, 0x7D, 0x08]); // mov edi, [ebp+8]
        self.e(&[0x31, 0xC9]); // xor ecx, ecx
        let lp = self.code.len();
        self.e(&[0x80, 0x3C, 0x0F, 0x00]); // cmp byte [edi+ecx], 0
        self.e(&[0x74, 0x03]); // je +3
        self.e(&[0x41]); // inc ecx
        let back = lp as i32 - (self.code.len() as i32 + 2);
        self.e(&[0xEB, back as u8]);
        // push len, push ptr, call __long_print, add esp 8
        self.e(&[0x51]); // push ecx
        self.e(&[0xFF, 0x75, 0x08]); // push [ebp+8]
        self.e(&[0xE8]); let p1 = self.code.len(); self.e32(0);
        self.call_patches.push((p1, "__long_print".into()));
        self.e(&[0x83, 0xC4, 0x08]); // add esp, 8
        // push newline
        let nl_len: i32 = if self.is_linux() { 1 } else { 2 };
        self.e(&[0x6A, nl_len as u8]); // push len
        self.e(&[0xB8]); let p2 = self.code.len(); self.e32(0);
        self.relocations.push(Relocation { offset: p2, kind: RelocKind::Abs32, symbol: format!("__data_{}", self.newline_offset) });
        self.e(&[0x50]); // push eax
        self.e(&[0xE8]); let p3 = self.code.len(); self.e32(0);
        self.call_patches.push((p3, "__long_print".into()));
        self.e(&[0x83, 0xC4, 0x08]);
        self.e(&[0xC9, 0xC3]);
    }

    fn emit_builtin_print_raw(&mut self) {
        self.e(&[0x55, 0x89, 0xE5, 0x83, 0xEC, 0x10]);
        self.e(&[0x8B, 0x7D, 0x08]);
        self.e(&[0x31, 0xC9]);
        let lp = self.code.len();
        self.e(&[0x80, 0x3C, 0x0F, 0x00]);
        self.e(&[0x74, 0x03]);
        self.e(&[0x41]);
        let back = lp as i32 - (self.code.len() as i32 + 2);
        self.e(&[0xEB, back as u8]);
        self.e(&[0x51]);
        self.e(&[0xFF, 0x75, 0x08]);
        self.e(&[0xE8]); let p = self.code.len(); self.e32(0);
        self.call_patches.push((p, "__long_print".into()));
        self.e(&[0x83, 0xC4, 0x08]);
        self.e(&[0xC9, 0xC3]);
    }

    fn e(&mut self, b: &[u8]) { self.code.extend_from_slice(b); }
    fn e32(&mut self, v: i32) { self.code.extend_from_slice(&v.to_le_bytes()); }
    fn load_eax(&mut self, slot: i32) { self.e(&[0x8B, 0x85]); self.e32(slot); }

    fn max_reg(&self, inst: &Instruction) -> Option<u32> {
        match inst {
            Instruction::IConst { dst, .. } | Instruction::SConst { dst, .. }
            | Instruction::BConst { dst, .. } | Instruction::NullConst { dst }
            | Instruction::FConst { dst, .. } => Some(*dst),
            Instruction::IAdd { dst, a, b } | Instruction::ISub { dst, a, b }
            | Instruction::IMul { dst, a, b } | Instruction::IDiv { dst, a, b }
            | Instruction::IMod { dst, a, b } => Some(*dst.max(a).max(b)),
            Instruction::INeg { dst, src } | Instruction::Move { dst, src }
            | Instruction::BoolNot { dst, src } => Some(*dst.max(src)),
            Instruction::ICmp { dst, a, b, .. } | Instruction::BoolAnd { dst, a, b }
            | Instruction::BoolOr { dst, a, b } => Some(*dst.max(a).max(b)),
            Instruction::Call { dst, args, .. } => {
                let m = args.iter().max().copied().unwrap_or(0);
                Some(dst.unwrap_or(0).max(m))
            }
            _ => None,
        }
    }

    fn into_result(self) -> CodegenResult {
        CodegenResult {
            code: self.code, data: self.data, exports: self.exports,
            imports: Vec::new(), relocations: self.relocations,
            entry_offset: self.entry_offset,
            source_map: Vec::new(),
            var_locations: Vec::new(),
        }
    }
}
