use std::collections::HashMap;
use std::collections::hash_map::Entry;

use koopa::ir::builder_traits::{BasicBlockBuilder, LocalInstBuilder, ValueBuilder};
use koopa::ir::{BasicBlock, BinaryOp, FunctionData, Program, Type, Value};

use crate::ast::Exp::Number;
use crate::err::CompileError;

macro_rules! push_inst {
    ($func:expr, $block:expr, $inst:expr) => {
        $func
            .layout_mut()
            .bb_mut($block)
            .insts_mut()
            .push_key_back($inst)
            .unwrap()
    };
}

macro_rules! push_insts {
    ($func:expr, $block:expr, $($inst:expr),+) => {
        $func.layout_mut().bb_mut($block).insts_mut().extend([$($inst),+])
    };
}

macro_rules! push_bb {
    ($func:expr, $block: expr) => {
        $func.layout_mut().bbs_mut().push_key_back($block).unwrap()
    };
}

macro_rules! new_bb {
    ($func:expr) => {
        $func.dfg_mut().new_bb()
    };
}

macro_rules! new_value {
    ($func:expr) => {
        $func.dfg_mut().new_value()
    };
}

#[derive(Debug)]
pub struct CompUnit {
    pub func_def: FuncDef,
}

#[derive(Debug)]
pub struct FuncDef {
    pub func_type: FuncType,
    pub ident: String,
    pub block: Block,
}

#[derive(Debug)]
pub enum FuncType {
    Int,
}

#[derive(Debug)]
pub struct Block {
    pub items: Vec<BlockItem>,
}

#[derive(Debug)]
pub enum BlockItem {
    Stmt(Stmt),
    Decl(Decl),
}

#[derive(Debug)]
pub enum Decl {
    ConstDecl(Vec<ConstDef>),
}

#[derive(Debug)]
pub struct ConstDef {
    pub ident: String,
    pub init_val: Exp,
}

#[derive(Debug)]
pub enum Stmt {
    Return(Exp),
}

#[derive(Debug)]
pub enum Exp {
    Number(i32),
    Identifier(String),
    Unary {
        operator: UnaryOp,
        operand: Box<Exp>,
    },
    Binary {
        operator: BinOp,
        lhs: Box<Exp>,
        rhs: Box<Exp>,
    },
}

#[derive(Debug)]
pub enum BinOp {
    Plus,
    Minus,
    Mul,
    Div,
    Mod,
    Le,
    Lt,
    Gt,
    Ge,
    And,
    Or,
    Eq,
    Ne,
}

#[derive(Debug)]
pub enum UnaryOp {
    Plus,
    Minus,
    Not,
}

struct FunctionIRBuilder<'a> {
    func: &'a mut FunctionData,
    curr_bb: BasicBlock,
    sym_table: HashMap<String, i32>,
}

impl CompUnit {
    pub fn dump(&self) -> Result<Program, CompileError> {
        let mut program = Program::new();
        let main = program.new_func_def(
            user_identifier(&self.func_def.ident),
            Vec::new(),
            Type::get_i32(),
        );
        let mut ir_builder = FunctionIRBuilder::init(program.func_mut(main));
        ir_builder.build_block(&self.func_def.block)?;
        Ok(program)
    }
}

impl BinOp {
    fn to_koopa_ir_binary_op(&self) -> BinaryOp {
        match self {
            BinOp::Plus => BinaryOp::Add,
            BinOp::Minus => BinaryOp::Sub,
            BinOp::Div => BinaryOp::Div,
            BinOp::Mul => BinaryOp::Mul,
            BinOp::Mod => BinaryOp::Mod,
            BinOp::Lt => BinaryOp::Lt,
            BinOp::Le => BinaryOp::Le,
            BinOp::Gt => BinaryOp::Gt,
            BinOp::Ge => BinaryOp::Ge,
            BinOp::Eq => BinaryOp::Eq,
            BinOp::Ne => BinaryOp::NotEq,
            // BinOp::And & BinOp::Or are not equivalent to their BinaryOp counterparts!
            BinOp::And => BinaryOp::And,
            BinOp::Or => BinaryOp::Or,
        }
    }
}

