use koopa::ir::entities::ValueData;
use koopa::ir::values::{Binary, Load, Return, Store};
use koopa::ir::{BinaryOp, FunctionData, Program};
use std::fmt::{Display, Formatter};
use std::io::{self, Write};

use crate::asm::func_asm_builder::FunctionAsmBuilder;
use crate::asm::program_asm_builder::ProgramAsmBuilder;

const INT_SIZE: i32 = 4;
const SP_ALIGN_SIZE: i32 = 16;
const MAX_ARG_REG_COUNT: i32 = 8;
const MAX_ARG_REG_COUNT_USIZE: usize = MAX_ARG_REG_COUNT as usize;

mod func_asm_builder;
mod program_asm_builder;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct Reg(&'static str);

impl Reg {
    const ARG_REGS: [Reg; 8] = [
        Reg::A0,
        Reg::A1,
        Reg::A2,
        Reg::A3,
        Reg::A4,
        Reg::A5,
        Reg::A6,
        Reg::A7,
    ];
    const A0: Reg = Reg("a0");
    const A1: Reg = Reg("a1");
    const A2: Reg = Reg("a2");
    const A3: Reg = Reg("a3");
    const A4: Reg = Reg("a4");
    const A5: Reg = Reg("a5");
    const A6: Reg = Reg("a6");
    const A7: Reg = Reg("a7");
    const X0: Reg = Reg("x0");
    const SP: Reg = Reg("sp");
    const T0: Reg = Reg("t0");
    const T1: Reg = Reg("t1");
    const T2: Reg = Reg("t2");
    const RA: Reg = Reg("ra");
}

impl Display for Reg {
    fn fmt(&self, f: &mut Formatter) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

pub fn generate_asm_string(program: &Program) -> String {
    let mut buf = Vec::new();
    program.generate(&mut buf).unwrap();
    String::from_utf8(buf).unwrap()
}

pub trait GenerateAsm {
    fn generate<W: Write>(&self, asm: &mut W) -> io::Result<()>;
}

impl GenerateAsm for Program {
    fn generate<W: Write>(&self, asm: &mut W) -> io::Result<()> {
        let mut program_builder = ProgramAsmBuilder::from(asm);
        program_builder.build(self)
    }
}

fn get_asm_name_from_value_data(value_data: &ValueData) -> &str {
    value_data
        .name()
        .as_ref()
        .unwrap()
        .strip_prefix(['%', '@'])
        .unwrap()
}

fn get_asm_name_from_func_data(func_data: &FunctionData) -> &str {
    func_data.name().strip_prefix(['%', '@']).unwrap()
}

fn emit_mv(asm: &mut impl Write, target: Reg, source: Reg) -> io::Result<()> {
    writeln!(asm, "\tmv {target}, {source}")
}

fn emit_li(asm: &mut impl Write, target: Reg, im: i32) -> io::Result<()> {
    writeln!(asm, "\tli {target}, {im}")
}

fn emit_xor(asm: &mut impl Write, target: Reg, lhs: Reg, rhs: Reg) -> io::Result<()> {
    writeln!(asm, "\txor {target}, {lhs}, {rhs}")
}

fn emit_seqz(asm: &mut impl Write, target: Reg, source: Reg) -> io::Result<()> {
    writeln!(asm, "\tseqz {target}, {source}")
}

fn emit_snez(asm: &mut impl Write, target: Reg, source: Reg) -> io::Result<()> {
    writeln!(asm, "\tsnez {target}, {source}")
}

fn emit_ret(asm: &mut impl Write) -> io::Result<()> {
    writeln!(asm, "\tret")
}

fn emit_sub(asm: &mut impl Write, target: Reg, r1: Reg, r2: Reg) -> io::Result<()> {
    writeln!(asm, "\tsub {target}, {r1}, {r2}")
}

fn emit_add(asm: &mut impl Write, target: Reg, r1: Reg, r2: Reg) -> io::Result<()> {
    writeln!(asm, "\tadd {target}, {r1}, {r2}")
}

fn emit_mul(asm: &mut impl Write, target: Reg, r1: Reg, r2: Reg) -> io::Result<()> {
    writeln!(asm, "\tmul {target}, {r1}, {r2}")
}

fn emit_div(asm: &mut impl Write, target: Reg, r1: Reg, r2: Reg) -> io::Result<()> {
    writeln!(asm, "\tdiv {target}, {r1}, {r2}")
}

fn emit_rem(asm: &mut impl Write, target: Reg, r1: Reg, r2: Reg) -> io::Result<()> {
    writeln!(asm, "\trem {target}, {r1}, {r2}")
}

fn emit_sgt(asm: &mut impl Write, target: Reg, r1: Reg, r2: Reg) -> io::Result<()> {
    writeln!(asm, "\tsgt {target}, {r1}, {r2}")
}

fn emit_slt(asm: &mut impl Write, target: Reg, r1: Reg, r2: Reg) -> io::Result<()> {
    writeln!(asm, "\tslt {target}, {r1}, {r2}")
}

fn emit_and(asm: &mut impl Write, target: Reg, r1: Reg, r2: Reg) -> io::Result<()> {
    writeln!(asm, "\tand {target}, {r1}, {r2}")
}

fn emit_or(asm: &mut impl Write, target: Reg, r1: Reg, r2: Reg) -> io::Result<()> {
    writeln!(asm, "\tor {target}, {r1}, {r2}")
}

fn emit_addi(asm: &mut impl Write, target: Reg, r1: Reg, im: i32) -> io::Result<()> {
    writeln!(asm, "\taddi {target}, {r1}, {im}")
}

fn emit_lw(asm: &mut impl Write, target: Reg, offset: i32, source: Reg) -> io::Result<()> {
    writeln!(asm, "\tlw {target}, {offset}({source})")
}

fn emit_sw(asm: &mut impl Write, source: Reg, offset: i32, target: Reg) -> io::Result<()> {
    writeln!(asm, "\tsw {source}, {offset}({target})")
}

fn emit_bnez(asm: &mut impl Write, source: Reg, branch: &str) -> io::Result<()> {
    writeln!(asm, "\tbnez {source}, {branch}")
}

fn emit_j(asm: &mut impl Write, branch: &str) -> io::Result<()> {
    writeln!(asm, "\tj {branch}")
}

fn emit_call(asm: &mut impl Write, func: &str) -> io::Result<()> {
    writeln!(asm, "\tcall {func}")
}

fn emit_la(asm: &mut impl Write, target: Reg, addr: &str) -> io::Result<()> {
    writeln!(asm, "\tla {target}, {addr}")
}
