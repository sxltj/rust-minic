use super::*;

pub struct ProgramAsmBuilder<'a, W: Write> {
    asm: &'a mut W,
}

impl<'a, W: Write> ProgramAsmBuilder<'a, W> {
    pub fn from(writer: &'a mut W) -> Self {
        ProgramAsmBuilder { asm: writer }
    }

    pub fn build(&mut self, program: &Program) -> io::Result<()> {
        writeln!(self.asm, "\t.text")?;
        for &func in program.func_layout() {
            let func_data = program.func(func);
            if func_data.layout().entry_bb().is_some() {
                let name = func_data.name().strip_prefix(['%', '@']).unwrap();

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
