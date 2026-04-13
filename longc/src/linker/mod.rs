use crate::codegen::{CodegenResult, Target};

pub struct Linker {
    pub target: Target,
}

impl Linker {
    pub fn new(target: Target) -> Self {
        Linker { target }
    }

    pub fn link(&self, _codegen: &CodegenResult) -> Result<Vec<u8>, String> {
        Ok(Vec::new())
    }
}
