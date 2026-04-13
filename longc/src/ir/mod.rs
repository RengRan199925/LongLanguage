pub mod builder;

use std::fmt;

#[derive(Debug, Clone)]
pub struct Module {
    pub name: String,
    pub functions: Vec<Function>,
    pub extern_functions: Vec<ExternFunc>,
    pub string_constants: Vec<(usize, String)>,
    pub global_vars: Vec<String>,
    pub struct_debugs: Vec<StructDebugInfo>,
}

#[derive(Debug, Clone)]
pub struct StructDebugInfo {
    pub name: String,
    pub fields: Vec<StructFieldDebug>,
}

#[derive(Debug, Clone)]
pub struct StructFieldDebug {
    pub name: String,
    pub index: u32,
    pub ty_name: String,
}

#[derive(Debug, Clone)]
pub struct ExternFunc {
    pub name: String,
    pub lib: String,
    pub params: Vec<IrType>,
    pub ret: IrType,
    pub calling_convention: Option<String>,
}

#[derive(Debug, Clone)]
pub struct Function {
    pub name: String,
    pub params: Vec<IrType>,
    pub ret: IrType,
    pub blocks: Vec<BasicBlock>,
    pub is_export: bool,
    pub is_entry: bool,
    pub is_coroutine: bool,
    pub source_line: usize,
    pub is_main_file: bool,
    pub var_names: Vec<(String, u32)>,
    pub reg_struct_names: Vec<(u32, String)>,
    next_reg: u32,
}

impl Function {
    pub fn new(name: String, params: Vec<IrType>, ret: IrType) -> Self {
        Function {
            name,
            params,
            ret,
            blocks: vec![BasicBlock::new("entry".into())],
            is_export: false,
            is_entry: false,
            is_coroutine: false,
            source_line: 0,
            is_main_file: false,
            var_names: Vec::new(),
            reg_struct_names: Vec::new(),
            next_reg: 0,
        }
    }

    pub fn alloc_reg(&mut self) -> u32 {
        let r = self.next_reg;
        self.next_reg += 1;
        r
    }

    pub fn current_block_mut(&mut self) -> &mut BasicBlock {
        self.blocks.last_mut().unwrap()
    }

    pub fn add_block(&mut self, name: String) -> usize {
        let idx = self.blocks.len();
        self.blocks.push(BasicBlock::new(name));
        idx
    }
}

#[derive(Debug, Clone)]
pub struct BasicBlock {
    pub label: String,
    pub instructions: Vec<Instruction>,
    pub inst_lines: Vec<usize>,
    pub terminator: Option<Terminator>,
}

impl BasicBlock {
    pub fn new(label: String) -> Self {
        BasicBlock {
            label,
            instructions: Vec::new(),
            inst_lines: Vec::new(),
            terminator: None,
        }
    }
}

#[derive(Debug, Clone)]
pub enum Instruction {
    IConst { dst: u32, value: i64 },
    FConst { dst: u32, value: f64 },
    SConst { dst: u32, idx: usize },
    BConst { dst: u32, value: bool },
    NullConst { dst: u32 },

    IAdd { dst: u32, a: u32, b: u32 },
    ISub { dst: u32, a: u32, b: u32 },
    IMul { dst: u32, a: u32, b: u32 },
    IDiv { dst: u32, a: u32, b: u32 },
    IMod { dst: u32, a: u32, b: u32 },
    INeg { dst: u32, src: u32 },

    FAdd { dst: u32, a: u32, b: u32 },
    FSub { dst: u32, a: u32, b: u32 },
    FMul { dst: u32, a: u32, b: u32 },
    FDiv { dst: u32, a: u32, b: u32 },
    FNeg { dst: u32, src: u32 },

    ICmp { dst: u32, op: CmpOp, a: u32, b: u32 },
    FCmp { dst: u32, op: CmpOp, a: u32, b: u32 },

