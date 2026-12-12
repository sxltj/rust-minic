use std::collections::HashMap;

use super::*;
use koopa::ir::{
    BasicBlock, FunctionData, Value, ValueKind,
    values::{Branch, Jump},
};

pub struct FunctionAsmBuilder<'a, W: Write> {
    offset_table: HashMap<Value, i32>,
    frame_size: i32,
    asm: &'a mut W,
    func: &'a FunctionData,
}

impl<'a, W: Write> FunctionAsmBuilder<'a, W> {
    pub fn from(func: &'a FunctionData, asm: &'a mut W) -> Self {
        let mut offset_table = HashMap::<Value, i32>::new();
        let mut offset = 0;

        for (_, bb) in func.layout().bbs() {
            for &value in bb.insts().keys() {
                if !func.dfg().value(value).ty().is_unit() {
                    offset_table.insert(value, offset);
                    offset += 4;
                }
            }
        }

        // Align to 16 bytes
        offset = (offset + 15) / 16 * 16;

        FunctionAsmBuilder {
            offset_table,
            frame_size: offset,
            asm,
            func,
        }
    }

    pub fn build(&mut self) -> io::Result<()> {
        // Emit prologue
        emit_addi(self.asm, Reg::SP, Reg::SP, -self.frame_size)?;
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
                    _ => todo!(),
                }
            }
        }
        Ok(())
    }

    fn build_jump(&mut self, jump: &Jump) -> io::Result<()> {
        emit_j(self.asm, &self.gen_block_name(jump.target()))
    }

    fn build_branch(&mut self, branch: &Branch) -> io::Result<()> {
        self.load_to_reg_no_x0(branch.cond(), Reg::T0)?;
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

    /// Load `value` to `target` register with the exception of `value` being the integer 0.
    /// Return the register where `value` is loaded to.
    fn load_to_reg_or_x0(&mut self, value: Value, target: Reg) -> io::Result<Reg> {
        self.load_to_reg(value, target, true)
    }

    fn load_to_reg_no_x0(&mut self, value: Value, target: Reg) -> io::Result<()> {
        self.load_to_reg(value, target, false)?;
        Ok(())
    }

    fn load_to_reg(&mut self, value: Value, target: Reg, permits_x0: bool) -> io::Result<Reg> {
        match self.func.dfg().value(value).kind() {
            ValueKind::Integer(i) if i.value() == 0 && permits_x0 => Ok(Reg::X0),
            ValueKind::Integer(i) => {
                emit_li(self.asm, target, i.value())?;
                Ok(target)
            }
            _ => {
                let offset = *self.offset_table.get(&value).unwrap();
                emit_lw(self.asm, target, offset, Reg::SP)?;
                Ok(target)
            }
        }
    }

    fn build_binary(&mut self, bin: &Binary, this: Value) -> io::Result<()> {
        let lhs_reg = self.load_to_reg_or_x0(bin.lhs(), Reg::T0)?;
        let rhs_reg = self.load_to_reg_or_x0(bin.rhs(), Reg::T1)?;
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
            self.load_to_reg_no_x0(operand, Reg::A0)?;
        }
        emit_addi(self.asm, Reg::SP, Reg::SP, self.frame_size)?;
        emit_ret(self.asm)
    }

    fn build_store(&mut self, store: &Store) -> io::Result<()> {
        let value_reg = self.load_to_reg_or_x0(store.value(), Reg::T0)?;
        let offset = *self.offset_table.get(&store.dest()).unwrap();
        emit_sw(self.asm, value_reg, offset, Reg::SP)
    }

    fn build_load(&mut self, load: &Load, this: Value) -> io::Result<()> {
        self.load_to_reg_no_x0(load.src(), Reg::T0)?;
        let offset = *self.offset_table.get(&this).unwrap();
        emit_sw(self.asm, Reg::T0, offset, Reg::SP)
    }
}
