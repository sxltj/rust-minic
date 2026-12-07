use koopa::ir::values::{Binary, Load, Return, Store};
use koopa::ir::{BinaryOp, FunctionData, Program};
use std::fmt::{Display, Formatter, Write};

use crate::asm::func_builder::FunctionAsmBuilder;

mod func_builder;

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

fn emit_bnez(asm: &mut String, source: Reg, branch: &str) {
    writeln!(asm, "\tbnez {source}, {branch}").unwrap();
}

fn emit_j(asm: &mut String, branch: &str) {
    writeln!(asm, "\tj {branch}").unwrap();
}