///|
fn main {
  // `moon -C tools run .` starts in the tools module, not the checkout.
  enter_project()
  run(@env.args()) catch {
    error => {
      println(error)
      @env.exit(1)
    }
  }
}

///|
fn run(args : Array[String]) -> Unit raise {
  match args {
    [_, _, "prove"] => check_proofs()
    [_, _, "interfaces"] => check_interfaces()
    [_, _, "measure", output] => measure(output)
    [_, _, command, target] if target == "js" || target == "wasm" =>
      match command {
        "architecture" => check_architecture(target)
        "tests" => check_tests(target)
        "compile-fail" => check_compile_fail(target)
        "mutate" => check_mutations(target)
        _ => fail("不明な検査です: \{command}")
      }
    _ =>
      fail(
        "使い方: prove | interfaces | measure <output> | (architecture | tests | compile-fail | mutate) (js | wasm)",
      )
  }
}
