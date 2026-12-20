///|
fn verify_counts(outline : String, result : String) -> Int32 raise {
  let mut expected = 0
  for line in outline.split("\n") {
    lexmatch line.trim() {
      (re"^[0-9]+\. .* index=[0-9]+", after=_) => expected += 1
      _ => ()
    }
  }
  let mut summaries = 0
  for line in result.split("\n") {
    if line.trim().has_prefix("Total tests:") {
      let complete = "Total tests: \{expected}, passed: \{expected}, failed: 0."
      guard line.trim() == complete else {
        fail(
          "予定した\{expected}件がすべて成功していません: \{line}",
        )
      }
      summaries += 1
    }
  }
  guard expected > 0 && summaries == 1 else {
    fail(
      "テストの予定件数または完了件数を特定できませんでした。",
    )
  }
  expected
}

///|
fn check_tests(target : String) -> Unit raise {
  let args = ["moon", "test", "--target", target, "--deny-warn"]
  let outline = execute(args + ["--outline"])
  let result = execute(args)
  let count = verify_counts(
    outline.stdout + outline.stderr,
    result.stdout + result.stderr,
  )
  println(
    "\{target}: 予定した\{count}件すべての成功を確認しました。",
  )
}
