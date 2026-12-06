use koopa::ir::values::{Binary, Load, Return, Store};
use koopa::ir::{BinaryOp, FunctionData, Program, Value, ValueKind};
use std::collections::HashMap;
use std::fmt::{Display, Formatter, Write};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct Reg(&'static str);

impl Reg {
    // const TEMP_REGS: [Reg; 15] = [
    //     Reg("t0"),
    //     Reg("t1"),
    //     Reg("t2"),
    //     Reg("t3"),
    //     Reg("t4"),
    //     Reg("t5"),
    //     Reg("t6"),
    //     Reg("a0"),
    //     Reg("a1"),
    //     Reg("a2"),
    //     Reg("a3"),
    //     Reg("a4"),
    //     Reg("a5"),
    //     Reg("a6"),
    //     Reg("a7"),
    // ];

    const A0: Reg = Reg("a0");
    const X0: Reg = Reg("x0");
    const SP: Reg = Reg("sp");
    const T0: Reg = Reg("t0");
    const T1: Reg = Reg("t1");
}

struct FunctionAsmBuilder<'a> {
    offset_table: HashMap<Value, i32>,
    frame_size: i32,
    asm: &'a mut String,
    func: &'a FunctionData,
}

impl<'a> FunctionAsmBuilder<'a> {
    fn from(func: &'a FunctionData, asm: &'a mut String) -> FunctionAsmBuilder<'a> {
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

    fn build(&mut self) {
        // Emit prologue
        emit_addi(self.asm, Reg::SP, Reg::SP, -self.frame_size);
        // Emit instructions
        for (_, node) in self.func.layout().bbs() {
            for &value in node.insts().keys() {
                let value_data = self.func.dfg().value(value);

                match value_data.kind() {
                    ValueKind::Binary(bin) => {
                        self.build_binary(bin, value);
                    }
                    ValueKind::Return(ret) => self.build_return(ret),
                    ValueKind::Load(load) => self.build_load(load, value),
                    ValueKind::Store(store) => self.build_store(store),
                    ValueKind::Alloc(_) => (),
                    _ => todo!(),
                }
            }
        }
    }

    /// Load `value` to `target` register with the exception of `value` being the integer 0.
    /// Return the register where `value` is loaded to.
    fn load_to_reg_or_x0(&mut self, value: Value, target: Reg) -> Reg {
        self.load_to_reg(value, target, true)
    }

    fn load_to_reg_no_x0(&mut self, value: Value, target: Reg) {
        self.load_to_reg(value, target, false);
    }

    fn load_to_reg(&mut self, value: Value, target: Reg, permits_x0: bool) -> Reg {
        match self.func.dfg().value(value).kind() {
            ValueKind::Integer(i) if i.value() == 0 && permits_x0 => Reg::X0,
            ValueKind::Integer(i) => {
                emit_li(self.asm, target, i.value());
                target
            }
            _ => {
                let offset = *self.offset_table.get(&value).unwrap();
                emit_lw(self.asm, target, offset, Reg::SP);
                target
            }
        }
    }

    fn build_binary(&mut self, bin: &Binary, this: Value) {
        let lhs_reg = self.load_to_reg_or_x0(bin.lhs(), Reg::T0);
        let rhs_reg = self.load_to_reg_or_x0(bin.rhs(), Reg::T1);
        let offset = *self.offset_table.get(&this).unwrap();

        match bin.op() {
            BinaryOp::Eq => match (lhs_reg, rhs_reg) {
                (Reg::X0, Reg::X0) => emit_li(self.asm, Reg::T0, 1),
                (Reg::X0, reg) | (reg, Reg::X0) => emit_seqz(self.asm, Reg::T0, reg),
                (lhs, rhs) => {
                    emit_xor(self.asm, Reg::T0, lhs, rhs);
                    emit_seqz(self.asm, Reg::T0, Reg::T0);
                }
            },
            BinaryOp::Sub => match (lhs_reg, rhs_reg) {
                (Reg::X0, Reg::X0) => emit_li(self.asm, Reg::T0, 0),
                (lhs, rhs) => emit_sub(self.asm, Reg::T0, lhs, rhs),
            },
            BinaryOp::Add => match (lhs_reg, rhs_reg) {
                (Reg::X0, Reg::X0) => emit_li(self.asm, Reg::T0, 0),
                (lhs, rhs) => emit_add(self.asm, Reg::T0, lhs, rhs),
            },
            BinaryOp::Mul => match (lhs_reg, rhs_reg) {
                (Reg::X0, _) | (_, Reg::X0) => emit_li(self.asm, Reg::T0, 0),
                (lhs, rhs) => emit_mul(self.asm, Reg::T0, lhs, rhs),
            },
            BinaryOp::Div => match (lhs_reg, rhs_reg) {
                (Reg::X0, _) => emit_li(self.asm, Reg::T0, 0),
                (lhs, rhs) => emit_div(self.asm, Reg::T0, lhs, rhs),
            }, // What about division by zero?
            BinaryOp::Mod => match (lhs_reg, rhs_reg) {
                (Reg::X0, _) => emit_li(self.asm, Reg::T0, 0),
                (lhs, rhs) => emit_rem(self.asm, Reg::T0, lhs, rhs),
            },
            BinaryOp::Le => {
                emit_sgt(self.asm, Reg::T0, lhs_reg, rhs_reg);
                emit_seqz(self.asm, Reg::T0, Reg::T0);
            }
            BinaryOp::Ge => {
                emit_slt(self.asm, Reg::T0, lhs_reg, rhs_reg);
                emit_seqz(self.asm, Reg::T0, Reg::T0);
            }
            BinaryOp::Lt => emit_slt(self.asm, Reg::T0, lhs_reg, rhs_reg),
            BinaryOp::Gt => emit_sgt(self.asm, Reg::T0, lhs_reg, rhs_reg),
            BinaryOp::And => match (lhs_reg, rhs_reg) {
                (Reg::X0, _) | (_, Reg::X0) => emit_li(self.asm, Reg::T0, 0),
                (lhs, rhs) => {
                    emit_and(self.asm, Reg::T0, lhs, rhs);
                }
            },
            BinaryOp::Or => emit_or(self.asm, Reg::T0, lhs_reg, rhs_reg),
            BinaryOp::NotEq => {
                emit_xor(self.asm, Reg::T0, lhs_reg, rhs_reg);
                emit_snez(self.asm, Reg::T0, Reg::T0);
            }
            _ => todo!(),
        }
        emit_sw(self.asm, Reg::T0, offset, Reg::SP);
    }

