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
int a = 10;

int inc() {
  a = a + 1;
  return a;
}

void print_a() {
  putint(a);
  putch(10);
}

int main() {
  int i = 0;
  while (i < 10) {
    inc();
    int a = 1;
    a = a + 2;
    putint(a);
    putch(10);
    print_a();
    i = i + 1;
  }
  return 0;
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
int var;

const int one = 1;

int main() {
  return var + one;
}
    ",
        )
        .unwrap();
    let program = ast.dump().unwrap();
    println!("Programming");
    println!("{}", generate_asm_string(&program));
}
