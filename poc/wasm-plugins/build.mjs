import { execFileSync } from "node:child_process";
import { copyFileSync, cpSync, mkdirSync, rmSync } from "node:fs";
import { join, resolve } from "node:path";

const root = import.meta.dirname;
const repository = resolve(root, "../..");
const dist = join(root, "dist");
const jco = join(root, "node_modules/.bin/jco");

function run(command, args, options = {}) {
  console.log("+", command, ...args);
  return execFileSync(command, args, { cwd: root, stdio: "inherit", ...options });
}

function rustTool(name) {
  // Resolve both binaries through rust-toolchain.toml, even with a system Rust on PATH.
  return run("rustup", ["which", name], { stdio: ["ignore", "pipe", "inherit"], encoding: "utf8" }).trim();
}

mkdirSync(dist, { recursive: true });
run(rustTool("cargo"), [
  "build", "--manifest-path", "rust/Cargo.toml", "--target", "wasm32-wasip2",
  "--release", "--locked", "--target-dir", "target",
], { env: { ...process.env, RUSTC: rustTool("rustc") } });
copyFileSync(join(root, "target/wasm32-wasip2/release/crystarium_poc_rust.wasm"), join(dist, "rust.wasm"));

// jco adds imports and dependencies to the WIT directory it receives.
const stagedWit = join(dist, "typescript-wit");
rmSync(stagedWit, { recursive: true, force: true });
cpSync(join(root, "wit"), stagedWit, { recursive: true });
run(jco, [
  "componentize", "typescript/plugin.ts", "--wit", stagedWit, "--world-name", "plugin",
  "--disable", "all", "-o", join(dist, "typescript.wasm"),
]);

for (const language of ["rust", "typescript"]) {
  const component = join(dist, `${language}.wasm`);
  run(jco, ["wit", component, "-o", join(dist, `${language}.wit`)]);
  run(jco, [
    "transpile", component, "-o", join(dist, language), "--name", "plugin",
    "--instantiation", "async", "--no-wasi-shim", "--quiet",
  ]);
}

const result = run("moon", [
  "run", "poc/wasm-plugins/crystarium", "--target", "js", "--release", "--build-only", "--deny-warn",
], { cwd: repository, stdio: ["ignore", "pipe", "inherit"], encoding: "utf8" });
const artifacts = JSON.parse(result).artifacts_path;
if (!Array.isArray(artifacts) || artifacts.length !== 1) {
  throw new Error("Crystariumの実行ファイルを特定できませんでした。");
}
copyFileSync(resolve(repository, artifacts[0]), join(dist, "crystarium.js"));
