///|
fn mutation_report(mutants : Array[Json], count : Int32) -> Json {
  let total = @json.to_json(count)
  {
    "schema": 4,
    "execution": "completed",
    "target": "js",
    "selection": { "selected": total, "classified": total },
    "summary": {
      "killed": total,
      "survived": 0,
      "timeout": 0,
      "unviable": 0,
      "reused": 0,
    },
    "mutants": Json::array(mutants),
  }
}

///|
test "a nonempty, complete mutation run must match the requested target and selection" {
  let killed : Json = {
    "path": "sample.mbt",
    "group": "boundary",
    "outcome": "KILLED",
    "reused": false,
    "killed_by": [{ "filename": "sample_test.mbt" }],
  }
  let report = mutation_report([killed], 1)
  verify_mutations(report, "js", "sample.mbt", "boundary")
  assert_true(
    rejected(() => verify_mutations(report, "wasm", "sample.mbt", "boundary")),
  )
  assert_true(
    rejected(() => verify_mutations(report, "js", "other.mbt", "boundary")),
  )
  assert_true(
    rejected(() => verify_mutations(report, "js", "sample.mbt", "boolean")),
  )
  for incomplete in [mutation_report([], 0), mutation_report([killed], 2)] {
    assert_true(
      rejected(() => {
        verify_mutations(incomplete, "js", "sample.mbt", "boundary")
      }),
    )
  }
}

///|
test "a perfect summary cannot mask a surviving, untested or reused mutation" {
  for
    (outcome, reused, failures) in [
      ("SURVIVED", false, 0),
      ("TIMEOUT", false, 0),
      ("UNVIABLE", false, 0),
      ("KILLED", false, 0),
      ("KILLED", true, 1),
    ] {
    let mutant : Json = {
      "path": "sample.mbt",
      "group": "boundary",
      "outcome": Json::string(outcome),
      "reused": @json.to_json(reused),
      "killed_by": Json::array(
        Array::make(failures, { "filename": "sample_test.mbt" }),
      ),
    }
    let report = mutation_report([mutant], 1)
    assert_true(
      rejected(() => verify_mutations(report, "js", "sample.mbt", "boundary")),
    )
  }
}

///|
test "measurements require all distinct metric/count pairs and positive memory" {
  let rows : Array[Json] = [{ "metric": "plugin_wait", "count": 1 }]
  for
    name in [
      "register_chain", "emit", "emit_first_receiver", "replace_chain", "close_chain",
    ] {
    for count in [10, 50, 100] {
      rows.push({ "metric": Json::string(name), "count": @json.to_json(count) })
    }
  }
  for count in [100, 200, 300, 400, 500, 600] {
    rows.push({
      "metric": "repeated_cycles_memory",
      "count": @json.to_json(count),
      "memory_bytes": 1024,
    })
  }
  validate_measurements(rows)
  ignore(rows.pop())
  assert_true(rejected(() => validate_measurements(rows)))
  rows.push(rows[0])
  assert_true(rejected(() => validate_measurements(rows)))
  rows[21] = {
    "metric": "repeated_cycles_memory",
    "count": 600,
    "memory_bytes": 0,
  }
  assert_true(rejected(() => validate_measurements(rows)))
}
