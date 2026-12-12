use std::collections::HashMap;

use crate::err::CompileError::DuplicateDefinition;

use super::*;
use koopa::ir::{BasicBlock, FunctionData, Value};

#[derive(Copy, Clone)]
struct LoopTarget {
    loop_entry: BasicBlock,
    loop_end: BasicBlock,
}

pub struct FunctionIRBuilder<'a> {
    func: &'a mut FunctionData,
    globals: &'a HashMap<String, Symbol>,
    // curr_bb: Some(_) if the next instruction can be inserted, None if the current block terminated.
    curr_bb: Option<BasicBlock>,
    sym_tables: Vec<HashMap<String, Symbol>>,
    scope_id: i32,
    block_id: i32,
    loop_stack: Vec<LoopTarget>,
}

impl<'a> FunctionIRBuilder<'a> {
    pub fn from(func: &'a mut FunctionData, globals: &'a HashMap<String, Symbol>) -> Self {
        FunctionIRBuilder {
            func,
            globals,
            curr_bb: None,
            sym_tables: vec![HashMap::new()],
            scope_id: 1,
            block_id: 1,
            loop_stack: Vec::new(),
        }
    }

    pub fn build(&mut self, func_def: &FuncDef) -> Result<(), CompileError> {
        let entry = new_bb!(self.func).basic_block(Some(temp_identifier("entry")));
        push_bb!(self.func, entry);
        self.curr_bb = Some(entry);

        self.load_func_args(&func_def.func_params)?;
        self.build_block(&func_def.block)?;

        // If the last statement in func_def.block is not return, then self.curr_bb is not None
        if !self.curr_bb.is_none() {
            self.build_stmt_return(&None)?;
        }

        Ok(())
    }

    fn load_func_args(&mut self, func_params: &[FuncParam]) -> Result<(), CompileError> {
        for (i, func_param) in func_params.iter().enumerate() {
            let alloc = new_value!(self.func).alloc(func_param.param_type.to_koopa_ir_type());
            self.define_symbol(func_param.param_name.to_string(), Symbol::Var(alloc))?;
            let mangled_id = self.mangle_tmp_identifier(&func_param.param_name);
            self.func.dfg_mut().set_value_name(alloc, Some(mangled_id));
            let param_value = self.func.params()[i];
            let store = new_value!(self.func).store(param_value, alloc);
            push_insts!(self.func, self.curr_bb.unwrap(), alloc, store);
        }
        Ok(())
    }

    fn build_block(&mut self, block: &Block) -> Result<(), CompileError> {
        for item in &block.items {
            // We leave these dead blocks intact for now
            // Further CFG analysis can be done
            if self.curr_bb.is_none() {
                let dead_block = self.push_basic_block("dead_block_entry");
                self.curr_bb = Some(dead_block);
            }

            match item {
                BlockItem::Stmt(stmt) => self.build_stmt(stmt)?,
                BlockItem::Decl(decl) => self.build_decl(decl)?,
            }
        }

        Ok(())
    }

    fn build_stmt_return(&mut self, exp: &Option<Exp>) -> Result<(), CompileError> {
        let value = exp.as_ref().map(|exp| self.build_exp(exp)).transpose()?;
        let ret = new_value!(self.func).ret(value);
        push_inst!(self.func, self.curr_bb.take().unwrap(), ret);
        Ok(())
    }

    fn build_stmt(&mut self, stmt: &Stmt) -> Result<(), CompileError> {
        match stmt {
            Stmt::Return(exp) => self.build_stmt_return(exp)?,
            Stmt::Assign(lval, exp) => self.build_assign_stmt(lval, exp, stmt)?,
            Stmt::Block(block) => {
                self.push_scope();
                self.build_block(block)?;
                self.pop_scope();
            }
            Stmt::Exp(Some(exp)) => self.build_exp(exp).map(|_| ())?, // Intentionally ignoring the return value
            Stmt::Exp(None) => {}
            Stmt::If(pred, conseq, alt) => self.build_if_stmt(pred, conseq, alt)?,
            Stmt::While(pred, body) => self.build_while_stmt(pred, body)?,
            Stmt::Break => self.build_break_stmt()?,
            Stmt::Continue => self.build_continue_stmt()?,
        }
        Ok(())
    }

