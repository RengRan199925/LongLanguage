pub mod error;
pub mod lexer;
pub mod parser;
pub mod semantic;
pub mod ir;
pub mod codegen;
pub mod binary;
pub mod ffi;
pub mod linker;
pub mod runtime;
pub mod project;
pub mod resolver;

use lexer::Lexer;
use parser::Parser;
use semantic::TypeChecker;
use ir::builder::IrBuilder;
use codegen::Target;
use resolver::ModuleResolver;
use std::path::Path;

pub struct Compiler {
    target: Target,
}

impl Compiler {
    pub fn new(target: Target) -> Self {
        Compiler { target }
    }

    pub fn compile_file(&self, filepath: &str) -> Result<Vec<u8>, String> {
        let source = std::fs::read_to_string(filepath)
            .map_err(|e| format!("无法读取文件 '{}': {}", filepath, e))?;

        let path = Path::new(filepath);
        let source_dir = path.parent().unwrap_or(Path::new("."));

        let mut resolver = ModuleResolver::new(source_dir);
        let program = resolver.resolve_and_merge(&source, path)?;

        self.compile_program(&program, filepath)
    }

    pub fn compile_source(&self, source: &str, filename: &str) -> Result<Vec<u8>, String> {
        let path = Path::new(filename);
        let source_dir = path.parent().unwrap_or(Path::new("."));

        let mut resolver = ModuleResolver::new(source_dir);
        let program = resolver.resolve_and_merge(source, path)?;

        self.compile_program(&program, filename)
    }

    /// Compile with debug info (source map + variable locations)
    pub fn compile_source_debug(
        &self,
        source: &str,
        filename: &str,
    ) -> Result<
        (
            Vec<u8>,
            Vec<(usize, usize)>,
            Vec<(String, String, i32, Option<String>, Vec<(String, u32, String)>)>,
        ),
        String,
    > {
        let path = Path::new(filename);
        let source_dir = path.parent().unwrap_or(Path::new("."));
        let mut resolver = ModuleResolver::new(source_dir);
        let program = resolver.resolve_and_merge(source, path)?;

        let mut checker = TypeChecker::new();
        if let Err(errors) = checker.check(&program) {
            eprintln!("[类型警告] {}", errors.join("\n"));
        }
        let builder = IrBuilder::new(filename, self.target.ptr_size());
        let module = builder.build(&program);
        let codegen_result = codegen::generate(&module, &self.target)?;
        let source_map = codegen_result.source_map.clone();
        let struct_map: std::collections::HashMap<String, Vec<(String, u32, String)>> = module
            .struct_debugs
            .iter()
            .map(|sd| {
                (
                    sd.name.clone(),
                    sd.fields
                        .iter()
                        .map(|f| (f.name.clone(), f.index, f.ty_name.clone()))
                        .collect(),
                )
            })
            .collect();
        let var_locs: Vec<(String, String, i32, Option<String>, Vec<(String, u32, String)>)> =
            codegen_result
                .var_locations
                .iter()
                .map(|v| {
                    let fields = v
                        .struct_name
                        .as_ref()
                        .and_then(|name| struct_map.get(name))
                        .cloned()
                        .unwrap_or_default();
                    (
                        v.name.clone(),
                        v.func_name.clone(),
                        v.stack_offset,
                        v.struct_name.clone(),
                        fields,
                    )
                })
            .collect();
        let binary_data = binary::emit_binary(&codegen_result, &self.target)?;
        Ok((binary_data, source_map, var_locs))
    }

    fn compile_program(&self, program: &parser::ast::Program, filename: &str) -> Result<Vec<u8>, String> {
        let mut checker = TypeChecker::new();
        if let Err(errors) = checker.check(program) {
            let msg = errors.join("\n");
            eprintln!("[类型警告] {}", msg);
        }

        let builder = IrBuilder::new(filename, self.target.ptr_size());
        let module = builder.build(program);

        let codegen_result = codegen::generate(&module, &self.target)?;
        let binary_data = binary::emit_binary(&codegen_result, &self.target)?;

        Ok(binary_data)
    }
}
