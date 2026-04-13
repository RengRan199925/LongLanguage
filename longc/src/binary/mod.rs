pub mod elf;
pub mod pe;

use crate::codegen::{CodegenResult, Target, TargetOS};

pub fn emit_binary(result: &CodegenResult, target: &Target) -> Result<Vec<u8>, String> {
    match target.os {
        TargetOS::Windows => pe::emit(result, target),
        TargetOS::Linux | TargetOS::Android => elf::emit(result, target),
    }
}
