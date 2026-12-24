#!/usr/bin/env node
import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import {
  accessSync,
  constants,
  cpSync,
  existsSync,
  mkdirSync,
  readFileSync,
  readdirSync,
  rmSync,
  statSync,
  writeFileSync,
} from "node:fs";
import { dirname, join, relative, resolve, sep } from "node:path";
import { fileURLToPath } from "node:url";

const sdkDir = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const repoDir = resolve(sdkDir, "..");
const buildDir = join(sdkDir, ".build");
const exampleDir = join(sdkDir, "examples/read-text");
const pluginIds = ["rust", "typescript", "python"];
const profiles = ["hybrid", "wasm-only", "native-embedded"];
// Host-owned policy: plugin packages cannot widen this set through their manifests.
const allowedPluginImports = new Set([
  "crystarium:sdk/workspace",
  "wasi:io/poll",
  "wasi:io/error",
  "wasi:io/streams",
  "wasi:cli/environment",
  "wasi:cli/exit",
  "wasi:cli/stdin",
  "wasi:cli/stdout",
  "wasi:cli/stderr",
  "wasi:cli/terminal-input",
  "wasi:cli/terminal-output",
  "wasi:cli/terminal-stdin",
  "wasi:cli/terminal-stdout",
  "wasi:cli/terminal-stderr",
]);
const rustPluginToolchain = process.env.RUST_PLUGIN_TOOLCHAIN ?? "1.94.0";
const rustNativeToolchain = process.env.RUST_NATIVE_TOOLCHAIN ?? "1.100.1";
const jco = join(sdkDir, "node_modules/.bin/jco");
const componentizePy = join(sdkDir, ".venv/bin/componentize-py");
const moon = process.env.MOON ?? "moon";

function log(message) {
  console.log(`[sdk] ${message}`);
}

function run(command, args, options = {}) {
  console.log(`+ ${command} ${args.join(" ")}`);
  return execFileSync(command, args, { cwd: repoDir, stdio: "inherit", ...options });
}

function capture(command, args, options = {}) {
  return execFileSync(command, args, {
    cwd: repoDir,
    encoding: "utf8",
    stdio: ["ignore", "pipe", "inherit"],
    ...options,
  });
}

function requireFile(path, message) {
  if (!existsSync(path)) throw new Error(`${message}: ${path}`);
}

function executable(path) {
  if (!existsSync(path)) return false;
  if (!statSync(path).isFile()) return false;
  try {
    accessSync(path, constants.X_OK);
    return true;
  } catch {
    return false;
  }
}

function findTool(envName, candidates, fallback) {
  if (process.env[envName]) return process.env[envName];
  for (const candidate of candidates) {
    if (executable(candidate)) return candidate;
  }
  try {
    return execFileSync("which", [fallback], { encoding: "utf8" }).trim();
  } catch {
    throw new Error(`${fallback} not found. See sdk/README.md for setup instructions.`);
  }
}

function getWac() {
  return findTool("WAC", [
    join(sdkDir, ".tools/wac/wac"),
    join(sdkDir, ".tools/wac"),
  ], "wac");
}

function parseProfile() {
  const index = process.argv.indexOf("--profile");
  if (index === -1) return "all";
  const value = process.argv[index + 1];
  if (value !== "all" && !profiles.includes(value)) {
    throw new Error(`unknown profile: ${value}`);
  }
  return value;
}

function stageContract(label) {
  const target = join(buildDir, "wit", label);
  rmSync(target, { recursive: true, force: true });
  mkdirSync(target, { recursive: true });
  cpSync(join(sdkDir, "contract"), target, { recursive: true });
  return target;
}

function buildApp() {
  log("building the MoonBit Crystarium application");
  const output = capture(moon, [
    "run",
    "sdk/examples/read-text/app",
    "--target",
    "js",
    "--release",
    "--build-only",
    "--deny-warn",
  ]);
  const artifacts = JSON.parse(output).artifacts_path;
  if (!Array.isArray(artifacts) || artifacts.length !== 1) {
    throw new Error("could not identify the MoonBit js artifact");
  }
  const source = readFileSync(resolve(repoDir, artifacts[0]), "utf8");
  if (/^\s*(import|export)\s/m.test(source)) {
    throw new Error("the generated application unexpectedly contains module syntax");
  }
  mkdirSync(buildDir, { recursive: true });
  writeFileSync(join(buildDir, "crystarium-app.source.js"), source);
  writeFileSync(join(buildDir, "crystarium-app.js"), `export function startCrystarium() {\n${source}\n}\n`);
}

