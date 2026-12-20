import assert from "node:assert/strict";
import { mkdtempSync, mkdirSync, readFileSync, rmSync, statSync, symlinkSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import * as wasi from "@bytecodealliance/preview2-shim";
import * as deniedFs from "@bytecodealliance/jco-std/wasi/0.2.x/node/24.x.x/fs/host";

const root = dirname(dirname(fileURLToPath(import.meta.url)));
const languages = ["rust", "typescript"];
const expectedText = "Crystariumからこんにちは。\nRust / TypeScript\n";
const directory = mkdtempSync(join(tmpdir(), "crystarium-wasm-poc-"));
const workspace = join(directory, "workspace");
const outsideFile = join(directory, "secret.txt");
const events = [];
const results = [];
const observations = [];

function filesystemProvider() {
  return {
    ...deniedFs,
    readFile(file, options) {
      if (file.tag !== "path" || file.val.tag !== "text" ||
          file.val.val !== "/workspace/note.txt" || (options.flag !== undefined && options.flag !== "r")) {
        return {
          tag: "err",
          val: { name: "Error", code: "EACCES", message: "file access denied" },
        };
      }
      return { tag: "ok", val: readFileSync(join(workspace, "note.txt")) };
    },
  };
}

function componentImports() {
  const filesystem = wasi.filesystem.createFilesystem({ preopens: { "/workspace": workspace } });
  const imports = {};
  for (const [family, interfaces] of Object.entries({ ...wasi, filesystem })) {
    for (const [name, implementation] of Object.entries(interfaces)) {
      if (typeof implementation !== "object") continue;
      const kebabName = name.replace(/[A-Z]/g, (letter) => `-${letter.toLowerCase()}`);
      imports[`wasi:${family}/${kebabName}`] = implementation;
    }
  }
  imports["wasi:cli/environment"] = {
    getArguments: () => [],
    getEnvironment: () => [],
    initialCwd: () => "/workspace",
  };
  imports["crystarium:poc/host"] = { recordEvent: (message) => events.push(message) };
  imports["jco:node/fs"] = filesystemProvider();
  return imports;
}

async function loadComponent(language, imports = componentImports()) {
  const output = join(root, "dist", language);
  const { instantiate } = await import(pathToFileURL(join(output, "plugin.js")));
  return instantiate(
    (name) => WebAssembly.compile(readFileSync(join(output, name))),
    imports,
  );
}

function verifyDenied(component, path) {
  assert.throws(() => component.readText(path), (error) => {
    assert.equal(typeof error.payload, "string");
    assert.ok(error.payload.length > 0);
    return true;
  }, `ungranted path was readable: ${path}`);
}

try {
  mkdirSync(workspace);
  writeFileSync(join(workspace, "note.txt"), expectedText);
  writeFileSync(outsideFile, "outside the granted workspace");
  symlinkSync(outsideFile, join(workspace, "outside-link.txt"));
  wasi.sockets._denyDnsLookup();
  wasi.sockets._denyTcp();
  wasi.sockets._denyUdp();

  const components = new Map();
  for (const language of languages) {
    components.set(language, await loadComponent(language));
  }
  const ungrantedImports = componentImports();
  ungrantedImports["jco:node/fs"] = deniedFs;
  const ungrantedTypescript = await loadComponent("typescript", ungrantedImports);
  assert.throws(() => ungrantedTypescript.readText("/workspace/note.txt"), (error) => {
    assert.match(error.payload, /requires an explicitly configured filesystem host provider/);
    return true;
  });
  const completed = Promise.withResolvers();
  const timeout = setTimeout(() => completed.reject(new Error("Crystarium did not finish within 30 seconds")), 30_000);
  globalThis.crystariumPoc = {
    start: (language) => components.get(language).start(),
    stop: (language) => components.get(language).stop(),
    read(language, path) {
      const component = components.get(language);
      const text = component.readText(path);
      assert.equal(text, expectedText);
      for (const deniedPath of [outsideFile, "/workspace/../secret.txt", "/workspace/outside-link.txt"]) {
        verifyDenied(component, deniedPath);
      }
      results.push({ language, read: "passed", deniedPaths: 3, componentBytes: statSync(join(root, "dist", `${language}.wasm`)).size });
      return text;
    },
    observe: (text) => observations.push(text),
    finish: () => completed.resolve(),
  };
  try {
    await import(pathToFileURL(join(root, "dist/crystarium.js")));
    await completed.promise;
  } finally {
    clearTimeout(timeout);
    delete globalThis.crystariumPoc;
  }
  assert.deepEqual(results.map((result) => result.language), languages);
  assert.deepEqual(observations, languages.map(() => expectedText));
  assert.deepEqual(events, languages.flatMap((language) => [`${language}:start`, `${language}:stop`]));
  const report = { measuredAt: new Date().toISOString(), node: process.version, results, events, consumerActivations: observations.length, missingFilesystemProvider: "denied" };
  writeFileSync(join(root, "dist/results.json"), JSON.stringify(report, null, 2) + "\n");
  for (const result of results) {
    console.log(`${result.language}: ファイル読み込み・範囲外3件の拒否・起動終了に成功（${result.componentBytes} bytes）`);
  }
  console.log(`Crystariumの設定更新でRustからTypeScriptに切り替え、利用側が${observations.length}回起動しました。`);
  console.log("TypeScriptはファイルの提供機能を渡さなければ読み取りを拒否しました。");
} finally {
  rmSync(directory, { recursive: true, force: true });
}
