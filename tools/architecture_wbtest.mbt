///|
test "only the engine connects the public API to policy" {
  for source in ["", "internal/engine"] {
    for
      dest in [
        "core/identity", "core/dependency", "core/event", "core/lifecycle", "core/service",
      ] {
      assert_true(allowed(source, dest))
    }
    for dest in ["loader", "adapters/async_driver", "extensions/commands"] {
      assert_false(allowed(source, dest))
    }
  }
  assert_true(allowed("", "internal/engine"))
  assert_false(allowed("internal/engine", ""))
  assert_true(allowed("internal/engine", "internal/policy"))
  assert_false(allowed("", "internal/policy"))
  assert_false(allowed("internal/policy", "core/identity"))
}

///|
test "core domains can depend only on identity, which has no dependencies" {
  assert_true(allowed("core/event", "core/identity"))
  assert_false(allowed("core/event", "core/service"))
  assert_false(allowed("core/service", "internal/engine"))
  assert_false(allowed("core/identity", "core/dependency"))
  assert_false(allowed("core/identity", "core/identity/subpackage"))
}

///|
test "extensions and examples use the public boundary" {
  for source in ["loader", "extensions/commands"] {
    assert_true(allowed(source, ""))
    assert_false(allowed(source, "core/lifecycle"))
    assert_false(allowed(source, "adapters/async_driver"))
  }
  for source in ["examples/reload", "benchmarks/lifecycle", "poc/example"] {
    for dest in ["", "adapters/async_driver", "loader"] {
      assert_true(allowed(source, dest))
    }
    assert_false(allowed(source, "internal/engine"))
  }
}

///|
test "drivers and test support are not interchangeable" {
  let driver = "adapters/async_driver"
  let support = "test_support/manual_driver"
  assert_true(allowed(driver, "core/lifecycle"))
  assert_false(allowed(driver, ""))
  assert_false(allowed("another/package", support))
  assert_true(allowed(support, driver))
  assert_true(allowed("tests/integration", support))
}

///|
fn sample_graph() -> Graph {
  {
    version: 3,
    status: "success",
    target: "js",
    root: [0, 1, 2],
    nodes: [
      { rel: "core/event", },
      { rel: "core/identity", },
      { rel: "core/service", },
      { rel: "other", },
    ],
    edges: [
      { from: 0, to: 1, kinds: ["source"], },
      { from: 0, to: 2, kinds: ["blackbox-test", "whitebox-test"], },
      { from: 0, to: 3, kinds: ["source"], },
    ],
  }
}

///|
test "only local production imports count, including imports shared with tests" {
  let graph = sample_graph()
  check_graph(graph, "js")
  graph.edges.push({ from: 0, to: 2, kinds: ["blackbox-test", "source"], })
  assert_true(rejected(() => check_graph(graph, "js")))
}

///|
test "empty, malformed and mismatched dependency graphs fail closed" {
  let graph = sample_graph()
  assert_true(rejected(() => check_graph({ ..graph, edges: [], }, "js")))
  assert_true(rejected(() => check_graph({ ..graph, root: [], }, "js")))
  assert_true(rejected(() => check_graph(graph, "wasm")))
  assert_true(rejected(() => check_graph({ ..graph, version: 4, }, "js")))
  graph.edges.push({ from: 0, to: 2, kinds: ["unexpected"], })
  assert_true(rejected(() => check_graph(graph, "js")))
}
