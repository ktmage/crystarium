///|
#derive(FromJson, Eq, Compare)
priv struct Expected {
  code : Int32
  line : Int32
}

///|
#derive(FromJson)
priv struct Diagnostic {
  level : String
  error_code : Int32
  path : String
  loc : String
}

///|
#derive(FromJson)
priv struct Counts {
  moon_errors : Int32
  diagnostic_errors : Int32
}

///|
#derive(FromJson)
priv struct Check {
  version : Int32
  status : String
  diagnostics : Array[Diagnostic]
  summary : Counts
}

///|
fn matches_errors(
  result : Output,
  source : String,
  expected : Array[Expected],
) -> Bool raise {
  let report : Check = @json.from_json(@json.parse(result.stdout))
  let valid = expected.is_empty()
  if report.version != 1 ||
    result.status != (if valid { 0 } else { 1 }) ||
    report.status != (if valid { "success" } else { "failure" }) ||
    report.summary.moon_errors != 0 ||
    report.summary.diagnostic_errors != expected.length() {
    return false
  }
  let actual = []
  for diagnostic in report.diagnostics {
    if diagnostic.level == "error" {
      guard diagnostic.path == source &&
        diagnostic.loc.split_once(":") is Some((line, _)) else {
        return false
      }
      actual.push(Expected::{
        code: diagnostic.error_code,
        line: @string.parse_int(line),
      })
    }
  }
  actual.sort()
  let wanted = expected.copy()
  wanted.sort()
  actual == wanted
}

///|
fn check_compile_fail(target : String) -> Unit raise {
  let fixtures = glob("tests/compile_fail/*.mbt.txt")
  guard !fixtures.is_empty() else {
    fail("型エラーの検査対象がありません。")
  }
  temporary(root => {
    copy_sources(root)
    let probe = "\{root}/compile_probe"
    let source = "\{probe}/fixture.mbt"
    let args = [
      "moon", "-C", root, "check", "--target", target, "--json", "--no-mbti", "--frozen",
    ]
    for fixture in fixtures {
      let name = fixture.strip_suffix(".mbt.txt").unwrap()
      guard @json.parse(read("\{name}.json"))
        is {
          "package": String(manifest),
          "valid_source": String(valid),
          "errors": errors,
          ..
        } else {
        fail("\{name}: 型エラーの期待値が不正です。")
      }
      let expected : Array[Expected] = @json.from_json(errors)
      guard !expected.is_empty() else {
        fail("\{name}: 期待する型エラーがありません。")
      }
      write("\{probe}/moon.pkg", manifest)
      write(source, valid)
      let baseline = execute(args)
      guard matches_errors(baseline, source, []) else {
        fail(
          "\{name}: 正しいコードの検査に失敗しました。\n\{baseline.stdout}",
        )
      }
      write(source, read(fixture))
      let result = execute(args, allow_failure=true)
      guard matches_errors(result, source, expected) else {
        fail(
          "\{name}: 想定した型エラーと一致しません。\n\{result.stdout}\{result.stderr}",
        )
      }
    }
    println(
      "\{target}: 誤用例\{fixtures.length()}件の型エラーを確認しました。",
    )
  })
}