impl<'a> FunctionIRBuilder<'a> {
    fn init(func: &mut FunctionData) -> FunctionIRBuilder<'_> {
        let entry = new_bb!(func).basic_block(Some(temp_identifier("entry")));
        push_bb!(func, entry);
        FunctionIRBuilder {
            func,
            curr_bb: entry,
            sym_table: HashMap::new(),
        }
    }

    fn build_block(&mut self, block: &Block) -> Result<(), CompileError> {
        for item in &block.items {
            match item {
                BlockItem::Stmt(stmt) => self.build_stmt(stmt)?,
                BlockItem::Decl(decl) => self.build_decl(decl)?,
            }
        }
        Ok(())
    }

    fn build_stmt(&mut self, stmt: &Stmt) -> Result<(), CompileError> {
        match stmt {
            Stmt::Return(exp) => {
                let value = self.build_exp(exp)?;
                let ret = new_value!(self.func).ret(Some(value));
                push_inst!(self.func, self.curr_bb, ret);
            }
        }
        Ok(())
    }

    fn build_decl(&mut self, decl: &Decl) -> Result<(), CompileError> {
        match decl {
            Decl::ConstDecl(const_defs) => {
                for const_def in const_defs {
                    let value = self.eval_const_exp(&const_def.init_val)?;
                    if let Entry::Vacant(entry) = self.sym_table.entry(const_def.ident.clone()) {
                        entry.insert(value);
                    } else {
                        return Err(CompileError::DuplicateDefinition(format!(
                            "Multiple definition of constants: {}",
                            const_def.ident
                        )));
                    }
                }
            }
        }
        Ok(())
    }

    fn eval_const_exp(&self, exp: &Exp) -> Result<i32, CompileError> {
        match exp {
            Number(n) => Ok(*n),
            Exp::Identifier(id) => self.get_symbol(id),
            Exp::Unary { operator, operand } => match operator {
                UnaryOp::Plus => self.eval_const_exp(operand),
                UnaryOp::Minus => self.eval_const_exp(operand).map(|result| -result),
                UnaryOp::Not => self
                    .eval_const_exp(operand)
                    .map(|result| i32::from(result == 0)),
            },
            Exp::Binary { operator, lhs, rhs } => {
                let lhs_val = self.eval_const_exp(lhs)?;
                let rhs_val = self.eval_const_exp(rhs)?;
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
                    BinOp::And => Ok(i32::from(lhs_val != 0 && rhs_val != 0)),
                    BinOp::Or => Ok(i32::from(lhs_val != 0 || rhs_val != 0)),
                    BinOp::Eq => Ok(i32::from(lhs_val == rhs_val)),
                    BinOp::Ne => Ok(i32::from(lhs_val != rhs_val)),
                }
            }
        }
    }

    fn get_symbol(&self, symbol: &str) -> Result<i32, CompileError> {
        self.sym_table
            .get(symbol)
            .ok_or(CompileError::DuplicateDefinition(format!(
                "Multiple definition of constants: {}",
                symbol
            )))
            .copied()
    }

    fn build_exp(&mut self, exp: &Exp) -> Result<Value, CompileError> {
        match exp {
            Exp::Number(n) => Ok(new_value!(self.func).integer(*n)),
            Exp::Identifier(id) => {
                let value = self.get_symbol(id)?;
                Ok(new_value!(self.func).integer(value))
            }
            Exp::Unary { operator, operand } => {
                let operand_val = self.build_exp(operand)?;
                match operator {
                    UnaryOp::Not => {
                        let zero = new_value!(self.func).integer(0);
                        let eq = new_value!(self.func).binary(BinaryOp::Eq, operand_val, zero);
                        push_inst!(self.func, self.curr_bb, eq);
                        Ok(eq)
                    }
                    UnaryOp::Plus => Ok(operand_val),
                    UnaryOp::Minus => {
                        let zero = new_value!(self.func).integer(0);
                        let sub = new_value!(self.func).binary(BinaryOp::Sub, zero, operand_val);
                        push_inst!(self.func, self.curr_bb, sub);
                        Ok(sub)
                    }
                }
            }
            Exp::Binary { operator, lhs, rhs } => {
                let lhs_val = self.build_exp(lhs)?;
                let rhs_val = self.build_exp(rhs)?;
                let zero = new_value!(self.func).integer(0);
                let (lhs, rhs) = match operator {
                    BinOp::Or | BinOp::And => {
                        let lhs_snez = new_value!(self.func).binary(BinaryOp::NotEq, lhs_val, zero);
                        let rhs_snez = new_value!(self.func).binary(BinaryOp::NotEq, rhs_val, zero);
                        push_insts!(self.func, self.curr_bb, lhs_snez, rhs_snez);
                        (lhs_snez, rhs_snez)
                    }
                    _ => (lhs_val, rhs_val),
                };
                let binary_op = operator.to_koopa_ir_binary_op();
                let binary = new_value!(self.func).binary(binary_op, lhs, rhs);
                push_inst!(self.func, self.curr_bb, binary);
                Ok(binary)
            }
            _ => todo!(),
        }
    }
}

fn user_identifier(id: &str) -> String {
    format!("@{id}")
}

fn temp_identifier(id: &str) -> String {
    format!("%{id}")
}
