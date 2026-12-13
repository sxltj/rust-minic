use koopa::ir::ValueKind;

use super::*;

pub struct ProgramAsmBuilder<'a, W: Write> {
    asm: &'a mut W,
}

impl<'a, W: Write> ProgramAsmBuilder<'a, W> {
    pub fn from(writer: &'a mut W) -> Self {
        ProgramAsmBuilder { asm: writer }
    }

    pub fn build(&mut self, program: &Program) -> io::Result<()> {
        self.build_data_segment(program)?;
        self.build_text_segment(program)?;
        Ok(())
    }

    fn build_data_segment(&mut self, program: &Program) -> io::Result<()> {
        writeln!(self.asm, "\t.data")?;
        for &inst in program.inst_layout() {
            let value_data = program.borrow_value(inst);
            let ValueKind::GlobalAlloc(global) = value_data.kind() else {
                unreachable!()
            };

            let name = get_asm_name_from_value_data(&value_data);
            writeln!(self.asm, "\t.globl {}", name)?;
            writeln!(self.asm, "{}:", name)?;

            let init_value = program.borrow_value(global.init());
            match init_value.kind() {
                ValueKind::ZeroInit(_) => writeln!(self.asm, "\t.zero {INT_SIZE}")?,
                ValueKind::Integer(i) => writeln!(self.asm, "\t.word {}", i.value())?,
                _ => unreachable!(),
            }
        }
        Ok(())
    }

    fn build_text_segment(&mut self, program: &Program) -> io::Result<()> {
        writeln!(self.asm, "\t.text")?;
        for &func in program.func_layout() {
            let func_data = program.func(func);
            if func_data.layout().entry_bb().is_some() {
                let name = get_asm_name_from_func_data(func_data);
                writeln!(self.asm, "\t.globl {name}")?;
                writeln!(self.asm, "{name}:")?;

                let mut frame_layout = FunctionAsmBuilder::from(func_data, program, self.asm);
                frame_layout.build()?;
                writeln!(self.asm)?;
            }
        }
        Ok(())
    }
}
