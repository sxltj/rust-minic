#[cfg(test)]
mod test;

use koopa::back::KoopaGenerator;
use lalrpop_util::lalrpop_mod;
use rust_minic::asm::generate_asm;
use rust_minic::ast;
use std::env::args;
use std::fs;
use std::fs::read_to_string;
use std::io::{Error, ErrorKind, Result};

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
            "-riscv" => fs::write(output, generate_asm(&program)),
            _ => Err(Error::new(ErrorKind::InvalidInput, "Invalid mode")),
        },
        // Don't know what to do. Let's panic for the time being.
        Err(err) => panic!("{:#?}", err),
    }
}
