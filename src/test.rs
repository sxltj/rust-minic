use crate::sysy;
use koopa::back::KoopaGenerator;
use rust_minic::asm::generate_asm;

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
        int main() {
  while (1) {
    int a = 1, b = 2;
    {
      if (a == 1) {
        while (a < b) {
          while (a < b || b - 1 == 0) {
            a = a + 1;
          }
          b = 1;
          a = a + 1;
          if (3) continue;
        }
      } else if (b == 6) {
        break;
      }
      int b = 6;
      if (b == 6) return 8 * (10 || b);
      else while (0);
    }
  }
  return -1;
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
    int main() {
  while (1) {
    int a = 1, b = 2;
    {
      if (a == 1) {
        while (a < b) {
          while (a < b || b - 1 == 0) {
            a = a + 1;
          }
          b = 1;
          a = a + 1;
          if (3) continue;
        }
      } else if (b == 6) {
        break;
      }
      int b = 6;
      if (b == 6) return 8 * (10 || b);
      else while (0);
    }
  }
  return -1;
}
    ",
        )
        .unwrap();
    let program = ast.dump().unwrap();
    println!("Programming");
    println!("{}", generate_asm(&program));
}