function readPluginManifests() {
  const contract = readFileSync(join(sdkDir, "contract/plugin.wit"), "utf8");
  const contractPackage = /^package\s+([^;]+);/m.exec(contract)?.[1].trim();
  if (!contractPackage) throw new Error("cannot read the WIT package declaration");
  return pluginIds.map((id) => {
    const dir = join(exampleDir, "plugins", id);
    const manifestPath = join(dir, "crystarium.plugin.json");
    requireFile(manifestPath, `missing plugin manifest for ${id}`);
    const manifest = JSON.parse(readFileSync(manifestPath, "utf8"));
    if (manifest.id !== id) {
      throw new Error(`plugin id mismatch for ${id}: ${manifest.id}`);
    }
    if (manifest.contract !== contractPackage) {
      throw new Error(`${id} declares ${manifest.contract}, expected ${contractPackage}`);
    }
    if (!contract.includes(`world ${manifest.world} {`)) {
      throw new Error(`${id} references an unknown WIT world: ${manifest.world}`);
    }
    if (!contract.includes(`interface ${manifest.interface} {`)) {
      throw new Error(`${id} references an unknown WIT interface: ${manifest.interface}`);
    }
    const worldStart = contract.indexOf(`world ${manifest.world} {`);
    const worldEnd = contract.indexOf("\n}", worldStart);
    const worldExports = contract.slice(worldStart, worldEnd);
    if (!new RegExp(`export\\s+${escapeRegExp(manifest.interface)}\\s*;`).test(worldExports)) {
      throw new Error(`${id} world ${manifest.world} does not export ${manifest.interface}`);
    }
    if (!Array.isArray(manifest.imports) || !manifest.imports.every((value) => typeof value === "string")) {
      throw new Error(`${id} must declare an imports array`);
    }
    if (manifest.language === "rust") {
      const source = readFileSync(join(dir, "src/lib.rs"), "utf8");
      if (!source.includes(`world: "${manifest.world}"`)) {
        throw new Error(`${id} Rust source does not use manifest world ${manifest.world}`);
      }
    }
    return { id, dir, manifest };
  });
}

function escapeRegExp(value) {
  return value.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
}

function normalizeImportName(specifier) {
  return specifier.trim().split("@")[0].trim();
}

function componentImportNames(witText) {
  const imports = new Set();
  for (const match of witText.matchAll(/^\s*import\s+([^;]+);/gm)) {
    imports.add(normalizeImportName(match[1]));
  }
  return imports;
}

function validatePluginImports(manifest, witText) {
  const actual = componentImportNames(witText);
  const declared = new Set(manifest.imports.map(normalizeImportName));
  const unsupported = [...actual].filter((name) => name.startsWith("wasi:http/"));
  if (unsupported.length > 0) {
    throw new Error(`${manifest.id} imports unsupported HTTP interfaces: ${unsupported.join(", ")}`);
  }
  const outsidePolicy = [...actual].filter((name) => !allowedPluginImports.has(name));
  if (outsidePolicy.length > 0) {
    throw new Error(`${manifest.id} imports interfaces outside the host allowlist: ${outsidePolicy.join(", ")}`);
  }
  const undeclared = [...actual].filter((name) => !declared.has(name));
  const unused = [...declared].filter((name) => !actual.has(name));
  if (undeclared.length > 0 || unused.length > 0) {
    throw new Error(
      `${manifest.id} imports do not match its manifest` +
      (undeclared.length > 0 ? `; undeclared: ${undeclared.join(", ")}` : "") +
      (unused.length > 0 ? `; declared but unused: ${unused.join(", ")}` : ""),
    );
  }
  const packageName = manifest.contract.split("@")[0];
  const exportPattern = new RegExp(
    `^\\s*export\\s+${escapeRegExp(packageName)}/${escapeRegExp(manifest.interface)}@`,
    "m",
  );
  if (!exportPattern.test(witText)) {
    throw new Error(`${manifest.id} does not export ${packageName}/${manifest.interface}`);
  }
}

