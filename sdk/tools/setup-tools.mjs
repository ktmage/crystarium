#!/usr/bin/env node
import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import {
  chmodSync,
  existsSync,
  mkdirSync,
  readFileSync,
  renameSync,
  rmSync,
  writeFileSync,
} from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const sdkDir = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const toolsDir = join(sdkDir, ".tools");
const platform = `${process.platform}-${process.arch}`;
const WAC_VERSION = "0.12.1";
const WASMTIME_VERSION = "52.0.1";
const assets = {
  "darwin-arm64": {
    wac: {
      name: "wac-cli-aarch64-apple-darwin",
      sha256: "e7c42e62acdc65ee8a83c28810e48eb8b54394117eadf705094572f11f183ea8",
    },
    wasmtime: {
      name: "wasmtime-v52.0.1-aarch64-macos.tar.xz",
      sha256: "3b4db97627b6f58737f9fda994a861a49a38044382eaf357625233361fa57ef3",
    },
  },
  "darwin-x64": {
    wac: {
      name: "wac-cli-x86_64-apple-darwin",
      sha256: "c6328394c923f598a59561ddc2bcbd102883e316af4dbd9e665f2c1f1f2717e5",
    },
    wasmtime: {
      name: "wasmtime-v52.0.1-x86_64-macos.tar.xz",
      sha256: "cbd8df41601b1a0dd9cd38909b53e70fb00b4fcacbd93bb1308d4f00643dac1f",
    },
  },
  "linux-arm64": {
    wac: {
      name: "wac-cli-aarch64-unknown-linux-musl",
      sha256: "6e86f0ce44c2e1689bc19ad4fb3fa6f585f9ba3ec16c5d4aa75d5994cf904ee9",
    },
    wasmtime: {
      name: "wasmtime-v52.0.1-aarch64-linux.tar.xz",
      sha256: "58149ae79333e859908004dfeeac34648bf47b69a82e255a7971693365f829ca",
    },
  },
  "linux-x64": {
    wac: {
      name: "wac-cli-x86_64-unknown-linux-musl",
      sha256: "44413a0362da713548f4d7e60aa83fc1b8053edfaaf62ddbcff3f26e6c4be308",
    },
    wasmtime: {
      name: "wasmtime-v52.0.1-x86_64-linux.tar.xz",
      sha256: "d9ba28a44c5eef07c6ca9290264433087895a601aef48ba7ea37d92922fdca9b",
    },
  },
};

const asset = assets[platform];
if (!asset) {
  throw new Error(`unsupported platform: ${platform}`);
}

function sha256(path) {
  return createHash("sha256").update(readFileSync(path)).digest("hex");
}

function toolVersion(executable) {
  try {
    return execFileSync(executable, ["--version"], { encoding: "utf8", stdio: ["ignore", "pipe", "ignore"] }).trim();
  } catch {
    return "";
  }
}

function matchesVersion(output, commandName, expected) {
  const [actualCommand, actualVersion] = output.trim().split(/\s+/);
  return actualCommand === commandName && actualVersion === expected;
}

async function downloadVerified(url, destination, expectedSha256) {
  console.log(`downloading ${url}`);
  const response = await fetch(url);
  if (!response.ok) {
    throw new Error(`download failed: ${response.status} ${response.statusText}`);
  }
  writeFileSync(destination, Buffer.from(await response.arrayBuffer()));
  const actual = sha256(destination);
  if (actual !== expectedSha256) {
    rmSync(destination, { force: true });
    throw new Error(`sha256 mismatch for ${url}: expected ${expectedSha256}, got ${actual}`);
  }
}

async function ensureWac() {
  const directory = join(toolsDir, "wac");
  const executable = join(directory, "wac");
  if (existsSync(executable) && matchesVersion(toolVersion(executable), "wac-cli", WAC_VERSION)) {
    return;
  }
  mkdirSync(directory, { recursive: true });
  const archive = join(toolsDir, "wac-download");
  await downloadVerified(
    `https://github.com/bytecodealliance/wac/releases/download/v${WAC_VERSION}/${asset.wac.name}`,
    archive,
    asset.wac.sha256,
  );
  rmSync(executable, { force: true });
  renameSync(archive, executable);
  chmodSync(executable, 0o755);
  const version = toolVersion(executable);
  if (!matchesVersion(version, "wac-cli", WAC_VERSION)) {
    throw new Error(`unexpected wac version: ${version || "unknown"}`);
  }
}

async function ensureWasmtime() {
  const directory = join(toolsDir, "wasmtime");
  const executable = join(directory, "wasmtime");
  if (existsSync(executable) && matchesVersion(toolVersion(executable), "wasmtime", WASMTIME_VERSION)) {
    return;
  }
  rmSync(directory, { recursive: true, force: true });
  mkdirSync(directory, { recursive: true });
  const archive = join(toolsDir, "wasmtime-download.tar.xz");
  await downloadVerified(
    `https://github.com/bytecodealliance/wasmtime/releases/download/v${WASMTIME_VERSION}/${asset.wasmtime.name}`,
    archive,
    asset.wasmtime.sha256,
  );
  execFileSync("tar", ["-xJf", archive, "-C", directory, "--strip-components=1"], {
    stdio: "inherit",
  });
  rmSync(archive, { force: true });
  const version = toolVersion(executable);
  if (!matchesVersion(version, "wasmtime", WASMTIME_VERSION)) {
    throw new Error(`unexpected wasmtime version: ${version || "unknown"}`);
  }
}

mkdirSync(toolsDir, { recursive: true });
await ensureWac();
await ensureWasmtime();
console.log(`tools are ready in ${toolsDir}`);
