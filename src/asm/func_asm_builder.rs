use std::{cmp::max, collections::HashMap};

use super::*;
use koopa::ir::{
    BasicBlock, FunctionData, Value,
    ValueKind::{self},
    values::{Branch, Call, Jump},
};

pub struct FunctionAsmBuilder<'a, W: Write> {
    offset_table: HashMap<Value, i32>,
    frame_size: i32,
    has_func_call: bool,
    asm: &'a mut W,
    func: &'a FunctionData,
    program: &'a Program,
}

impl<'a, W: Write> FunctionAsmBuilder<'a, W> {
    pub fn from(func: &'a FunctionData, program: &'a Program, asm: &'a mut W) -> Self {
        let mut offset_table = HashMap::<Value, i32>::new();
        let mut offset = 0;
        let mut has_func_call = false;
        let mut spilled_arg_count = 0;

        for (_, bb) in func.layout().bbs() {
            for &value in bb.insts().keys() {
                let value_data = func.dfg().value(value);
                if let ValueKind::Call(func) = value_data.kind() {
                    has_func_call = true;
                    spilled_arg_count = max(
                        spilled_arg_count,
                        func.args().len() as i32 - MAX_ARG_REG_COUNT,
                    );
                }
            }
        }

        offset += spilled_arg_count * INT_SIZE;

        for (_, bb) in func.layout().bbs() {
            for &value in bb.insts().keys() {
                let value_data = func.dfg().value(value);
                if !value_data.ty().is_unit() {
                    offset_table.insert(value, offset);
                    offset += INT_SIZE;
                }
            }
        }

        if has_func_call {
            offset += INT_SIZE;
        }

        // Align to 16 bytes
        offset = (offset + SP_ALIGN_SIZE - 1) / SP_ALIGN_SIZE * SP_ALIGN_SIZE;

        FunctionAsmBuilder {
            offset_table,
            frame_size: offset,
            has_func_call,
            asm,
            func,
            program,
        }
    }

    pub fn build(&mut self) -> io::Result<()> {
        self.build_prologue()?;

        // Emit instructions
        for (bb, node) in self.func.layout().bbs() {
            if self.func.layout().entry_bb().unwrap() != *bb {
                writeln!(self.asm, "{}:", self.gen_block_name(*bb))?;
            }

            for &value in node.insts().keys() {
                let value_data = self.func.dfg().value(value);

                match value_data.kind() {
                    ValueKind::Binary(bin) => {
                        self.build_binary(bin, value)?;
                    }
                    ValueKind::Return(ret) => self.build_return(ret)?,
                    ValueKind::Load(load) => self.build_load(load, value)?,
                    ValueKind::Store(store) => self.build_store(store)?,
                    ValueKind::Alloc(_) => (),
                    ValueKind::Branch(branch) => self.build_branch(branch)?,
                    ValueKind::Jump(jump) => self.build_jump(jump)?,
                    ValueKind::Call(call) => self.build_call(call, value)?,
                    _ => todo!(),
                }
            }
        }
        Ok(())
    }

    fn build_call(&mut self, call: &Call, this: Value) -> io::Result<()> {
        for (i, &arg) in call.args().iter().enumerate() {
            if i < MAX_ARG_REG_COUNT_USIZE {
                self.load_to_reg_force(arg, Reg::ARG_REGS[i])?;
            } else {
                let offset = (i - MAX_ARG_REG_COUNT_USIZE) * 4;
                let source = self.load_operand(arg, Reg::T0)?;
                emit_sw(self.asm, source, offset as i32, Reg::SP)?;
            }
        }
        emit_call(
            self.asm,
            get_asm_name_from_func_data(self.program.func(call.callee())),
        )?;
        if !self.func.dfg().value(this).ty().is_unit() {
            emit_sw(
                self.asm,
                Reg::A0,
                *self.offset_table.get(&this).unwrap(),
                Reg::SP,
            )?;
        }
        Ok(())
    }

    fn build_prologue(&mut self) -> io::Result<()> {
        emit_addi(self.asm, Reg::SP, Reg::SP, -self.frame_size)?;
        if self.has_func_call {
            emit_sw(self.asm, Reg::RA, self.frame_size - INT_SIZE, Reg::SP)?;
        }
        Ok(())
    }