function buildPlugins(manifests) {
  log("building Rust, TypeScript, and Python Components");
  mkdirSync(join(buildDir, "components"), { recursive: true });
  for (const { id, dir, manifest } of manifests) {
    const wasm = join(buildDir, "components", `${id}.wasm`);
    if (manifest.language === "rust") {
      const manifestPath = join(dir, "Cargo.toml");
      const cargo = readFileSync(manifestPath, "utf8");
      const packageName = /^name\s*=\s*"([^"]+)"/m.exec(cargo)?.[1];
      if (!packageName) throw new Error(`cannot read package name from ${manifestPath}`);
      const artifact = `${packageName.replaceAll("-", "_")}.wasm`;
      run("rustup", [
        "run",
        rustPluginToolchain,
        "cargo",
        "build",
        "--manifest-path",
        manifestPath,
        "--target",
        "wasm32-wasip2",
        "--release",
        "--locked",
        "--target-dir",
        join(buildDir, "cargo-target"),
      ]);
      cpSync(join(buildDir, "cargo-target/wasm32-wasip2/release", artifact), wasm);
    } else if (manifest.language === "typescript") {
      const wit = stageContract("typescript");
      run(jco, [
        "componentize",
        join(dir, "plugin.ts"),
        "--wit",
        wit,
        "--world-name",
        manifest.world,
        "--disable",
        "all",
        "-o",
        wasm,
      ]);
    } else if (manifest.language === "python") {
      requireFile(componentizePy, "componentize-py is not installed in sdk/.venv");
      const wit = stageContract("python");
      run(componentizePy, [
        "-d",
        wit,
        "-w",
        manifest.world,
        "componentize",
        "-p",
        dir,
        "plugin",
        "--stub-wasi",
        "-o",
        wasm,
      ]);
    } else {
      throw new Error(`unsupported plugin language: ${manifest.language}`);
    }
    requireFile(wasm, `missing component after build: ${id}`);

    const witText = capture(jco, ["wit", wasm]);
    validatePluginImports(manifest, witText);
    writeFileSync(join(buildDir, "components", `${id}.wit`), witText);
    const packageDir = join(buildDir, "plugins", id);
    rmSync(packageDir, { recursive: true, force: true });
    mkdirSync(packageDir, { recursive: true });
    cpSync(join(dir, "crystarium.plugin.json"), join(packageDir, "crystarium.plugin.json"));
    cpSync(wasm, join(packageDir, "plugin.wasm"));
    cpSync(join(buildDir, "components", `${id}.wit`), join(packageDir, "plugin.wit"));
  }
}

function pluginManifest(id) {
  return JSON.parse(
    readFileSync(join(exampleDir, "plugins", id, "crystarium.plugin.json"), "utf8"),
  );
}

function verifyProfileSupport(profile) {
  for (const id of pluginIds) {
    const manifest = pluginManifest(id);
    if (!manifest.profiles.includes(profile)) {
      throw new Error(`${id} does not support profile ${profile}`);
    }
  }
}

function buildHybrid() {
  verifyProfileSupport("hybrid");
  log("building the hybrid Node.js bundle");
  const outDir = join(buildDir, "hybrid");
  rmSync(outDir, { recursive: true, force: true });
  mkdirSync(join(outDir, "components"), { recursive: true });
  cpSync(join(sdkDir, "hosts/hybrid.mjs"), join(outDir, "host.mjs"));
  cpSync(join(buildDir, "crystarium-app.js"), join(outDir, "crystarium-app.js"));
  for (const id of pluginIds) {
    run(jco, [
      "transpile",
      join(buildDir, "components", `${id}.wasm`),
      "-o",
      join(outDir, "components", id),
      "--name",
      "plugin",
      "--instantiation",
      "async",
      "--no-wasi-shim",
      "--quiet",
    ]);
  }
  mkdirSync(join(outDir, "node_modules/@bytecodealliance"), { recursive: true });
  for (const dependency of ["preview2-shim", "jco-node-fs"]) {
    const source = join(sdkDir, "node_modules/@bytecodealliance", dependency);
    requireFile(join(source, "package.json"), `missing Node dependency ${dependency}`);
    cpSync(source, join(outDir, "node_modules/@bytecodealliance", dependency), { recursive: true });
  }
  for (const dependency of readdirSync(join(sdkDir, "node_modules/@bytecodealliance"))) {
    if (!dependency.startsWith("jco-node-fs-")) continue;
    cpSync(
      join(sdkDir, "node_modules/@bytecodealliance", dependency),
      join(outDir, "node_modules/@bytecodealliance", dependency),
      { recursive: true },
    );
  }
  writeFileSync(
    join(outDir, "manifest.json"),
    `${JSON.stringify({
      profile: "hybrid",
      title: "Crystarium SDK read-text example",
      contract: "crystarium:sdk@0.1.0",
      entry: "host.mjs",
      plugins: pluginIds.map((id) => {
        const manifest = pluginManifest(id);
        return {
          id,
          language: manifest.language,
          interface: manifest.interface,
          imports: manifest.imports,
        };
      }),
    }, null, 2)}\n`,
  );
}