    fn build_break_stmt(&mut self) -> Result<(), CompileError> {
        let LoopTarget { loop_end, .. } = self
            .loop_stack
            .last()
            .ok_or(CompileError::BreakOrContinueOutsideLoop)?;
        self.push_jump(*loop_end);
        self.curr_bb = None;

        Ok(())
    }

    fn build_continue_stmt(&mut self) -> Result<(), CompileError> {
        let LoopTarget { loop_entry, .. } = self
            .loop_stack
            .last()
            .ok_or(CompileError::BreakOrContinueOutsideLoop)?;

        self.push_jump(*loop_entry);
        self.curr_bb = None;

        Ok(())
    }

    fn build_while_stmt(&mut self, pred: &Exp, body: &Stmt) -> Result<(), CompileError> {
        let loop_entry = self.push_basic_block("loop_entry");
        let loop_body = self.push_basic_block("loop_body");
        let loop_end = self.push_basic_block("loop_end");
        let jump_to_end = new_value!(self.func).jump(loop_entry);
        push_inst!(self.func, self.curr_bb.unwrap(), jump_to_end);

        self.curr_bb = Some(loop_entry);
        let loop_cond = self.build_exp(pred)?;
        let branch = new_value!(self.func).branch(loop_cond, loop_body, loop_end);
        push_inst!(self.func, self.curr_bb.unwrap(), branch);

        self.loop_stack.push(LoopTarget {
            loop_entry,
            loop_end,
        });
        self.curr_bb = Some(loop_body);
        self.build_stmt(body)?;
        self.push_jump(loop_entry);

        self.curr_bb = Some(loop_end);
        self.loop_stack.pop();

        Ok(())
    }

    fn build_assign_stmt(
        &mut self,
        lval: &Exp,
        exp: &Exp,
        stmt: &Stmt,
    ) -> Result<(), CompileError> {
        if let Exp::Identifier(id) = lval {
            let var = self.get_symbol(id).and_then(|sym| match sym {
                Symbol::Const(_) | Symbol::Func(_) => {
                    Err(CompileError::AssigningToNonLVal(id.to_string()))
                }
                Symbol::Var(value) => Ok(*value),
            })?;
            let val = self.build_exp(exp)?;
            let store = new_value!(self.func).store(val, var);
            push_inst!(self.func, self.curr_bb.unwrap(), store);
        } else {
            return Err(CompileError::AssigningToNonLVal(format!("{:?}", stmt)));
        }
        Ok(())
    }

    fn build_if_stmt(
        &mut self,
        pred: &Exp,
        conseq: &Stmt,
        alt: &Option<Box<Stmt>>,
    ) -> Result<(), CompileError> {
        let pred_value = self.build_exp(pred)?;
        let then_block = self.push_basic_block("then");
        let else_block = alt.as_ref().map(|_| self.push_basic_block("else"));
        let end_block = self.push_basic_block("if_end");
        let branch =
            new_value!(self.func).branch(pred_value, then_block, else_block.unwrap_or(end_block));
        push_inst!(self.func, self.curr_bb.unwrap(), branch);

        self.curr_bb = Some(then_block);
        self.build_stmt(conseq)?;
        self.push_jump(end_block);

        if let Some(alt_stmt) = alt {
            self.curr_bb = else_block;
            self.build_stmt(alt_stmt)?;
            self.push_jump(end_block);
        }

        self.curr_bb = Some(end_block);
        Ok(())
    }

    fn push_jump(&mut self, target: BasicBlock) {
        if let Some(curr_bb) = self.curr_bb {
            let jump = new_value!(self.func).jump(target);
            push_inst!(self.func, curr_bb, jump);
        }
    }

    fn push_basic_block(&mut self, name: &str) -> BasicBlock {
        let block_name = self.mangle_block(name);
        let block = new_bb!(self.func).basic_block(Some(block_name));
        push_bb!(self.func, block);
        self.block_id += 1;
        block
    }

