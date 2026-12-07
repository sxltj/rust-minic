use koopa::back::KoopaGenerator;
use rust_minic::asm::generate_asm;
use crate::sysy;

#[test]
fn parse_test() {
    let ast = sysy::CompUnitParser::new().parse(r"
        int main() {
            // 注释也应该被删掉哦
            return 5 + 3 * 2 - 1;
        }
    ").unwrap();

    // 输出解析得到的 AST
    println!("{:#?}", ast);
}

#[test]
fn ir_gen_test() {
    let ast = sysy::CompUnitParser::new().parse(r"
        int main() {
            int a = 1;
            {
                a = 2;
                int a = 3;
            }
            return a;
        }
    ").unwrap();
    let program = ast.dump().unwrap();
    KoopaGenerator::new(std::io::stdout()).generate_on(&program).unwrap();
}

#[test]
fn asm_gen_test() {
    let ast = sysy::CompUnitParser::new().parse(r"
        int main() {
            int x = 10;
            x = x + 1;
            return x;
        }
    ").unwrap();
    let program = ast.dump().unwrap();
    println!("{}", generate_asm(&program))
}