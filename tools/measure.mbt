///|
extern "js" fn source_digest(paths : FixedArray[String]) -> String =
  #| paths => {
  #|   const fs = process.getBuiltinModule("node:fs");
  #|   const hash = process.getBuiltinModule("node:crypto").createHash("sha256");
  #|   for (const path of paths) hash.update(path).update(fs.readFileSync(path));
  #|   return hash.digest("hex");
  #| }

///|
extern "js" fn timestamp() -> String =
  #| () => new Date().toISOString()

///|
extern "js" fn system() -> String =
  #| () => {
  #|   const os = process.getBuiltinModule("node:os");
  #|   return `${os.type()}-${os.release()}-${os.arch()}`;
  #| }

///|
fn validate_measurements(rows : Array[Json]) -> Unit raise {
  let expected : Map[(String, Int32), Unit] = Map([])
  for count in [10, 50, 100] {
    for
      name in [
        "register_chain", "emit", "emit_first_receiver", "replace_chain", "close_chain",
      ] {
      expected[(name, count)] = ()
    }
  }
  expected[("plugin_wait", 1)] = ()
  for count in [100, 200, 300, 400, 500, 600] {
    expected[("repeated_cycles_memory", count)] = ()
  }
  for row in rows {
    guard row is { "metric": String(metric), "count": count, .. } else {
      fail("測定結果の形式が不正です。")
    }
    let key = (metric, @json.from_json(count))
    guard expected.contains(key) else {
      fail("重複または予定外の測定です: \{row.stringify()}")
    }
    expected.remove(key)
    if metric == "repeated_cycles_memory" {
      guard row is { "memory_bytes": Number(size, ..), .. } && size > 0.0 else {
        fail("メモリの測定値を取得できませんでした。")
      }
    }
  }
  guard expected.is_empty() else {
    fail("予定した測定をすべて完了していません。")
  }
}

///|
fn measurements(target : String) -> Json raise {
  let built = execute([
    "moon", "run", "benchmarks/lifecycle", "--target", target, "--release", "--build-only",
    "--deny-warn",
  ])
  guard @json.parse(built.stdout) is { "artifacts_path": [String(path)], .. } else {
    fail("測定用の実行ファイルを特定できませんでした。")
  }
  let (args, kind) = if target == "js" {
    (["node", "--expose-gc", path], "node_heap_after_gc")
  } else {
    (["moonrun", path], "wasm_linear_memory_capacity")
  }
  let host = execute([args[0], "--version"]).stdout.trim().to_owned()
  let rows = []
  for line in execute(args).stdout.split("\n") {
    if line.has_prefix("{") {
      rows.push(@json.parse(line.to_owned()))
    }
  }
  validate_measurements(rows)
  {
    "target": Json::string(target),
    "host": Json::string(host),
    "memory_kind": Json::string(kind),
    "measurements": Json::array(rows),
  }
}

///|
fn measure(output : String) -> Unit raise {
  let sources = glob("{adapters,benchmarks,core}/**/{*.mbt,moon.pkg}")
  let digest = source_digest(FixedArray::from_array([..sources, "moon.mod"]))
  let compiler = execute(["moon", "version", "--all"]).stdout.trim().to_owned()
  let result : Json = {
    "measured_at": Json::string(timestamp()),
    "source_sha256": Json::string(digest),
    "system": Json::string(system()),
    "compiler": Json::string(compiler),
    "runs": [measurements("js"), measurements("wasm")],
  }
  write(output, result.stringify(indent=2) + "\n")
  println(
    "両ターゲットで各22件の測定を完了しました: \{output}",
  )
}
