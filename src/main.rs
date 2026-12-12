#[cfg(test)]
mod test;

use koopa::back::KoopaGenerator;
use lalrpop_util::lalrpop_mod;
use rust_minic::asm::{GenerateAsm, generate_asm_string};
use rust_minic::ast;
use std::env::args;
use std::fs::read_to_string;
use std::fs::{self, File};
use std::io::{BufWriter, Error, ErrorKind, Result, Write};

// #[allow(clippy::ptr_arg)]
#[rustfmt::skip]
lalrpop_mod!(sysy);

fn main() -> Result<()> {
    // 解析命令行参数
    let mut args = args();
    args.next();
    let mode = args.next().unwrap();
    let input = args.next().unwrap();
    args.next();
    let output = args.next().unwrap();

    // 读取输入文件
    let input = read_to_string(input)?;

    // 调用 lalrpop 生成的 parser 解析输入文件
    let ast = sysy::CompUnitParser::new().parse(&input).unwrap();
    let program = ast.dump();
    match program {
        Ok(program) => match mode.as_str() {
            "-koopa" => KoopaGenerator::from_path(output)?.generate_on(&program),
            "-riscv" => {
                let mut buf_writer = BufWriter::new(File::create(output)?);
                program.generate(&mut buf_writer)?;
                buf_writer.flush()
            }
            _ => Err(Error::new(ErrorKind::InvalidInput, "Invalid mode")),
        },
        // Don't know what to do. Let's panic for the time being.
        Err(err) => panic!("{:#?}", err),
    }
}