function buildWasmOnly() {
  verifyProfileSupport("wasm-only");
  log("building the single Wasm component");
  const wac = getWac();
  const outDir = join(buildDir, "wasm-only");
  rmSync(outDir, { recursive: true, force: true });
  mkdirSync(outDir, { recursive: true });
  const workspaceProviderDir = join(sdkDir, "hosts/workspace-provider");
  run("rustup", [
    "run",
    rustPluginToolchain,
    "cargo",
    "build",
    "--manifest-path",
    join(workspaceProviderDir, "Cargo.toml"),
    "--target",
    "wasm32-wasip2",
    "--release",
    "--locked",
    "--target-dir",
    join(buildDir, "cargo-target"),
  ]);
  const workspaceProvider = join(
    buildDir,
    "cargo-target/wasm32-wasip2/release/crystarium_workspace_provider.wasm",
  );
  requireFile(workspaceProvider, "workspace provider was not built");
  const wit = stageContract("app");
  run(jco, [
    "componentize",
    join(sdkDir, "hosts/wasm-app-host.ts"),
    "--wit",
    wit,
    "--world-name",
    "app",
    "--disable",
    "http",
    "fetch-event",
    "-o",
    join(outDir, "host.wasm"),
  ]);
  const composedPlugins = pluginIds.map((id) => {
    const output = join(outDir, `plugin-${id}.wasm`);
    run(wac, [
      "plug",
      "--plug",
      workspaceProvider,
      join(buildDir, "components", `${id}.wasm`),
      "-o",
      output,
    ]);
    return output;
  });
  run(wac, [
    "plug",
    ...composedPlugins.flatMap((path) => ["--plug", path]),
    join(outDir, "host.wasm"),
    "-o",
    join(outDir, "app.wasm"),
  ]);
  const appWit = capture(jco, ["wit", join(outDir, "app.wasm")]);
  if (/^\s*import\s+wasi:http\//m.test(appWit)) {
    throw new Error("wasm-only composition unexpectedly imports wasi:http");
  }
  writeFileSync(join(outDir, "app.wit"), appWit);
  writeFileSync(
    join(outDir, "manifest.json"),
    `${JSON.stringify({
      profile: "wasm-only",
      title: "Crystarium SDK read-text example",
      contract: "crystarium:sdk@0.1.0",
      entry: "app.wasm",
      invoke: "run()",
      plugins: pluginIds.map((id) => {
        const manifest = pluginManifest(id);
        return { id, language: manifest.language, interface: manifest.interface, imports: manifest.imports };
      }),
    }, null, 2)}\n`,
  );
}

function buildNative() {
  verifyProfileSupport("native-embedded");
  log("building the native executable with embedded Wasm");
  const outDir = join(buildDir, "native-embedded");
  mkdirSync(outDir, { recursive: true });
  run("rustup", [
    "run",
    rustNativeToolchain,
    "cargo",
    "build",
    "--manifest-path",
    join(sdkDir, "hosts/native/Cargo.toml"),
    "--release",
    "--locked",
    "--target-dir",
    join(buildDir, "native-target"),
  ]);
  const binary = join(buildDir, "native-target/release/crystarium-native-embedded");
  requireFile(binary, "native executable was not built");
  cpSync(binary, join(outDir, "crystarium-native-embedded"));
  writeFileSync(
    join(outDir, "manifest.json"),
    `${JSON.stringify({
      profile: "native-embedded",
      title: "Crystarium SDK read-text example",
      contract: "crystarium:sdk@0.1.0",
      entry: "crystarium-native-embedded",
      embedded: "wasm-only/app.wasm",
      plugins: pluginIds.map((id) => {
        const manifest = pluginManifest(id);
        return { id, language: manifest.language, interface: manifest.interface, imports: manifest.imports };
      }),
    }, null, 2)}\n`,
  );
}

