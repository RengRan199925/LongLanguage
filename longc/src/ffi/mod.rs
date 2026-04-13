use crate::parser::ast::ExternBlock;
use crate::codegen::ImportEntry;

pub struct FfiResolver {
    pub imports: Vec<ImportEntry>,
}

impl FfiResolver {
    pub fn new() -> Self {
        FfiResolver { imports: Vec::new() }
    }

    pub fn resolve(&mut self, extern_block: &ExternBlock) {
        for func in &extern_block.functions {
            self.imports.push(ImportEntry {
                func_name: func.name.clone(),
                lib_name: extern_block.lib_name.clone(),
            });
        }
    }

    pub fn normalize_lib_name(name: &str, is_windows: bool) -> String {
        if name.contains('.') {
            return name.to_string();
        }
        if is_windows {
            format!("{}.dll", name)
        } else {
            format!("lib{}.so", name)
        }
    }
}
