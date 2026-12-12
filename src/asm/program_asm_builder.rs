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
                func_data.generate(self.asm)?;
            }
        }
        Ok(())
    }
}
