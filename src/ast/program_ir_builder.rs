use std::collections::{
    HashMap,
    hash_map::Entry::{self},
};

use koopa::ir::{
    Program, Type,
    builder::{GlobalInstBuilder, ValueBuilder},
};

use crate::{
    ast::{
        BinOp, CompUnit, CompUnitItem, Decl, Exp, FuncDef, Symbol, UnaryOp, func_ir_builder,
        user_identifier,
    },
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
        self.load_predefined_symbols()?;

        for item in &comp_unit.comp_unit_items {
            match item {
                CompUnitItem::FuncDef(func_def) => self.build_func_def(func_def)?,
                CompUnitItem::Decl(decl) => self.build_global_decl(decl)?,
            }
        }
        Ok(())
    }

    fn build_global_decl(&mut self, decl: &Decl) -> Result<(), CompileError> {
        match decl {
            Decl::ConstDecl(const_defs) => {
                for const_def in const_defs {
                    let value = eval_const_exp(&const_def.init_val, &|id| {
                        self.globals
                            .get(id)
                            .copied()
                            .ok_or(CompileError::UndefinedSymbol(id.to_string()))
                    })?;
                    self.define_global_symbol(&const_def.ident, Symbol::Const(value))?;
                }
            }
            Decl::VarDecl(var_defs) => {
                for var_def in var_defs {
                    let init = if let Some(init_val) = &var_def.init_val {
                        let value = eval_const_exp(init_val, &|id| {
                            self.globals
                                .get(id)
                                .copied()
                                .ok_or(CompileError::UndefinedSymbol(id.to_string()))
                        })?;
                        self.program.new_value().integer(value)
                    } else {
                        self.program.new_value().zero_init(Type::get_i32())
                    };

                    let global = self.program.new_value().global_alloc(init);
                    self.program
                        .set_value_name(global, Some(user_identifier(&var_def.ident)));

                    self.define_global_symbol(&var_def.ident, Symbol::Var(global))?;
                }
            }
        }
        Ok(())
    }

    fn build_func_def(&mut self, func_def: &FuncDef) -> Result<(), CompileError> {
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
        Ok(())
    }

    fn load_predefined_symbols(&mut self) -> Result<(), CompileError> {
        let getint = self
            .program
            .new_func_decl(user_identifier("getint"), vec![], Type::get_i32());
        self.define_global_symbol("getint", Symbol::Func(getint))?;

        let getch = self
            .program
            .new_func_decl(user_identifier("getch"), vec![], Type::get_i32());
        self.define_global_symbol("getch", Symbol::Func(getch))?;

        let getarray = self.program.new_func_decl(
            user_identifier("getarray"),
            vec![Type::get_pointer(Type::get_i32())],
            Type::get_i32(),
        );
        self.define_global_symbol("getarray", Symbol::Func(getarray))?;

        let putint = self.program.new_func_decl(
            user_identifier("putint"),
            vec![Type::get_i32()],
            Type::get_unit(),
        );
        self.define_global_symbol("putint", Symbol::Func(putint))?;

        let putch = self.program.new_func_decl(
            user_identifier("putch"),
            vec![Type::get_i32()],
            Type::get_unit(),
        );
        self.define_global_symbol("putch", Symbol::Func(putch))?;

        let putarray = self.program.new_func_decl(
            user_identifier("putarray"),
            vec![Type::get_i32(), Type::get_pointer(Type::get_i32())],
            Type::get_unit(),
        );
        self.define_global_symbol("putarray", Symbol::Func(putarray))?;

        let starttime =
            self.program
                .new_func_decl(user_identifier("starttime"), vec![], Type::get_unit());
        self.define_global_symbol("starttime", Symbol::Func(starttime))?;

        let stoptime =
            self.program
                .new_func_decl(user_identifier("stoptime"), vec![], Type::get_unit());
        self.define_global_symbol("stoptime", Symbol::Func(stoptime))?;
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

pub(super) fn eval_const_exp(
    exp: &Exp,
    query_id: &impl Fn(&str) -> Result<Symbol, CompileError>,
) -> Result<i32, CompileError> {
    match exp {
        Exp::Number(n) => Ok(*n),
        Exp::Identifier(id) => query_id(id).and_then(|sym| match sym {
            Symbol::Const(n) => Ok(n),
            Symbol::Var(_) => Err(CompileError::AssigningNonConstantToConstant(id.to_string())),
            Symbol::Func(_) => Err(CompileError::AssigningNonConstantToConstant(id.to_string())),
        }),
        Exp::Unary { operator, operand } => match operator {
            UnaryOp::Plus => eval_const_exp(operand, query_id),
            UnaryOp::Minus => eval_const_exp(operand, query_id).map(|result| -result),
            UnaryOp::Not => eval_const_exp(operand, query_id).map(|result| i32::from(result == 0)),
        },
        Exp::Binary { operator, lhs, rhs } => {
            let lhs_val = eval_const_exp(lhs, query_id)?;
            let rhs_val = eval_const_exp(rhs, query_id)?;
            match operator {
                BinOp::Plus => Ok(lhs_val + rhs_val),
                BinOp::Minus => Ok(lhs_val - rhs_val),
                BinOp::Mul => Ok(lhs_val * rhs_val),
                BinOp::Div => Ok(lhs_val / rhs_val),
                BinOp::Mod => Ok(lhs_val % rhs_val),
                BinOp::Le => Ok(i32::from(lhs_val <= rhs_val)),
                BinOp::Lt => Ok(i32::from(lhs_val < rhs_val)),
                BinOp::Gt => Ok(i32::from(lhs_val > rhs_val)),
                BinOp::Ge => Ok(i32::from(lhs_val >= rhs_val)),
                BinOp::Eq => Ok(i32::from(lhs_val == rhs_val)),
                BinOp::Ne => Ok(i32::from(lhs_val != rhs_val)),
                BinOp::And => Ok(i32::from(lhs_val != 0 && rhs_val != 0)),
                BinOp::Or => Ok(i32::from(lhs_val != 0 || rhs_val != 0)),
            }
        }
        func_call @ Exp::FunctionCall { .. } => Err(CompileError::AssigningNonConstantToConstant(
            format!("{:?}", func_call),
        )),
    }
}
