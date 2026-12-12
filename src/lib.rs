pub mod asm;
pub mod ast;
pub mod err {
    use std::fmt::Display;

    #[derive(Debug)]
    pub enum CompileError {
        DuplicateDefinition(String),
        UndefinedSymbol(String),
        AssigningNonConstantToConstant(String),
        AssigningToNonLVal(String),
        BreakOrContinueOutsideLoop,
        FunctionUsedAsValue(String),
        CallingANonFunction(String),
    }

    impl Display for CompileError {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            match self {
                CompileError::DuplicateDefinition(sym) => write!(f, "Duplicate definition: {sym}"),
                CompileError::UndefinedSymbol(sym) => write!(f, "Undefined symbol: {sym}"),
                CompileError::AssigningNonConstantToConstant(sym) => {
                    write!(f, "Assigning non-constant value to constant: {sym}")
                }
                CompileError::AssigningToNonLVal(sym) => {
                    write!(f, "Assigning to a non-lval: {sym}")
                }
                CompileError::BreakOrContinueOutsideLoop => {
                    writeln!(f, "Invalid break or continue: not inside a loop")
                }
                CompileError::FunctionUsedAsValue(sym) => {
                    writeln!(f, "Function used as a value: {sym}")
                }
                CompileError::CallingANonFunction(sym) => {
                    writeln!(f, "Calling a non-function: {sym}")
                }
            }
        }
    }
}