    fn build_jump(&mut self, jump: &Jump) -> io::Result<()> {
        emit_j(self.asm, &self.gen_block_name(jump.target()))
    }

    fn build_branch(&mut self, branch: &Branch) -> io::Result<()> {
        self.load_to_reg_force(branch.cond(), Reg::T0)?;
        emit_bnez(self.asm, Reg::T0, &self.gen_block_name(branch.true_bb()))?;
        emit_j(self.asm, &self.gen_block_name(branch.false_bb()))
    }

    fn gen_block_name(&self, block: BasicBlock) -> String {
        self.func
            .dfg()
            .bb(block)
            .name()
            .as_deref()
            .unwrap()
            .strip_prefix(['%', '@'])
            .unwrap()
            .to_string()
    }

    /// Load `value` to `target` register with the exception of `value` being the integer 0 or an
    /// function argument.
    /// Return the register where `value` is loaded to.
    fn load_operand(&mut self, value: Value, target: Reg) -> io::Result<Reg> {
        self.load_to_reg(value, target, false)
    }

    fn load_to_reg_force(&mut self, value: Value, target: Reg) -> io::Result<()> {
        self.load_to_reg(value, target, true)?;
        Ok(())
    }

    fn load_to_reg(&mut self, value: Value, target: Reg, force: bool) -> io::Result<Reg> {
        if value.is_global() {
            emit_la(
                self.asm,
                target,
                self.program
                    .borrow_value(value)
                    .name()
                    .as_ref()
                    .unwrap()
                    .strip_prefix(['%', '@'])
                    .unwrap(),
            )?;
            emit_lw(self.asm, target, 0, target)?;
            Ok(target)
        } else {
            match self.func.dfg().value(value).kind() {
                ValueKind::Integer(i) if i.value() == 0 && !force => Ok(Reg::X0),
                ValueKind::Integer(i) => {
                    emit_li(self.asm, target, i.value())?;
                    Ok(target)
                }
                ValueKind::FuncArgRef(arg) => match arg.index() {
                    i @ 0..MAX_ARG_REG_COUNT_USIZE if force => {
                        // We move to the designated register if force is true.
                        // Although currently this branch is unreachable.
                        emit_mv(self.asm, target, Reg::ARG_REGS[i])?;
                        Ok(target)
                    }
                    i @ 0..MAX_ARG_REG_COUNT_USIZE => Ok(Reg::ARG_REGS[i]),
                    i => {
                        let offset = self.frame_size + (i as i32 - MAX_ARG_REG_COUNT) * INT_SIZE;
                        emit_lw(self.asm, target, offset, Reg::SP)?;
                        Ok(target)
                    }
                },
                _ => {
                    println!("hello there");
                    let offset = *self.offset_table.get(&value).unwrap();
                    emit_lw(self.asm, target, offset, Reg::SP)?;
                    Ok(target)
                }
            }
        }
    }

