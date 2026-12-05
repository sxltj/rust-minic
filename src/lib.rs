pub mod asm;
pub mod ast;
pub mod err {
    use std::fmt::Display;

    #[derive(Debug)]
    pub enum CompileError {
        DuplicateDefinition(String),
        UndefinedSymbol(String)
    }

    impl Display for CompileError {
        fn fmt(&self, _f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            todo!()
        }
    }
}