    BoolAnd { dst: u32, a: u32, b: u32 },
    BoolOr { dst: u32, a: u32, b: u32 },
    BoolNot { dst: u32, src: u32 },

    // Bitwise operations
    IBitAnd { dst: u32, a: u32, b: u32 },
    IBitOr { dst: u32, a: u32, b: u32 },
    IBitXor { dst: u32, a: u32, b: u32 },
    IBitNot { dst: u32, src: u32 },
    IShl { dst: u32, a: u32, b: u32 },
    IShr { dst: u32, a: u32, b: u32 },

    // Type conversion
    I2F { dst: u32, src: u32 },
    F2I { dst: u32, src: u32 },
    I2S { dst: u32, src: u32 },
    S2I { dst: u32, src: u32 },

    Call { dst: Option<u32>, func: String, args: Vec<u32> },
    ExternCall { dst: Option<u32>, func: String, args: Vec<u32> },
    FuncAddr { dst: u32, func: String },
    CallIndirect { dst: Option<u32>, addr: u32, args: Vec<u32> },

    Load { dst: u32, addr: u32 },
    Store { addr: u32, value: u32 },
    StackAlloc { dst: u32, ty: IrType },
    GetField { dst: u32, obj: u32, field_idx: u32 },
    SetField { obj: u32, field_idx: u32, value: u32 },
    GetIndex { dst: u32, arr: u32, idx: u32 },
    SetIndex { arr: u32, idx: u32, value: u32 },

    Move { dst: u32, src: u32 },

    // Coroutine instructions
    CoroSpawn { dst: u32, func: String, args: Vec<u32> },
    CoroYield { value: Option<u32> },
    CoroAwait { dst: u32, coro: u32 },
    CoroResume { dst: u32, coro: u32 },
    ChanCreate { dst: u32, capacity: Option<u32> },
    ChanSend { chan: u32, value: u32 },
    ChanRecv { dst: u32, chan: u32 },
    ChanClose { chan: u32 },

    // Thread instructions
    ThreadCreate { dst: u32, func: String, args: Vec<u32> },
    ThreadJoin { thread: u32 },

    // Error handling
    SetJmp { dst: u32, buf: u32 },
    LongJmp { buf: u32, value: u32 },

    // Array operations
    ArrayNew { dst: u32, size: u32 },
    ArrayPush { arr: u32, value: u32 },
    ArrayLen { dst: u32, arr: u32 },

    // String operations
    StrConcat { dst: u32, a: u32, b: u32 },
    StrLen { dst: u32, s: u32 },

    // Global variable access
    GlobalLoad { dst: u32, name: String },
    GlobalStore { name: String, value: u32 },
}

#[derive(Debug, Clone)]
pub enum Terminator {
    Return(Option<u32>),
    Branch(usize),
    CondBranch { cond: u32, then_bb: usize, else_bb: usize },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum CmpOp {
    Eq,
    Ne,
    Lt,
    Gt,
    Le,
    Ge,
}

#[derive(Debug, Clone, PartialEq)]
pub enum IrType {
    I8, I16, I32, I64,
    U8, U16, U32, U64,
    F32, F64,
    Bool,
    Ptr,
    Void,
    Coroutine,
    Channel,
}

impl fmt::Display for IrType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            IrType::I8 => write!(f, "i8"),
            IrType::I16 => write!(f, "i16"),
            IrType::I32 => write!(f, "i32"),
            IrType::I64 => write!(f, "i64"),
            IrType::U8 => write!(f, "u8"),
            IrType::U16 => write!(f, "u16"),
            IrType::U32 => write!(f, "u32"),
            IrType::U64 => write!(f, "u64"),
            IrType::F32 => write!(f, "f32"),
            IrType::F64 => write!(f, "f64"),
            IrType::Bool => write!(f, "bool"),
            IrType::Ptr => write!(f, "ptr"),
            IrType::Void => write!(f, "void"),
            IrType::Coroutine => write!(f, "coro"),
            IrType::Channel => write!(f, "chan"),
        }
    }
}
