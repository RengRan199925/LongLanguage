use std::collections::HashMap;
use super::types::Type;

#[derive(Debug)]
pub struct Scope {
    symbols: HashMap<String, Type>,
}

impl Scope {
    pub fn new() -> Self {
        Scope { symbols: HashMap::new() }
    }

    pub fn define(&mut self, name: String, ty: Type) {
        self.symbols.insert(name, ty);
    }

    pub fn lookup(&self, name: &str) -> Option<&Type> {
        self.symbols.get(name)
    }
}
