///|
#derive(FromJson)
priv struct Proof {
  result : String
  summary : Map[String, Int32]
  failures : Array[Json]
}

///|
fn verify_proofs(build : String) -> Unit raise {
  // moon prove also succeeds when proof_enabled is absent and a package is skipped.
  for
    name in [
      "core/identity/identity", "internal/policy/policy", "tests/context_paradigm/context_paradigm",
    ] {
    let file = "\{build}/verif/\{name}.proof.json"
    guard exists(file) else {
      fail(
        "\{name}: 証明結果がありません。proof_enabled を確認してください。",
      )
    }
    let proof : Proof = @json.from_json(@json.parse(read(file)))
    guard proof.result == "success" &&
      proof.failures.is_empty() &&
      proof.summary.get_or_default("valid", 0) > 0 &&
      proof.summary.iter().all(pair => pair.0 == "valid" || pair.1 == 0) else {
      fail(
        "\{name}: 証明が完了していません: \{@json.to_json(proof.summary).stringify()}",
      )
    }
  }
}

///|
fn check_proofs() -> Unit raise {
  temporary(build => {
    let result = execute([
      "moon", "prove", "--frozen", "--deny-warn", "--target-dir", build,
    ])
    verify_proofs(build)
    println(result.stdout + result.stderr)
  })
}
