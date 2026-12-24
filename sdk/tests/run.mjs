#!/usr/bin/env node
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import {
  mkdirSync,
  readFileSync,
  rmSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import * as wasi from "@bytecodealliance/preview2-shim";

const sdkDir = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const buildDir = join(sdkDir, ".build");
const expectedText = "Crystariumからこんにちは。\nRust / TypeScript / Python\n";
const expectedLanguages = ["rust", "typescript", "python"];
const expectedEvents = [
  "rust:start", "rust:stop",
  "typescript:start", "typescript:stop",
  "python:start", "python:stop",
];
const deniedPaths = [
  "/workspace/../secret.txt",
  "/workspace/outside-link.txt",
  "/workspace/other.txt",
];

function componentReport(report, expectedProfile) {
  assert.equal(report.profile, expectedProfile);
  assert.deepEqual(report.languages, expectedLanguages);
  assert.equal(report.expectedText, expectedText);
  assert.deepEqual(report.observations, Array(3).fill(expectedText));
  assert.deepEqual(
    report.reads,
    expectedLanguages.map((language) => ({ language, text: expectedText })),
  );
  assert.deepEqual(report.events, expectedEvents);
  assert.deepEqual(
    report.deniedChecks.map(({ language, path }) => ({ language, path })),
    expectedLanguages.flatMap((language) => deniedPaths.map((path) => ({ language, path }))),
  );
  assert.ok(report.deniedChecks.every(({ denied }) => denied === true));
}

function lastJsonLine(text) {
  const lines = text.trim().split(/\r?\n/).filter((line) => line.trim().length > 0);
  if (lines.length === 0) throw new Error("no output to parse");
  return JSON.parse(lines.at(-1));
}

async function checkWorkspaceDelegation() {
  const manifest = JSON.parse(readFileSync(join(buildDir, "hybrid/manifest.json"), "utf8"));
  const marker = "workspace-capability-marker";
  const markerPath = "/workspace/note.txt";
  const deniedPath = "/workspace/denied.txt";
  wasi.sockets._denyDnsLookup();
  wasi.sockets._denyTcp();
  wasi.sockets._denyUdp();
  for (const language of expectedLanguages) {
    const plugin = manifest.plugins.find((entry) => entry.id === language);
    const allowed = new Set(plugin.imports.map((name) => name.split("@")[0]));
    const filesystem = wasi.filesystem.createFilesystem({ preopens: {} });
    const imports = {};
    for (const [family, interfaces] of Object.entries({ ...wasi, filesystem })) {
      for (const [name, implementation] of Object.entries(interfaces)) {
        if (typeof implementation !== "object") continue;
        const key = `wasi:${family}/${name.replace(/[A-Z]/g, (letter) => `-${letter.toLowerCase()}`)}`;
        if (allowed.has(key)) imports[key] = implementation;
      }
    }
    if (allowed.has("wasi:cli/environment")) {
      imports["wasi:cli/environment"] = {
        getArguments: () => [],
        getEnvironment: () => [],
        initialCwd: () => "/",
      };
    }
    if (allowed.has("wasi:cli/exit")) {
      imports["wasi:cli/exit"] = {
        exit() {
          throw new Error("plugin requested exit");
        },
        exitWithCode() {
          throw new Error("plugin requested exit");
        },
      };
    }
    const observedPaths = [];
    imports["crystarium:sdk/workspace"] = {
      readText(path) {
        observedPaths.push(path);
        return path === markerPath
          ? { tag: "ok", val: marker }
          : { tag: "err", val: `path is not readable: ${path}` };
      },
    };
    const output = join(buildDir, "hybrid/components", language);
    const module = await import(pathToFileURL(join(output, "plugin.js")).href);
    const instance = await module.instantiate(
      (name) => WebAssembly.compile(readFileSync(join(output, name))),
      imports,
    );
    const api = instance[`${language}Api`];
    assert.ok(api, `${language} interface is missing`);
    assert.equal(
      api.readText(markerPath),
      marker,
      `${language} did not use the host workspace capability`,
    );
    assert.deepEqual(observedPaths, [markerPath], `${language} did not forward the requested path`);
    assert.throws(
      () => api.readText(deniedPath),
      (error) => typeof error?.payload === "string" && error.payload.includes("path is not readable"),
      `${language} did not propagate a workspace error`,
    );
  }
  console.log("workspace capability delegation passed for all three plugins");
}

function runHybrid() {
  const stdout = execFileSync(process.execPath, [join(buildDir, "hybrid/host.mjs")], {
    cwd: join(buildDir, "hybrid"),
    encoding: "utf8",
    timeout: 60_000,
  });
  const report = lastJsonLine(stdout);
  componentReport(report, "hybrid");
  assert.equal(report.workspaceReadOnly, true);
  return report;
}

function runWasmOnly() {
  const stdout = execFileSync(
    join(buildDir, "native-embedded/crystarium-native-embedded"),
    ["--component", join(buildDir, "wasm-only/app.wasm")],
    { cwd: tmpdir(), encoding: "utf8", timeout: 60_000 },
  );
  const report = lastJsonLine(stdout);
  componentReport(report, "wasm-only");
  return report;
}

function runNative() {
  const stdout = execFileSync(join(buildDir, "native-embedded/crystarium-native-embedded"), [], {
    cwd: tmpdir(),
    encoding: "utf8",
    timeout: 60_000,
  });
  const report = lastJsonLine(stdout);
  componentReport(report, "wasm-only");
  return report;
}

async function main() {
  const composedWit = readFileSync(join(buildDir, "wasm-only/app.wit"), "utf8");
  assert.ok(!/import\s+crystarium:sdk\//.test(composedWit), "wasm-only still imports a plugin");
  assert.ok(/export\s+run\s*:/.test(composedWit), "wasm-only does not export run");
  const reportDir = join(buildDir, "reports");
  rmSync(reportDir, { recursive: true, force: true });
  mkdirSync(reportDir, { recursive: true });
  await checkWorkspaceDelegation();
  const reports = {
    hybrid: runHybrid(),
    "wasm-only": runWasmOnly(),
    "native-embedded": runNative(),
  };
  for (const [name, report] of Object.entries(reports)) {
    writeFileSync(join(reportDir, `${name}.json`), `${JSON.stringify(report, null, 2)}\n`);
  }
  for (const [name, report] of Object.entries(reports)) {
    console.log(
      `${name}: ${report.observations.length} provider activations, ` +
      `${report.deniedChecks.length} denied reads, ${report.events.length} lifecycle events`,
    );
  }
  console.log("all three distribution profiles passed");
}

await main();
