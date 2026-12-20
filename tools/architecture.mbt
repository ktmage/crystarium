///|
#derive(FromJson)
priv struct Package {
  rel : String
}

///|
#derive(FromJson)
priv struct Import {
  from : Int32
  to : Int32
  kinds : Array[String]
}

///|
#derive(FromJson)
priv struct Graph {
  version : Int32
  status : String
  target : String
  root : Array[Int32]
  nodes : Array[Package]
  edges : Array[Import]
}

///|
fn allowed(source : String, dest : String) -> Bool {
  if dest.has_prefix("test_support/") &&
    !source.has_prefix("test_support/") &&
    !source.has_prefix("tests/") {
    return false
  }
  let contract = dest
    is ("core/identity"
    | "core/dependency"
    | "core/service"
    | "core/event"
    | "core/lifecycle")
  match source {
    "" => contract || dest == "internal/engine"
    "internal/engine" => contract || dest == "internal/policy"
    "internal/policy" | "core/identity" => false
    "loader" | "extensions/commands" => dest == ""
    "adapters/async_driver" => dest == "core/lifecycle"
    "test_support/manual_driver" =>
      dest is ("core/lifecycle" | "adapters/async_driver")
    _ if source.has_prefix("core/identity/") => false
    _ if source.has_prefix("core/") =>
      dest == "core/identity" || dest.has_prefix("core/identity/")
    _ if source.has_prefix("examples/") ||
      source.has_prefix("benchmarks/") ||
      source.has_prefix("poc/") =>
      dest is ("" | "adapters/async_driver" | "loader")
    _ => true
  }
}

///|
fn check_graph(graph : Graph, target : String) -> Unit raise {
  guard graph.version == 3 &&
    graph.status == "success" &&
    graph.target == target else {
    fail("moon tree の出力形式か対象が異なります。")
  }
  let mut checked = 0
  for edge in graph.edges {
    guard !edge.kinds.is_empty() &&
      edge.kinds
      .iter()
      .all(kind => kind is ("source" | "blackbox-test" | "whitebox-test")) &&
      edge.from >= 0 &&
      edge.from < graph.nodes.length() &&
      edge.to >= 0 &&
      edge.to < graph.nodes.length() else {
      fail("moon tree の依存関係が不正です。")
    }
    // An import shared by production and tests is still a production edge.
    if !edge.kinds.contains("source") ||
      !graph.root.contains(edge.from) ||
      !graph.root.contains(edge.to) {
      continue
    }
    let source = graph.nodes[edge.from]
    let dest = graph.nodes[edge.to]
    guard allowed(source.rel, dest.rel) else {
      fail(
        "許可されていない依存です: ./\{source.rel} -> ./\{dest.rel}",
      )
    }
    checked += 1
  }
  guard checked > 0 else {
    fail("製品コードの依存関係がありません。")
  }
}

///|
fn check_architecture(target : String) -> Unit raise {
  let result = execute([
    "moon", "tree", "--package", "--json", "--target", target,
  ])
  check_graph(@json.from_json(@json.parse(result.stdout)), target)
  println(
    "\{target}: パッケージ間の依存方向を確認しました。",
  )
}
