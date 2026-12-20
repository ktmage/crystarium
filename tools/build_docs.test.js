"use strict";

const assert = require("node:assert/strict");
const { spawnSync } = require("node:child_process");
const fs = require("node:fs");
const { tmpdir } = require("node:os");
const { dirname, join } = require("node:path");
const { test } = require("node:test");

const ROOT = join(__dirname, "..");
const SPEC = "docs/external-spec.md";
const LOCAL = ".docs/crystarium/local/外部仕様書_Crystarium.md";

function checkout(t) {
  const temp = fs.mkdtempDisposableSync(join(tmpdir(), "crystarium-docs-"));
  t.after(() => temp.remove());
  const file = name => join(temp.path, name);
  const read = name => fs.readFileSync(file(name), "utf8");
  function write(name, contents) {
    fs.mkdirSync(dirname(file(name)), { recursive: true });
    fs.writeFileSync(file(name), contents);
  }

  // Simulate a checkout without local notes or generated HTML.
  for (const source of [
    "tools/build_docs.js", "tools/vendor/marked.cjs", "site/index.html",
    "site/assets/style.css", "site/assets/docs.css", "site/assets/docs.js",
    SPEC, "docs/manifest.json", "examples/clock/moon.pkg",
    "examples/clock/main.mbt", "examples/reload/main.mbt", "pkg.generated.mbti",
    "internal/engine/pkg.generated.mbti", "loader/pkg.generated.mbti",
    "extensions/commands/pkg.generated.mbti", "adapters/async_driver/pkg.generated.mbti",
    ...fs.globSync("core/*/pkg.generated.mbti", { cwd: ROOT }),
  ]) {
    write(source, fs.readFileSync(join(ROOT, source)));
  }

  function build(args = [], expectedError) {
    const result = spawnSync(process.execPath, ["tools/build_docs.js", ...args], {
      cwd: temp.path, encoding: "utf8", timeout: 15000,
    });
    if (result.error) throw result.error;
    assert.equal(result.signal, null);
    if (expectedError) {
      assert.notEqual(result.status, 0);
      assert.ok(result.stderr.includes(expectedError), result.stderr);
    } else {
      assert.equal(result.status, 0, result.stderr);
    }
  }
  return { file, read, write, build };
}

test("only the spec is rendered and all pages are reproducible", t => {
  const { file, read, write, build } = checkout(t);
  write("docs/internal-spec.md", "## Not for the site\n");
  build();
  build(["--check"]);
  const { pages } = JSON.parse(read("docs/manifest.json"));
  assert.deepEqual(fs.readdirSync(file("site/docs")).sort(), pages.map(p => `${p.slug}.html`).sort());
  for (const { slug, section } of pages) {
    const html = read(`site/docs/${slug}.html`);
    assert.equal(html.match(/<h1 /g)?.length, 1);
    assert.ok(html.includes(`${section}</h1>`));
    assert.doesNotMatch(html, /Not for the site/);
  }
  write("site/docs/internal-spec.html", "stale");
  build(["--check"], "生成対象外");
});

test("only an explicit local build updates the snapshot", t => {
  const { file, read, write, build } = checkout(t);
  const before = read(SPEC);
  write(LOCAL, before + "\n```text\n## Not a page\n```\n\n[API](#operation)\n");
  build([], "--from-local");
  build(["--check"], "--from-local");
  assert.equal(read(SPEC), before);
  build(["--from-local"]);
  assert.deepEqual(fs.readFileSync(file(SPEC)), fs.readFileSync(file(LOCAL)));
  const html = read("site/docs/compatibility.html");
  assert.ok(html.includes("## Not a page"));
  assert.ok(html.includes('href="operation.html#operation"'));
  build(["--check"]);
});

test("rejects unmapped sections, ambiguous IDs and nonpublic links", t => {
  const { read, write, build } = checkout(t);
  const original = read(SPEC);
  for (const [extra, message] of [
    ["## New page", "manifest.json"],
    ["### Operation", "重複"],
    ["[Missing](#missing-target)", "参照する節がありません"],
    ["[Private](internal-spec.md)", "公開対象外"],
  ]) {
    write(SPEC, `${original}\n${extra}\n`);
    build([], message);
  }
});

test("API and example drift block local publication", t => {
  const { read, write, build } = checkout(t);
  const before = read(SPEC);
  for (const [original, changed, message] of [
    ["Runtime::new(Driver)", "Runtime::new(Unit)", "公開 API の差分"],
    ['install(fixed_clock, "12:00")', 'install(fixed_clock, "15:00")', "実行例"],
  ]) {
    write(LOCAL, before.replaceAll(original, changed));
    build(["--from-local"], message);
    assert.equal(read(SPEC), before);
  }
});

test("asset URLs change with their contents", t => {
  const { read, write, build } = checkout(t);
  const cssUrl = () => read("site/docs/runtime.html").match(/docs\.css\?v=[0-9a-f]{10}/)[0];
  build();
  const before = cssUrl();
  write("site/assets/docs.css", "/* changed */\n");
  build();
  assert.notEqual(cssUrl(), before);
});