    fn build_decl(&mut self, decl: &Decl) -> Result<(), CompileError> {
        match decl {
            Decl::ConstDecl(const_defs) => {
                for const_def in const_defs {
                    let value = self.eval_const_exp(&const_def.init_val)?;
                    self.define_symbol(const_def.ident.clone(), Symbol::Const(value))?;
                }
            }
            Decl::VarDecl(var_defs) => {
                for var_def in var_defs {
                    if self.scope_contains_symbol(&var_def.ident) {
                        return Err(DuplicateDefinition(var_def.ident.to_string()));
                    }

                    let alloc = new_value!(self.func).alloc(Type::get_i32());
                    self.sym_tables
                        .last_mut()
                        .unwrap()
                        .insert(var_def.ident.clone(), Symbol::Var(alloc));
                    let mangled_id = self.mangle_user_identifier(&var_def.ident);
                    self.func.dfg_mut().set_value_name(alloc, Some(mangled_id));
                    push_inst!(self.func, self.curr_bb.unwrap(), alloc);
                    if let Some(init_val_exp) = &var_def.init_val {
                        let init_val = self.build_exp(init_val_exp)?;
                        let store = new_value!(self.func).store(init_val, alloc);
                        push_inst!(self.func, self.curr_bb.unwrap(), store);
                    }
                }
            }
        }
        Ok(())
    }

