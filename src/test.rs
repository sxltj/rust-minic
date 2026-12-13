use crate::sysy;
use koopa::back::KoopaGenerator;
use rust_minic::asm::generate_asm_string;

#[test]
fn parse_test() {
    let ast = sysy::CompUnitParser::new()
        .parse(
            r"
        int main() {
            // 注释也应该被删掉哦
            return 5 + 3 * 2 - 1;
        }
    ",
        )
        .unwrap();

    // 输出解析得到的 AST
    println!("HELLO");
    println!("{:#?}", ast);
}

#[test]
fn ir_gen_test() {
    let ast = sysy::CompUnitParser::new()
        .parse(
            r"
        int half(int x) {
            return x / 2;
        }

        void f() {}

        int main() {
            f();
            return half(10);
        }
    ",
        )
        .unwrap();
    let program = ast.dump().unwrap();
    KoopaGenerator::new(std::io::stdout())
        .generate_on(&program)
        .unwrap();
}

#[test]
fn asm_gen_test() {
    let ast = sysy::CompUnitParser::new()
        .parse(
            r"
int sum(int a0, int a1, int a2, int a3, int a4, int a5, int a6, int a7) {
  return a0 + a1 + a2 + a3 + a4 + a5 + a6 + a7;
}

int sum2(int a0, int a1, int a2, int a3, int a4, int a5, int a6, int a7, int a8,
         int a9, int a10, int a11, int a12, int a13, int a14, int a15) {
  return a0 + a1 + a2 + a3 + a4 + a5 + a6 + a7 + a8 + a9 + a10 + a11 + a12 +
         a13 + a14 + a15;
}

int main() {
  int x = sum(1, 2, 3, 4, 5, 6, 7, 8);
  int y = sum2(1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16);
  return x + y;
}
    ",
        )
        .unwrap();
    let program = ast.dump().unwrap();
    println!("Programming");
    println!("{}", generate_asm_string(&program));
}
