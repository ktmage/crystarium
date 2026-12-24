# Crystarium SDK, build, and distribution

English | [日本語](README.ja.md)

This is a vertical slice of the Crystarium plugin SDK, build, and distribution layer. It supports Rust, TypeScript, and Python plugins and all three profiles: `hybrid`, `wasm-only`, and `native-embedded`. The sample Crystarium application switches its text provider from Rust to TypeScript to Python. It verifies that each provider returns the expected text for an allowed path.

## Requirements

- The Crystarium development environment (MoonBit 1.0.0-rc2, Node.js 26.13.0, mise)
- Rust 1.94.0 with the `wasm32-wasip2` target (plugins)
- Rust 1.100.1 (native embedding; required by Wasmtime 52)
- Python 3.10 or later. Avoid Python 3.9.6 on macOS: [Wasmtime's Mach-port trap handling and Python 3.9 can terminate the process](https://github.com/bytecodealliance/wasmtime/issues/10099).
- `componentize-py==0.25.1`
- WAC 0.12.1 and Wasmtime 52.0.1 (`npm run setup:tools` downloads them to `sdk/.tools`)

```sh
cd sdk
mise exec -- npm ci --ignore-scripts
python3.14 -m venv .venv
.venv/bin/python -m pip install 'componentize-py==0.25.1'
mise exec -- npm run setup:tools
rustup toolchain install 1.94.0 --profile minimal --target wasm32-wasip2
rustup toolchain install 1.100.1 --profile minimal
```

Replace `python3.14` with any Python 3.10-or-later executable available on your machine. If you do not have Python 3.10 or later, install it first (for example, `brew install python@3.14`, or `mise use python@3.14` when using mise). `setup:tools` verifies SHA-256 checksums before using downloads.

## Build and test

From the repository root:

```sh
mise exec -- npm --prefix sdk test
```

This builds every profile and then runs each artifact. Build only with `mise exec -- npm --prefix sdk run build`. Build one profile with, for example, `mise exec -- node sdk/tools/build.mjs --profile hybrid`.

The current environment (macOS arm64) passes the build and all three profile tests.

## Artifacts

| Profile | Entry | Contents |
| --- | --- | --- |
| `hybrid` | `.build/hybrid/host.mjs` | A directory containing the Node.js host, the Crystarium application, three language Components, and the `preview2-shim` dependency. Run with `node .build/hybrid/host.mjs` |
| `wasm-only` | `.build/wasm-only/app.wasm` | One Component with the Crystarium application, all three plugins, and their workspace helpers composed statically. It exports `run` |
| `native-embedded` | `.build/native-embedded/crystarium-native-embedded` | One native executable that embeds the Component above and executes it with Wasmtime |

Paths in the table are relative to `sdk/`.

Plugin packages are written to `.build/plugins/{rust,typescript,python}/` with the Component, manifest, and extracted WIT. The build record is `.build/build-manifest.json`, and test reports are under `.build/reports/`.

The `wasm-only` artifact is a Component exporting `run: func() -> string`, not a WASI command. Run it with a host:

```sh
mkdir -p /tmp/crystarium-workspace
printf 'Crystariumからこんにちは。\nRust / TypeScript / Python\n' > /tmp/crystarium-workspace/note.txt
printf 'outside the granted workspace' > /tmp/crystarium-secret.txt
ln -sf /tmp/crystarium-secret.txt /tmp/crystarium-workspace/outside-link.txt
chmod -R a-w /tmp/crystarium-workspace
sdk/.tools/wasmtime/wasmtime run \
  --dir /tmp/crystarium-workspace::/workspace \
  --invoke 'run()' \
  sdk/.build/wasm-only/app.wasm
```

`wasmtime run --dir` creates a read-write preopen. Because the `wasm-only` artifact does not embed host policy, the example makes the host directory read-only with OS permissions. A custom host should grant read-only access; the `native-embedded` host uses `FsPerms::ReadOnly`.

After building all profiles, the included native host can also run the artifact: `sdk/.build/native-embedded/crystarium-native-embedded --component sdk/.build/wasm-only/app.wasm`. It discards guest stdout and rejects guest exit.

## Layout

- [contract/plugin.wit](contract/plugin.wit): the service contract. `rust-api`, `typescript-api`, and `python-api` have the same operations (`start`, `read-text`, `stop`) and are exported under language-specific interface names so that several Components can be linked statically.
- [examples/read-text/app/main.mbt](examples/read-text/app/main.mbt): the Crystarium application. It registers a reading service and changes its provider through the three languages.
- [examples/read-text/plugins](examples/read-text/plugins): the three plugins and their `crystarium.plugin.json` manifests.
- [hosts/hybrid.mjs](hosts/hybrid.mjs): the Node.js host. It loads Components dynamically after JCO transpilation.
- [hosts/wasm-app-host.ts](hosts/wasm-app-host.ts): the host Component used for static composition. It bundles the JavaScript Crystarium application.
- [hosts/workspace-provider](hosts/workspace-provider): the Rust Component that implements the read-only `workspace` capability for static composition.
- [hosts/native](hosts/native): the Rust native host that executes the embedded Wasm Component with Wasmtime. With `--component <path>` it runs an external Component.
- [tools/build.mjs](tools/build.mjs): builds the application, plugins, and profiles.
- [tests/run.mjs](tests/run.mjs): runs all three profiles.

### Build flow

1. Compile the MoonBit application for JavaScript and wrap it in `startCrystarium()`.
2. Build a Component per plugin: Rust with `cargo`, TypeScript with JCO (`--disable all`), and Python with componentize-py (`--stub-wasi`).
3. `hybrid`: transpile the three Components with JCO and assemble the Node.js host with its dependency package. The host implements the read-only `workspace` capability.
4. `wasm-only`: build the workspace provider, compose one copy into each plugin, and compose the three plugins with the host using WAC.
5. `native-embedded`: embed the composed Component with `include_bytes!` and link Wasmtime and WASI into one native executable.

### What the tests check

All three profiles verify that:

- Rust, TypeScript, and Python providers start and stop in that order, and the consumer starts three times.
- Each provider returns the same text for `/workspace/note.txt` through the host's `workspace` capability.
- A separate test instantiates each plugin with a fake workspace capability that records the requested path and returns a marker or a test error. It checks delegation and error propagation.
- Each provider is denied reads of `/workspace/../secret.txt`, `/workspace/outside-link.txt`, and `/workspace/other.txt` (nine checks total). `other.txt` is a real file inside the workspace that is not on the allowlist.
- Lifecycle events are recorded from `rust:start` through `python:stop`.
- The `hybrid` host makes its workspace read-only and checks that writes fail. The native host uses `FsPerms::ReadOnly` for the `native-embedded` and `wasm-only` tests.
- Plugin imports match their manifests and stay within the host-owned allowlist; filesystem, socket, and HTTP interfaces are rejected for plugin packages.

The build compares each plugin's actual Component WIT imports with the `imports` array in its manifest and with a host-owned allowlist. Filesystem, socket, and HTTP interfaces are rejected for plugin packages.

The shipped TypeScript and Python plugins import only the workspace capability, while Rust also imports its standard CLI and IO interfaces.

The `hybrid` host implements the workspace capability and passes each plugin only the interfaces declared in its manifest. The native host uses `FsPerms::ReadOnly` for the `native-embedded` and `wasm-only` tests; the `hybrid` host makes its workspace read-only with OS permissions.

The `capabilities` field in a manifest is a descriptive label. The build and host enforce the `imports` array, the host-owned allowlist, and the preopen permissions.

In the static `wasm-only` and `native-embedded` compositions, each plugin gets its own constrained workspace helper, but the remaining WASI imports and preopens are shared at the host level. Per-plugin isolation for those host imports is not provided.

The host's imports and preopens define the boundary. The workspace helpers reject paths other than `/workspace/note.txt`.

## Limitations

- The WIT service interface is a sample fixed to `read-text`. There is no generator for arbitrary service IDLs or typed client generation yet.
- The TypeScript plugin is a Wasm Component, not a Node.js-native plugin. A Node-native filesystem plugin was exercised separately in the earlier PoC.
- TypeScript is built with `--disable all` and Python with `--stub-wasi`, so their WASI imports are removed. TypeScript does not use clocks, random, or stdio; Python's random seed is fixed at build time. This sample does not rely on those features.
- The static profiles (`wasm-only` and `native-embedded`) do not isolate plugin permissions. Plugins share the host's capabilities; untrusted plugins would need separate host instances.
- The `hybrid` host rejects plugin exit requests, and the tests parse only the final report line. In a `wasm-only` external host, stdout and exit behavior must be controlled by that host.
- The `hybrid` bundle does not include the Node.js runtime; it requires Node.js 26. The `wasm-only` artifact requires a host such as Wasmtime and is not a self-contained WASI command.
- The build is fixed to this sample application and its three plugins. Selecting arbitrary apps and plugins, generating an app from a manifest, and general profile validation remain to be done.
- CPU and memory limits, a full sandbox evaluation, signing, and a package registry are not included.
- The build has not been integrated into CI or mise tasks. It was tested on macOS arm64; Linux is untested.
