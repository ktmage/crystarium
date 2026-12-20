///|
fn rejected(f : () -> Unit raise) -> Bool {
  try {
    f()
    false
  } catch {
    _ => true
  }
}

///|
test "expected test count requires exactly one complete and passing run" {
  let outline =
    #|   1. sample/core sample_test.mbt:2 index=0 name="first"
    #|   2. sample/core sample_test.mbt:8 index=1 name="second"
  let passed = "Total tests: 2, passed: 2, failed: 0.\n"
  assert_eq(verify_counts(outline, passed), 2)
  for
    result in [
      "",
      passed + passed,
      "Total tests: 1, passed: 1, failed: 0.",
      "Total tests: 2, passed: 1, failed: 1.",
      "Total tests: 2, passed: 1, failed: 0.",
    ] {
    assert_true(rejected(() => ignore(verify_counts(outline, result))))
  }
  assert_true(
    rejected(() => {
      ignore(verify_counts("", "Total tests: 0, passed: 0, failed: 0."))
    }),
  )
}

///|
test "compile errors must be at the expected file, line and error code" {
  let stdout =
    #|{"version":1,"status":"failure","diagnostics":[
    #|  {"level":"error","error_code":29,"path":"fixture.mbt","loc":"3:3-3:26"}
    #|],"summary":{"moon_errors":0,"diagnostic_errors":1}}
  let result : Output = { status: 1, stdout, stderr: "", }
  let expected : Array[Expected] = [{ code: 29, line: 3, }]
  assert_true(matches_errors(result, "fixture.mbt", expected))
  assert_false(matches_errors(result, "other.mbt", expected))
  assert_false(matches_errors(result, "fixture.mbt", [{ code: 29, line: 4, }]))
  assert_false(matches_errors(result, "fixture.mbt", [{ code: 30, line: 3, }]))
  assert_false(matches_errors(result, "fixture.mbt", expected + expected))
  assert_false(
    matches_errors({ ..result, status: 0, }, "fixture.mbt", expected),
  )
  assert_false(matches_errors(result, "fixture.mbt", []))
}

///|
test "valid code requires a clean compiler run" {
  let stdout =
    #|{"version":1,"status":"success","diagnostics":[],"summary":{"moon_errors":0,"diagnostic_errors":0}}
  let result : Output = { status: 0, stdout, stderr: "", }
  assert_true(matches_errors(result, "fixture.mbt", []))
  assert_false(matches_errors({ ..result, status: 1, }, "fixture.mbt", []))
  assert_false(matches_errors(result, "fixture.mbt", [{ code: 29, line: 3, }]))
}

///|
test "each package needs its own proof report" {
  temporary(build => {
    let valid =
      #|{"result":"success","summary":{"valid":2},"failures":[]}
    write("\{build}/verif/core/identity/identity.proof.json", valid)
    assert_true(rejected(() => verify_proofs(build)))
    write("\{build}/verif/internal/policy/policy.proof.json", valid)
    assert_true(rejected(() => verify_proofs(build)))
    write(
      "\{build}/verif/tests/context_paradigm/context_paradigm.proof.json",
      valid,
    )
    verify_proofs(build)
  })
}

///|
test "zero goals, unresolved goals and contradictory proof reports are rejected" {
  temporary(build => {
    let identity = "\{build}/verif/core/identity/identity.proof.json"
    let policy = "\{build}/verif/internal/policy/policy.proof.json"
    let valid =
      #|{"result":"success","summary":{"valid":1},"failures":[]}
    write(policy, valid)
    write(
      "\{build}/verif/tests/context_paradigm/context_paradigm.proof.json",
      valid,
    )
    let reports : Array[Json] = [
      { "result": "success", "summary": { "valid": 0 }, "failures": [] },
      {
        "result": "success",
        "summary": { "valid": 1, "unknown": 1 },
        "failures": [],
      },
      {
        "result": "success",
        "summary": { "valid": 1, "timeout": 1 },
        "failures": [],
      },
      { "result": "success", "summary": { "valid": 1 }, "failures": [{}] },
      { "result": "failure", "summary": { "valid": 1 }, "failures": [] },
    ]
    for report in reports {
      write(identity, report.stringify())
      assert_true(rejected(() => verify_proofs(build)))
    }
  })
}

///|
test "a failed check cleans up its temporary workspace" {
  let dir = Ref("")
  assert_true(
    rejected(() => {
      temporary(path => {
        dir.val = path
        write("\{path}/example", "text")
        fail("test")
      })
    }),
  )
  assert_false(dir.val.is_empty())
  assert_false(exists(dir.val))
}