    fn build_return(&mut self, ret: &Return) {
        if let Some(operand) = ret.value() {
            self.load_to_reg_no_x0(operand, Reg::A0);
        }
        emit_addi(self.asm, Reg::SP, Reg::SP, self.frame_size);
        emit_ret(self.asm);
    }

    fn build_store(&mut self, store: &Store) {
        let value_reg = self.load_to_reg_or_x0(store.value(), Reg::T0);
        let offset = *self.offset_table.get(&store.dest()).unwrap();
        emit_sw(self.asm, value_reg, offset, Reg::SP);
    }

    fn build_load(&mut self, load: &Load, this: Value) {
        self.load_to_reg_no_x0(load.src(), Reg::T0);
        let offset = *self.offset_table.get(&this).unwrap();
        emit_sw(self.asm, Reg::T0, offset, Reg::SP);
    }
}

impl Display for Reg {
    fn fmt(&self, f: &mut Formatter) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

pub fn generate_asm(program: &Program) -> String {
    let mut asm = String::new();
    program.generate(&mut asm);
    asm
}

pub trait GenerateAsm {
    fn generate(&self, asm: &mut String);
}

impl GenerateAsm for Program {
    fn generate(&self, asm: &mut String) {
        writeln!(asm, "\t.text").unwrap();
        for &func in self.func_layout() {
            let func_data = self.func(func);
            if func_data.layout().entry_bb().is_some() {
                func_data.generate(asm);
            }
        }
    }
}

impl GenerateAsm for FunctionData {
    fn generate(&self, asm: &mut String) {
        let name = self.name().strip_prefix(['%', '@']).unwrap();

        writeln!(asm, "\t.globl {name}").unwrap();
        writeln!(asm, "{name}:").unwrap();

        let mut frame_layout = FunctionAsmBuilder::from(self, asm);
        frame_layout.build();
    }
}

fn emit_mv(asm: &mut String, target: Reg, source: Reg) {
    writeln!(asm, "\tmv {target}, {source}").unwrap();
}

fn emit_li(asm: &mut String, target: Reg, im: i32) {
    writeln!(asm, "\tli {target}, {im}").unwrap();
}

fn emit_xor(asm: &mut String, target: Reg, lhs: Reg, rhs: Reg) {
    writeln!(asm, "\txor {target}, {lhs}, {rhs}").unwrap();
}

fn emit_seqz(asm: &mut String, target: Reg, source: Reg) {
    writeln!(asm, "\tseqz {target}, {source}").unwrap();
}

fn emit_snez(asm: &mut String, target: Reg, source: Reg) {
    writeln!(asm, "\tsnez {target}, {source}").unwrap();
}

fn emit_ret(asm: &mut String) {
    writeln!(asm, "\tret").unwrap();
}

fn emit_sub(asm: &mut String, target: Reg, r1: Reg, r2: Reg) {
    writeln!(asm, "\tsub {target}, {r1}, {r2}").unwrap();
}

fn emit_add(asm: &mut String, target: Reg, r1: Reg, r2: Reg) {
    writeln!(asm, "\tadd {target}, {r1}, {r2}").unwrap();
}

fn emit_mul(asm: &mut String, target: Reg, r1: Reg, r2: Reg) {
    writeln!(asm, "\tmul {target}, {r1}, {r2}").unwrap();
}

fn emit_div(asm: &mut String, target: Reg, r1: Reg, r2: Reg) {
    writeln!(asm, "\tdiv {target}, {r1}, {r2}").unwrap();
}

fn emit_rem(asm: &mut String, target: Reg, r1: Reg, r2: Reg) {
    writeln!(asm, "\trem {target}, {r1}, {r2}").unwrap();
}

fn emit_sgt(asm: &mut String, target: Reg, r1: Reg, r2: Reg) {
    writeln!(asm, "\tsgt {target}, {r1}, {r2}").unwrap();
}

fn emit_slt(asm: &mut String, target: Reg, r1: Reg, r2: Reg) {
    writeln!(asm, "\tslt {target}, {r1}, {r2}").unwrap();
}

fn emit_and(asm: &mut String, target: Reg, r1: Reg, r2: Reg) {
    writeln!(asm, "\tand {target}, {r1}, {r2}").unwrap();
}

fn emit_or(asm: &mut String, target: Reg, r1: Reg, r2: Reg) {
    writeln!(asm, "\tor {target}, {r1}, {r2}").unwrap();
}

fn emit_addi(asm: &mut String, target: Reg, r1: Reg, im: i32) {
    writeln!(asm, "\taddi {target}, {r1}, {im}").unwrap();
}

fn emit_lw(asm: &mut String, target: Reg, offset: i32, source: Reg) {
    writeln!(asm, "\tlw {target}, {offset}({source})").unwrap();
}

fn emit_sw(asm: &mut String, source: Reg, offset: i32, target: Reg) {
    writeln!(asm, "\tsw {source}, {offset}({target})").unwrap();
}