    fn build_binary(&mut self, bin: &Binary, this: Value) -> io::Result<()> {
        let lhs_reg = self.load_operand(bin.lhs(), Reg::T0)?;
        let rhs_reg = self.load_operand(bin.rhs(), Reg::T1)?;
        let offset = *self.offset_table.get(&this).unwrap();

        match bin.op() {
            BinaryOp::Eq => match (lhs_reg, rhs_reg) {
                (Reg::X0, Reg::X0) => emit_li(self.asm, Reg::T0, 1)?,
                (Reg::X0, reg) | (reg, Reg::X0) => emit_seqz(self.asm, Reg::T0, reg)?,
                (lhs, rhs) => {
                    emit_xor(self.asm, Reg::T0, lhs, rhs)?;
                    emit_seqz(self.asm, Reg::T0, Reg::T0)?;
                }
            },
            BinaryOp::Sub => match (lhs_reg, rhs_reg) {
                (Reg::X0, Reg::X0) => emit_li(self.asm, Reg::T0, 0)?,
                (lhs, rhs) => emit_sub(self.asm, Reg::T0, lhs, rhs)?,
            },
            BinaryOp::Add => match (lhs_reg, rhs_reg) {
                (Reg::X0, Reg::X0) => emit_li(self.asm, Reg::T0, 0)?,
                (lhs, rhs) => emit_add(self.asm, Reg::T0, lhs, rhs)?,
            },
            BinaryOp::Mul => match (lhs_reg, rhs_reg) {
                (Reg::X0, _) | (_, Reg::X0) => emit_li(self.asm, Reg::T0, 0)?,
                (lhs, rhs) => emit_mul(self.asm, Reg::T0, lhs, rhs)?,
            },
            BinaryOp::Div => match (lhs_reg, rhs_reg) {
                (Reg::X0, _) => emit_li(self.asm, Reg::T0, 0)?,
                (lhs, rhs) => emit_div(self.asm, Reg::T0, lhs, rhs)?,
            }, // What about division by zero?
            BinaryOp::Mod => match (lhs_reg, rhs_reg) {
                (Reg::X0, _) => emit_li(self.asm, Reg::T0, 0)?,
                (lhs, rhs) => emit_rem(self.asm, Reg::T0, lhs, rhs)?,
            },
            BinaryOp::Le => {
                emit_sgt(self.asm, Reg::T0, lhs_reg, rhs_reg)?;
                emit_seqz(self.asm, Reg::T0, Reg::T0)?;
            }
            BinaryOp::Ge => {
                emit_slt(self.asm, Reg::T0, lhs_reg, rhs_reg)?;
                emit_seqz(self.asm, Reg::T0, Reg::T0)?;
            }
            BinaryOp::Lt => emit_slt(self.asm, Reg::T0, lhs_reg, rhs_reg)?,
            BinaryOp::Gt => emit_sgt(self.asm, Reg::T0, lhs_reg, rhs_reg)?,
            BinaryOp::And => match (lhs_reg, rhs_reg) {
                (Reg::X0, _) | (_, Reg::X0) => emit_li(self.asm, Reg::T0, 0)?,
                (lhs, rhs) => {
                    emit_and(self.asm, Reg::T0, lhs, rhs)?;
                }
            },
            BinaryOp::Or => emit_or(self.asm, Reg::T0, lhs_reg, rhs_reg)?,
            BinaryOp::NotEq => {
                emit_xor(self.asm, Reg::T0, lhs_reg, rhs_reg)?;
                emit_snez(self.asm, Reg::T0, Reg::T0)?;
            }
            _ => todo!(),
        }
        emit_sw(self.asm, Reg::T0, offset, Reg::SP)
    }

    fn build_return(&mut self, ret: &Return) -> io::Result<()> {
        if let Some(operand) = ret.value() {
            self.load_to_reg_force(operand, Reg::A0)?;
        }
        self.build_epilogue()?;
        emit_ret(self.asm)
    }

    fn build_epilogue(&mut self) -> io::Result<()> {
        if self.has_func_call {
            emit_lw(self.asm, Reg::RA, self.frame_size - INT_SIZE, Reg::SP)?;
        }
        emit_addi(self.asm, Reg::SP, Reg::SP, self.frame_size)?;
        Ok(())
    }

    fn build_store(&mut self, store: &Store) -> io::Result<()> {
        let value_reg = self.load_operand(store.value(), Reg::T0)?;
        let dest = store.dest();
        if dest.is_global() {
            let value_data = self.program.borrow_value(dest);
            let name = get_asm_name_from_value_data(&value_data);
            // Store temporary global variable to T2
            emit_la(self.asm, Reg::T1, name)?;
            emit_sw(self.asm, value_reg, 0, Reg::T1)?;
        } else {
            let offset = *self.offset_table.get(&dest).unwrap();
            emit_sw(self.asm, value_reg, offset, Reg::SP)?;
        }
        Ok(())
    }

    fn build_load(&mut self, load: &Load, this: Value) -> io::Result<()> {
        self.load_to_reg_force(load.src(), Reg::T0)?;
        let offset = *self.offset_table.get(&this).unwrap();
        emit_sw(self.asm, Reg::T0, offset, Reg::SP)
    }
}
