///|
extern "js" fn link_dependencies(dest : String) -> Unit =
  #| dest => {
  #|   const fs = process.getBuiltinModule("node:fs");
  #|   if (fs.existsSync(".mooncakes")) fs.symlinkSync(fs.realpathSync(".mooncakes"), `${dest}/.mooncakes`);
  #| }

///|
fn copy_sources(dest : String) -> Unit {
  // Never give moon info/check the original declarations to repair.
  for path in glob("**/{moon.mod,moon.pkg,*.mbt,*.mbtp,*.mbt.md}") {
    write("\{dest}/\{path}", read(path))
  }
  link_dependencies(dest)
}

///|
fn check_interfaces() -> Unit raise {
  temporary(root => {
    copy_sources(root)
    for path in [root, "\{root}/tools"] {
      ignore(execute(["moon", "-C", path, "info", "--frozen"]))
    }
    let generated = glob("**/pkg.generated.mbti", cwd=root)
    guard !generated.is_empty() && generated == glob("**/pkg.generated.mbti") else {
      fail(
        "型宣言のファイル一覧が一致しません。moon info で更新してください。",
      )
    }
    for path in generated {
      guard read("\{root}/\{path}") == read(path) else {
        fail(
          "型宣言が一致しません。moon info で更新してください: \{path}",
        )
      }
    }
    println(
      "型宣言\{generated.length()}件の一致を確認しました。",
    )
  })
}
