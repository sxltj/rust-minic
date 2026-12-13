use std::collections::hash_map::Entry;

use koopa::ir::builder_traits::{BasicBlockBuilder, LocalInstBuilder, ValueBuilder};
use koopa::ir::{BinaryOp, Function, Program, Type, Value};

use crate::ast::program_ir_builder::ProgramIRBuilder;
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
    pub comp_unit_items: Vec<CompUnitItem>,
}

#[derive(Debug)]
pub enum CompUnitItem {
    FuncDef(FuncDef),
    Decl(Decl),
}

#[derive(Debug)]
pub struct FuncDef {
    pub func_type: FuncType,
    pub ident: String,
    pub func_params: Vec<FuncParam>,
    pub block: Block,
}

#[derive(Debug)]
pub struct FuncParam {
    pub param_type: FuncParamType,
    pub param_name: String,
}

#[derive(Debug, Clone, Copy)]
pub enum FuncParamType {
    Int,
}

#[derive(Debug, Clone, Copy)]
pub enum FuncType {
    Int,
    Void,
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
    VarDecl(Vec<VarDef>),
}

#[derive(Debug)]
pub struct ConstDef {
    pub ident: String,
    pub init_val: Exp,
}

#[derive(Debug)]
pub struct VarDef {
    pub ident: String,
    pub init_val: Option<Exp>,
}

#[derive(Debug)]
pub enum Stmt {
    Return(Option<Exp>),
    Assign(Exp, Exp),
    Block(Block),
    Exp(Option<Exp>),
    If(Exp, Box<Stmt>, Option<Box<Stmt>>),
    While(Exp, Box<Stmt>),
    Break,
    Continue,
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
    FunctionCall {
        ident: String,
        func_args: Vec<Exp>,
    },
}

#[derive(Debug, Clone, Copy)]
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

#[derive(Copy, Clone)]
enum Symbol {
    Const(i32),
    Var(Value),
    Func(Function),
}

impl FuncType {
    fn to_koopa_ir_type(self) -> Type {
        match self {
            FuncType::Int => Type::get_i32(),
            FuncType::Void => Type::get_unit(),
        }
    }
}

impl FuncParamType {
    pub fn to_koopa_ir_type(self) -> Type {
        match self {
            FuncParamType::Int => Type::get_i32(),
        }
    }
}

impl CompUnit {
    pub fn dump(&self) -> Result<Program, CompileError> {
        Type::set_ptr_size(4);
        let mut program = Program::new();
        let mut program_builder = ProgramIRBuilder::from(&mut program);
        program_builder.build(self)?;
        Ok(program)
    }
}

impl BinOp {
    fn to_koopa_ir_binary_op(self) -> BinaryOp {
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

fn user_identifier(id: &str) -> String {
    format!("@{id}")
}

fn temp_identifier(id: &str) -> String {
    format!("%{id}")
}

mod func_ir_builder;
mod program_ir_builder;
