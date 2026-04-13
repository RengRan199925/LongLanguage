#[derive(Debug, Clone, PartialEq)]
pub enum Type {
    Int8,
    Int16,
    Int32,
    Int64,
    IntPlatform,
    Uint8,
    Uint16,
    Uint32,
    Uint64,
    UintPlatform,
    Float32,
    Float64,
    Bool,
    Char,
    String,
    Void,
    Null,

    Pointer(Option<Box<Type>>),
    Array(Box<Type>),
    Dict(Box<Type>, Box<Type>),

    Function {
        params: Vec<Type>,
        ret: Box<Type>,
    },
    Struct {
        name: String,
        fields: Vec<(String, Type)>,
    },
    Channel(Box<Type>),
    Coroutine(Box<Type>),
    UserDefined(String),
    Unknown,
}

impl Type {
    pub fn size_bytes(&self, ptr_size: usize) -> usize {
        match self {
            Type::Int8 | Type::Uint8 | Type::Bool => 1,
            Type::Int16 | Type::Uint16 => 2,
            Type::Int32 | Type::Uint32 | Type::Float32 => 4,
            Type::Int64 | Type::Uint64 | Type::Float64 => 8,
            Type::IntPlatform | Type::UintPlatform => ptr_size,
            Type::Char => 4,
            Type::Pointer(_) => ptr_size,
            Type::String | Type::Array(_) | Type::Dict(_, _) => ptr_size,
            Type::Void | Type::Null => 0,
            _ => ptr_size,
        }
    }
}