    fn eval_const_exp(&self, exp: &Exp) -> Result<i32, CompileError> {
        match exp {
            Exp::Number(n) => Ok(*n),
            Exp::Identifier(id) => self.get_symbol(id).and_then(|sym| match sym {
                Symbol::Const(n) => Ok(*n),
                Symbol::Var(_) => Err(CompileError::AssigningNonConstantToConstant(id.to_string())),
                Symbol::Func(_) => {
                    Err(CompileError::AssigningNonConstantToConstant(id.to_string()))
                }
            }),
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
                    BinOp::Eq => Ok(i32::from(lhs_val == rhs_val)),
                    BinOp::Ne => Ok(i32::from(lhs_val != rhs_val)),
                    BinOp::And => Ok(i32::from(lhs_val != 0 && rhs_val != 0)),
                    BinOp::Or => Ok(i32::from(lhs_val != 0 || rhs_val != 0)),
                }
            }
            func_call @ Exp::FunctionCall { .. } => Err(
                CompileError::AssigningNonConstantToConstant(format!("{:?}", func_call)),
            ),
        }
    }

    fn get_symbol(&self, symbol: &str) -> Result<&Symbol, CompileError> {
        self.sym_tables
            .iter()
            .rev()
            .find_map(|table| table.get(symbol))
            .or_else(|| self.globals.get(symbol))
            .ok_or_else(|| CompileError::UndefinedSymbol(symbol.to_string()))
    }

    fn scope_contains_symbol(&self, symbol: &str) -> bool {
        self.sym_tables.last().unwrap().contains_key(symbol)
    }

    fn push_scope(&mut self) {
        self.sym_tables.push(HashMap::new());
        self.scope_id += 1;
    }

    fn pop_scope(&mut self) {
        self.sym_tables.pop();
    }

    fn mangle_user_identifier(&self, id: &str) -> String {
        format!("@{}_{}", id, self.scope_id)
    }

    fn mangle_tmp_identifier(&self, id: &str) -> String {
        format!("%{}_{}", id, self.scope_id)
    }

    fn mangle_block(&self, id: &str) -> String {
        format!("%{}_{}", id, self.block_id)
    }

    fn define_symbol(&mut self, name: String, symbol: Symbol) -> Result<(), CompileError> {
        if let Entry::Vacant(entry) = self.sym_tables.last_mut().unwrap().entry(name.to_string()) {
            entry.insert(symbol);
        } else {
            return Err(CompileError::DuplicateDefinition(name));
        }
        Ok(())
    }

    fn build_short_circuit(
        &mut self,
        operator: BinOp,
        lhs: &Exp,
        rhs: &Exp,
    ) -> Result<Value, CompileError> {
        let result = new_value!(self.func).alloc(Type::get_i32());
        let init_val = i32::from(matches!(operator, BinOp::Or));
        let init_val = new_value!(self.func).integer(init_val);
        let store = new_value!(self.func).store(init_val, result);
        push_insts!(self.func, self.curr_bb.unwrap(), result, store);
        let lhs_val = self.build_exp(lhs)?;

        let then_block = self.push_basic_block("sc_then");
        let end_block = self.push_basic_block("sc_end");
        let branch = if matches!(operator, BinOp::Or) {
            new_value!(self.func).branch(lhs_val, end_block, then_block)
        } else {
            new_value!(self.func).branch(lhs_val, then_block, end_block)
        };
        push_inst!(self.func, self.curr_bb.unwrap(), branch);

        self.curr_bb = Some(then_block);
        let rhs_val = self.build_exp(rhs)?;
        let zero = new_value!(self.func).integer(0);
        let rhs_bool = new_value!(self.func).binary(BinaryOp::NotEq, rhs_val, zero);
        let store2 = new_value!(self.func).store(rhs_bool, result);
        let jump = new_value!(self.func).jump(end_block);
        push_insts!(self.func, self.curr_bb.unwrap(), rhs_bool, store2, jump);

        self.curr_bb = Some(end_block);
        let load_final_value = new_value!(self.func).load(result);
        push_inst!(self.func, self.curr_bb.unwrap(), load_final_value);

        Ok(load_final_value)
    }

    fn build_exp(&mut self, exp: &Exp) -> Result<Value, CompileError> {
        match exp {
            Exp::Number(n) => Ok(new_value!(self.func).integer(*n)),
            Exp::Identifier(id) => match *self.get_symbol(id)? {
                Symbol::Const(n) => Ok(new_value!(self.func).integer(n)),
                Symbol::Var(value) => {
                    let load = new_value!(self.func).load(value);
                    push_inst!(self.func, self.curr_bb.unwrap(), load);
                    Ok(load)
                }
                Symbol::Func(_) => Err(CompileError::FunctionUsedAsValue(id.to_string())),
            },
            Exp::Unary { operator, operand } => {
                let operand_val = self.build_exp(operand)?;
                match operator {
                    UnaryOp::Not => {
                        let zero = new_value!(self.func).integer(0);
                        let eq = new_value!(self.func).binary(BinaryOp::Eq, operand_val, zero);
                        push_inst!(self.func, self.curr_bb.unwrap(), eq);
                        Ok(eq)
                    }
                    UnaryOp::Plus => Ok(operand_val),
                    UnaryOp::Minus => {
                        let zero = new_value!(self.func).integer(0);
                        let sub = new_value!(self.func).binary(BinaryOp::Sub, zero, operand_val);
                        push_inst!(self.func, self.curr_bb.unwrap(), sub);
                        Ok(sub)
                    }
                }
            }
            Exp::Binary {
                operator: operator @ (BinOp::And | BinOp::Or),
                lhs,
                rhs,
            } => self.build_short_circuit(*operator, lhs, rhs),
            Exp::Binary { operator, lhs, rhs } => {
                let lhs_val = self.build_exp(lhs)?;
                let rhs_val = self.build_exp(rhs)?;
                let zero = new_value!(self.func).integer(0);
                let (lhs, rhs) = match operator {
                    BinOp::Or | BinOp::And => {
                        let lhs_snez = new_value!(self.func).binary(BinaryOp::NotEq, lhs_val, zero);
                        let rhs_snez = new_value!(self.func).binary(BinaryOp::NotEq, rhs_val, zero);
                        push_insts!(self.func, self.curr_bb.unwrap(), lhs_snez, rhs_snez);
                        (lhs_snez, rhs_snez)
                    }
                    _ => (lhs_val, rhs_val),
                };
                let binary_op = operator.to_koopa_ir_binary_op();
                let binary = new_value!(self.func).binary(binary_op, lhs, rhs);
                push_inst!(self.func, self.curr_bb.unwrap(), binary);
                Ok(binary)
            }
            Exp::FunctionCall { ident, func_args } => {
                let symbol = *self.get_symbol(ident)?;
                if let Symbol::Func(callee) = symbol {
                    let args: Vec<Value> = func_args
                        .iter()
                        .map(|arg| self.build_exp(arg))
                        .collect::<Result<Vec<_>, _>>()?;
                    let call = new_value!(self.func).call(callee, args);
                    push_inst!(self.func, self.curr_bb.unwrap(), call);
                    Ok(call)
                } else {
                    Err(CompileError::CallingANonFunction(ident.to_string()))
                }
            }
        }
    }
}
