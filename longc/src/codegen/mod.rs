pub mod x86_64;
pub mod x86;
pub mod arm64;

use crate::ir::Module;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TargetArch {
    X86_64,
    X86,
    Arm64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TargetOS {
    Windows,
    Linux,
    Android,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum OutputType {
    Exe,
    Dll,
    So,
    Lib,
    StaticLib,
    Apk,
}

#[derive(Debug, Clone)]
pub struct Target {
    pub arch: TargetArch,
    pub os: TargetOS,
    pub output: OutputType,
    pub subsystem: Subsystem,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Subsystem {
    Console,
    Windows,
}

impl Target {
    pub fn ptr_size(&self) -> usize {
        match self.arch {
            TargetArch::X86 => 4,
            TargetArch::X86_64 | TargetArch::Arm64 => 8,
        }
    }

    pub fn parse(s: &str) -> Option<Target> {
        let (arch, os) = match s {
            "x86_64-windows" => (TargetArch::X86_64, TargetOS::Windows),
            "x86-windows" => (TargetArch::X86, TargetOS::Windows),
            "x86_64-linux" => (TargetArch::X86_64, TargetOS::Linux),
            "x86-linux" => (TargetArch::X86, TargetOS::Linux),
            "arm64-android" => (TargetArch::Arm64, TargetOS::Android),
            _ => return None,
        };
        Some(Target {
            arch,
            os,
            output: OutputType::Exe,
            subsystem: Subsystem::Console,
        })
    }
}

pub struct CodegenResult {
    pub code: Vec<u8>,
    pub data: Vec<u8>,
    pub relocations: Vec<Relocation>,
    pub exports: Vec<ExportEntry>,
    pub imports: Vec<ImportEntry>,
    pub entry_offset: Option<usize>,
    pub source_map: Vec<(usize, usize)>,
    pub var_locations: Vec<VarLocation>,
}

#[derive(Debug, Clone)]
pub struct VarLocation {
    pub name: String,
    pub func_name: String,
    pub stack_offset: i32,
    pub struct_name: Option<String>,
}

#[derive(Debug, Clone)]
pub struct Relocation {
    pub offset: usize,
    pub kind: RelocKind,
    pub symbol: String,
}

#[derive(Debug, Clone)]
pub enum RelocKind {
    Abs32,
    Abs64,
    Rel32,
    GotPcRel,
}

#[derive(Debug, Clone)]
pub struct ExportEntry {
    pub name: String,
    pub offset: usize,
}

#[derive(Debug, Clone)]
pub struct ImportEntry {
    pub func_name: String,
    pub lib_name: String,
}

pub fn generate(module: &Module, target: &Target) -> Result<CodegenResult, String> {
    match target.arch {
        TargetArch::X86_64 => x86_64::generate(module, target),
        TargetArch::X86 => x86::generate(module, target),
        TargetArch::Arm64 => arm64::generate(module, target),
    }
}