function hash(path) {
  return createHash("sha256").update(readFileSync(path)).digest("hex");
}

function relativeToSdk(path) {
  return relative(sdkDir, path).split(sep).join("/");
}

function hashTree(root) {
  const digest = createHash("sha256");
  const walk = (directory) => {
    const entries = readdirSync(directory, { withFileTypes: true })
      .sort((left, right) => left.name.localeCompare(right.name));
    for (const entry of entries) {
      const path = join(directory, entry.name);
      if (entry.isDirectory()) {
        walk(path);
      } else {
        digest.update(relative(root, path).split(sep).join("/"));
        digest.update("\0");
        digest.update(hash(path));
        digest.update("\n");
      }
    }
  };
  walk(root);
  return digest.digest("hex");
}

function toolVersion(command, args) {
  try {
    return capture(command, args).trim();
  } catch {
    return null;
  }
}

function writeBuildManifest(profile) {
  const selected = profile === "all" ? profiles : [profile];
  const built = {};
  for (const name of selected) {
    if (name === "hybrid") {
      const path = join(buildDir, "hybrid/host.mjs");
      built[name] = {
        entry: relativeToSdk(path),
        sha256: hash(path),
        treeSha256: hashTree(join(buildDir, "hybrid")),
      };
    } else if (name === "wasm-only") {
      const path = join(buildDir, "wasm-only/app.wasm");
      built[name] = { entry: relativeToSdk(path), sha256: hash(path) };
    } else if (name === "native-embedded") {
      const path = join(buildDir, "native-embedded/crystarium-native-embedded");
      built[name] = { entry: relativeToSdk(path), sha256: hash(path) };
    }
  }
  const toolVersions = {
    moon: toolVersion(moon, ["version"]),
    jco: toolVersion(jco, ["--version"]),
    componentizePy: toolVersion(componentizePy, ["--version"]),
    rustPlugin: toolVersion("rustup", ["run", rustPluginToolchain, "rustc", "--version"]),
    rustNative: toolVersion("rustup", ["run", rustNativeToolchain, "rustc", "--version"]),
  };
  const wacPath = process.env.WAC ?? join(sdkDir, ".tools/wac/wac");
  toolVersions.wac = existsSync(wacPath)
    ? toolVersion(wacPath, ["--version"])
    : toolVersion("wac", ["--version"]);
  const wasmtimePath = process.env.WASMTIME ?? join(sdkDir, ".tools/wasmtime/wasmtime");
  toolVersions.wasmtime = existsSync(wasmtimePath)
    ? toolVersion(wasmtimePath, ["--version"])
    : toolVersion("wasmtime", ["--version"]);
  writeFileSync(
    join(buildDir, "build-manifest.json"),
    `${JSON.stringify({
      contract: "crystarium:sdk@0.1.0",
      builtAt: new Date().toISOString(),
      node: process.version,
      rustPluginToolchain,
      rustNativeToolchain,
      toolVersions,
      plugins: Object.fromEntries(pluginIds.map((id) => [id, {
        component: relativeToSdk(join(buildDir, "components", `${id}.wasm`)),
        sha256: hash(join(buildDir, "components", `${id}.wasm`)),
      }])),
      profiles: built,
    }, null, 2)}\n`,
  );
}

function main() {
  const profile = parseProfile();
  requireFile(jco, "run npm install in sdk/ first");
  mkdirSync(buildDir, { recursive: true });
  const manifests = readPluginManifests();
  buildApp();
  buildPlugins(manifests);
  if (profile === "all" || profile === "hybrid") buildHybrid();
  if (profile === "all" || profile === "wasm-only" || profile === "native-embedded") buildWasmOnly();
  if (profile === "all" || profile === "native-embedded") buildNative();
  writeBuildManifest(profile);
  log(`build complete (${profile})`);
}

try {
  main();
} catch (error) {
  console.error(`[sdk] ${error instanceof Error ? error.message : error}`);
  process.exitCode = 1;
}
