use crate::lexer::token::Span;

pub type NodeId = usize;

#[derive(Debug, Clone)]
pub struct Program {
    pub statements: Vec<Statement>,
    pub main_start_index: usize,
}

#[derive(Debug, Clone)]
pub struct Statement {
    pub kind: StmtKind,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub enum StmtKind {
    Function(FunctionDecl),
    VarDecl(VarDecl),
    ConstDecl(ConstDecl),
    StructDecl(StructDecl),
    EnumDecl(EnumDecl),
    ImplBlock(ImplBlock),
    ExternBlock(ExternBlock),
    Import(ImportStmt),
    Module(ModuleStmt),
    Expression(Expr),
    Return(Option<Expr>),
    Break,
    Continue,
    If(IfStmt),
    While(WhileStmt),
    ForIn(ForInStmt),
    Block(Vec<Statement>),
    Assignment(AssignStmt),

    // Coroutine statements
    Yield(Option<Expr>),
    Await(Expr),
    Spawn(Expr),
    Send(SendStmt),
    Receive(ReceiveStmt),
    Select(SelectStmt),

    // Thread
    ThreadSpawn(ThreadSpawnStmt),

    // Error handling
    TryCatch(TryCatchStmt),
    Throw(Expr),

    // Pattern matching
    Match(MatchStmt),
}

#[derive(Debug, Clone)]
pub struct FunctionDecl {
    pub name: String,
    pub params: Vec<Param>,
    pub return_type: Option<TypeExpr>,
    pub body: Vec<Statement>,
    pub is_public: bool,
    pub is_export: bool,
    pub is_coroutine: bool,
}

#[derive(Debug, Clone)]
pub struct Param {
    pub name: String,
    pub type_expr: TypeExpr,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct VarDecl {
    pub name: String,
    pub type_expr: Option<TypeExpr>,
    pub init: Option<Expr>,
}

#[derive(Debug, Clone)]
pub struct ConstDecl {
    pub name: String,
    pub type_expr: Option<TypeExpr>,
    pub init: Expr,
}

#[derive(Debug, Clone)]
pub struct StructDecl {
    pub name: String,
    pub fields: Vec<FieldDecl>,
    pub is_public: bool,
}

#[derive(Debug, Clone)]
pub struct FieldDecl {
    pub name: String,
    pub type_expr: TypeExpr,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct EnumDecl {
    pub name: String,
    pub variants: Vec<EnumVariant>,
}

#[derive(Debug, Clone)]
pub struct EnumVariant {
    pub name: String,
    pub fields: Option<Vec<TypeExpr>>,
}

#[derive(Debug, Clone)]
pub struct ImplBlock {
    pub target: String,
    pub methods: Vec<FunctionDecl>,
}

#[derive(Debug, Clone)]
pub struct ExternBlock {
    pub lib_name: String,
    pub calling_convention: Option<String>,
    pub functions: Vec<ExternFuncDecl>,
}

#[derive(Debug, Clone)]
pub struct ExternFuncDecl {
    pub name: String,
    pub params: Vec<Param>,
    pub return_type: Option<TypeExpr>,
}

#[derive(Debug, Clone)]
pub struct ImportStmt {
    pub path: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct ModuleStmt {
    pub name: String,
}

#[derive(Debug, Clone)]
pub struct IfStmt {
    pub condition: Expr,
    pub then_body: Vec<Statement>,
    pub else_body: Option<Vec<Statement>>,
}

#[derive(Debug, Clone)]
pub struct WhileStmt {
    pub condition: Expr,
    pub body: Vec<Statement>,
}

#[derive(Debug, Clone)]
pub struct ForInStmt {
    pub var_name: String,
    pub iterable: Expr,
    pub body: Vec<Statement>,
}

#[derive(Debug, Clone)]
pub struct AssignStmt {
    pub target: Expr,
    pub op: AssignOp,
    pub value: Expr,
}

#[derive(Debug, Clone, Copy)]
pub enum AssignOp {
    Assign,
    AddAssign,
    SubAssign,
    MulAssign,
    DivAssign,
}

#[derive(Debug, Clone)]
pub struct Expr {
    pub kind: ExprKind,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub enum ExprKind {
    IntLiteral(i64),
    FloatLiteral(f64),
    StringLiteral(String),
    CharLiteral(char),
    BoolLiteral(bool),
    NullLiteral,
    Identifier(String),
    SelfRef,

    BinaryOp {
        op: BinOp,
        left: Box<Expr>,
        right: Box<Expr>,
    },
    UnaryOp {
        op: UnaryOp,
        operand: Box<Expr>,
    },
    Call {
        callee: Box<Expr>,
        args: Vec<Expr>,
    },
    FieldAccess {
        object: Box<Expr>,
        field: String,
    },
    Index {
        object: Box<Expr>,
        index: Box<Expr>,
    },
    StructInit {
        name: String,
        fields: Vec<(String, Expr)>,
    },
    ArrayLiteral(Vec<Expr>),
    Cast {
        expr: Box<Expr>,
        target_type: TypeExpr,
    },

    // Coroutine expressions
    AwaitExpr(Box<Expr>),
    SpawnExpr(Box<Expr>),
    ChannelCreate(Box<TypeExpr>, Option<Box<Expr>>),
    ReceiveExpr(Box<Expr>),

    // Lambda
    Lambda {
        params: Vec<Param>,
        body: Vec<Statement>,
    },

    // Range (0..10)
    Range {
        start: Box<Expr>,
        end: Box<Expr>,
        inclusive: bool,
    },

    // Function reference (&函数名)
    FuncRef(String),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum BinOp {
    Add,
    Sub,
    Mul,
    Div,
    Mod,
    Eq,
    Ne,
    Lt,
    Gt,
    Le,
    Ge,
    And,
    Or,
    BitAnd,
    BitOr,
    BitXor,
    Shl,
    Shr,
}

#[derive(Debug, Clone, Copy)]
pub enum UnaryOp {
    Neg,
    Not,
    BitNot,
}

#[derive(Debug, Clone)]
pub struct TypeExpr {
    pub kind: TypeExprKind,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub enum TypeExprKind {
    Named(String),
    Pointer(Option<Box<TypeExpr>>),
    Array(Box<TypeExpr>),
    Dict(Box<TypeExpr>, Box<TypeExpr>),
    Channel(Box<TypeExpr>),
    Void,
}

// ---- Coroutine AST nodes ----

#[derive(Debug, Clone)]
pub struct SendStmt {
    pub channel: Expr,
    pub value: Expr,
}

#[derive(Debug, Clone)]
pub struct ReceiveStmt {
    pub var_name: String,
    pub channel: Expr,
}

#[derive(Debug, Clone)]
pub struct SelectStmt {
    pub branches: Vec<SelectBranch>,
    pub default: Option<Vec<Statement>>,
}

#[derive(Debug, Clone)]
pub struct SelectBranch {
    pub kind: SelectBranchKind,
    pub body: Vec<Statement>,
}

#[derive(Debug, Clone)]
pub enum SelectBranchKind {
    Receive { var_name: String, channel: Expr },
    Send { channel: Expr, value: Expr },
}

#[derive(Debug, Clone)]
pub struct ThreadSpawnStmt {
    pub var_name: Option<String>,
    pub expr: Expr,
}

#[derive(Debug, Clone)]
pub struct TryCatchStmt {
    pub try_body: Vec<Statement>,
    pub catch_var: Option<String>,
    pub catch_body: Vec<Statement>,
}

#[derive(Debug, Clone)]
pub struct MatchStmt {
    pub expr: Expr,
    pub arms: Vec<MatchArm>,
    pub default: Option<Vec<Statement>>,
}

#[derive(Debug, Clone)]
pub struct MatchArm {
    pub pattern: Expr,
    pub body: Vec<Statement>,
}
