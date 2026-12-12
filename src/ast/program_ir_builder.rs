use std::collections::{HashMap, hash_map::Entry};

use koopa::ir::Program;

use crate::{
    ast::{CompUnit, Symbol, func_ir_builder, user_identifier},
    err::CompileError,
};

pub struct ProgramIRBuilder<'a> {
    program: &'a mut Program,
    globals: HashMap<String, Symbol>,
}

impl<'a> ProgramIRBuilder<'a> {
    pub fn from(program: &'a mut Program) -> Self {
        ProgramIRBuilder {
            program,
            globals: HashMap::new(),
        }
    }

    pub fn build(&mut self, comp_unit: &CompUnit) -> Result<(), CompileError> {
        for func_def in &comp_unit.func_defs {
            let function = self.program.new_func_def(
                user_identifier(&func_def.ident),
                func_def
                    .func_params
                    .iter()
                    .map(|param| param.param_type.to_koopa_ir_type())
                    .collect(),
                func_def.func_type.to_koopa_ir_type(),
            );

            self.define_global_symbol(&func_def.ident, Symbol::Func(function))?;

            let mut ir_builder = func_ir_builder::FunctionIRBuilder::from(
                self.program.func_mut(function),
                &self.globals,
            );
            ir_builder.build(func_def)?;
        }
        Ok(())
    }

    fn define_global_symbol(&mut self, name: &str, symbol: Symbol) -> Result<(), CompileError> {
        if let Entry::Vacant(entry) = self.globals.entry(name.to_string()) {
            entry.insert(symbol);
        } else {
            return Err(CompileError::DuplicateDefinition(name.to_string()));
        }
        Ok(())
    }
}
