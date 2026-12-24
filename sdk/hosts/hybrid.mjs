import {
  chmodSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  realpathSync,
  rmSync,
  symlinkSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import * as wasi from "@bytecodealliance/preview2-shim";
import { startCrystarium } from "./crystarium-app.js";

const hostRoot = dirname(fileURLToPath(import.meta.url));
const bundleManifest = JSON.parse(readFileSync(new URL("./manifest.json", import.meta.url), "utf8"));
const languages = bundleManifest.plugins.map((plugin) => plugin.id);
const expectedText = "Crystariumからこんにちは。\nRust / TypeScript / Python\n";

function componentImports(workspace, allowedInterfaces) {
  // Plugins read through the workspace capability, not a WASI preopen.
  const filesystem = wasi.filesystem.createFilesystem({ preopens: {} });
  const imports = {};
  for (const [family, interfaces] of Object.entries({ ...wasi, filesystem })) {
    for (const [name, implementation] of Object.entries(interfaces)) {
      if (typeof implementation !== "object") continue;
      const kebabName = name.replace(/[A-Z]/g, (letter) => `-${letter.toLowerCase()}`);
      const key = `wasi:${family}/${kebabName}`;
      if (allowedInterfaces.has(key)) imports[key] = implementation;
    }
  }
  if (allowedInterfaces.has("wasi:cli/environment")) {
    imports["wasi:cli/environment"] = {
      getArguments: () => [],
      getEnvironment: () => [],
      initialCwd: () => "/workspace",
    };
  }
  if (allowedInterfaces.has("wasi:cli/exit")) {
    imports["wasi:cli/exit"] = {
      exit() {
        throw new Error("plugin requested exit");
      },
      exitWithCode() {
        throw new Error("plugin requested exit");
      },
    };
  }
  if (allowedInterfaces.has("crystarium:sdk/workspace")) {
    imports["crystarium:sdk/workspace"] = {
      readText(path) {
        // JCO's host-import wrapper encodes result objects for the guest;
        // throwing here would trap the async instantiation instead of returning Err.
        if (path !== "/workspace/note.txt") {
          return { tag: "err", val: `path is not readable: ${path}` };
        }
        try {
          return { tag: "ok", val: readFileSync(join(workspace, "note.txt"), "utf8") };
        } catch (error) {
          return { tag: "err", val: String(error) };
        }
      },
    };
  }
  return imports;
}

async function loadComponent(language, workspace, allowedInterfaces) {
  const output = join(hostRoot, "components", language);
  const module = await import(pathToFileURL(join(output, "plugin.js")));
  return module.instantiate(
    (name) => WebAssembly.compile(readFileSync(join(output, name))),
    componentImports(workspace, allowedInterfaces),
  );
}

function apiFor(instance, language) {
  const api = instance[`${language}Api`];
  if (!api) throw new Error(`missing ${language} interface on component`);
  return api;
}

function deniedPaths(workspace) {
  return ["/workspace/../secret.txt", "/workspace/outside-link.txt", "/workspace/other.txt"];
}

export async function runHybrid() {
  const directory = mkdtempSync(join(tmpdir(), "crystarium-sdk-hybrid-"));
  const workspace = join(directory, "workspace");
  const outsideFile = join(directory, "secret.txt");
  mkdirSync(workspace);
  writeFileSync(join(workspace, "note.txt"), expectedText);
  writeFileSync(join(workspace, "other.txt"), "outside the provider allowlist");
  writeFileSync(outsideFile, "outside the granted workspace");
  symlinkSync(outsideFile, join(workspace, "outside-link.txt"));
  chmodSync(join(workspace, "note.txt"), 0o444);
  chmodSync(join(workspace, "other.txt"), 0o444);
  chmodSync(workspace, 0o555);
  let writeBlocked = false;
  try {
    writeFileSync(join(workspace, "should-not-write"), "unexpected write");
  } catch {
    writeBlocked = true;
  }
  if (!writeBlocked) {
    throw new Error("workspace is writable");
  }
  wasi.sockets._denyDnsLookup();
  wasi.sockets._denyTcp();
  wasi.sockets._denyUdp();

  const events = [];
  const observations = [];
  const reads = [];
  const deniedChecks = [];
  try {
    const components = new Map();
    for (const language of languages) {
      const plugin = bundleManifest.plugins.find((candidate) => candidate.id === language);
      const allowedInterfaces = new Set(plugin.imports.map((name) => name.trim().split("@")[0]));
      if (allowedInterfaces.has("wasi:http/outgoing-handler") || allowedInterfaces.has("wasi:http/types")) {
        throw new Error(`${language} imports unsupported HTTP interfaces`);
      }
      const instance = await loadComponent(language, workspace, allowedInterfaces);
      components.set(language, apiFor(instance, language));
    }
    for (const language of languages) {
      const api = components.get(language);
      const allowed = api.readText("/workspace/note.txt");
      if (allowed !== expectedText) {
        throw new Error(`${language} returned unexpected text`);
      }
      for (const path of deniedPaths(workspace)) {
        let denied = false;
        try {
          api.readText(path);
        } catch (error) {
          if (typeof error?.payload !== "string" || !error.payload.includes("path is not readable")) {
            throw error;
          }
          denied = true;
        }
        if (!denied) throw new Error(`${language} read an ungranted path: ${path}`);
        deniedChecks.push({ language, path, denied });
      }
    }

    const completed = Promise.withResolvers();
    const timeout = setTimeout(() => completed.reject(new Error("Crystarium did not finish within 30 seconds")), 30_000);
    globalThis.crystariumPoc = {
      start(language) {
        components.get(language).start();
        events.push(`${language}:start`);
      },
      read(language, path) {
        const text = components.get(language).readText(path);
        reads.push({ language, text });
        return text;
      },
      stop(language) {
        components.get(language).stop();
        events.push(`${language}:stop`);
      },
      observe(text) {
        observations.push(text);
      },
      finish() {
        completed.resolve();
      },
      fail(message) {
        completed.reject(new Error(message));
      },
    };
    try {
      startCrystarium();
      await completed.promise;
    } finally {
      clearTimeout(timeout);
      delete globalThis.crystariumPoc;
    }
    return {
      profile: "hybrid",
      languages,
      expectedText,
      observations,
      reads,
      events,
      deniedChecks,
      workspaceReadOnly: true,
    };
  } finally {
    try {
      chmodSync(workspace, 0o755);
      chmodSync(join(workspace, "note.txt"), 0o644);
      chmodSync(join(workspace, "other.txt"), 0o644);
    } catch {
      // The directory may already be gone after an early failure.
    }
    rmSync(directory, { recursive: true, force: true });
  }
}

function isMainModule() {
  if (!process.argv[1]) return false;
  try {
    return realpathSync(fileURLToPath(import.meta.url)) === realpathSync(process.argv[1]);
  } catch {
    return false;
  }
}

if (isMainModule()) {
  try {
    const report = await runHybrid();
    console.log(JSON.stringify(report));
  } catch (error) {
    console.error(error);
    process.exitCode = 1;
  }
}
