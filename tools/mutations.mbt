///|
fn verify_mutations(
  report : Json,
  target : String,
  path : String,
  group : String,
) -> Unit raise {
  guard report
    is {
      "schema": 4,
      "execution": "completed",
      "target": String(actual),
      "selection": { "selected": selected, "classified": classified, .. },
      "summary": {
        "killed": killed,
        "survived": 0,
        "timeout": 0,
        "unviable": 0,
        "reused": 0,
        ..
      },
      "mutants": Array(mutants),
      ..
    } &&
    actual == target &&
    !mutants.is_empty() &&
    selected == @json.to_json(mutants.length()) &&
    selected == classified &&
    selected == killed else {
    fail("\{target}: \{path} の変異が全件検出されていません。")
  }
  for mutant in mutants {
    guard mutant
      is {
        "path": String(file),
        "group": String(operator),
        "outcome": "KILLED",
        "reused": false,
        "killed_by": [_, ..],
        ..
      } &&
      path == file &&
      group == operator else {
      fail("想定外の変異結果です: \{mutant.stringify()}")
    }
  }
}

///|
fn check_mutations(target : String) -> Unit raise {
  for
    (path, group) in [
      ("core/identity/identifiers.mbt", "boundary"),
      ("loader/entries.mbt", "boolean"),
    ] {
    temporary(dir => {
      // Keep human-readable reports but never validate output from a previous run.
      let report = "\{dir}/report.json"
      let output = "_build/turtles-\{target}/\{group}"
      let result = execute(
        [
          "turtles", "--target", target, "--file", path, "--operators", group, "--timeout",
          "120", "--fail-under", "100", "--output-dir", output, "--json", report,
        ],
        timeout=600000,
      )
      guard exists(report) else {
        fail(
          "turtles の新しい結果がありません。\n\{result.stdout}\{result.stderr}",
        )
      }
      verify_mutations(@json.parse(read(report)), target, path, group)
      println(
        "\{target}: \{path} (\{group}): 全件検出。\{output}/report.json",
      )
    })
  }
}
