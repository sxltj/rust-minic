use std::collections::hash_map::Entry;

use koopa::ir::builder_traits::{BasicBlockBuilder, LocalInstBuilder, ValueBuilder};
use koopa::ir::{BinaryOp, Program, Type};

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
    Return(Exp),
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

impl CompUnit {
    pub fn dump(&self) -> Result<Program, CompileError> {
        let mut program = Program::new();
        let main = program.new_func_def(
            user_identifier(&self.func_def.ident),
            Vec::new(),
            Type::get_i32(),
        );
        let mut ir_builder = ir_builder::FunctionIRBuilder::from(program.func_mut(main));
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

fn user_identifier(id: &str) -> String {
    format!("@{id}")
}

fn temp_identifier(id: &str) -> String {
    format!("%{id}")
}

mod ir_builder;