# Wasm plugins in Rust and TypeScript

English | [日本語](README.ja.md)

This PoC loads two independently built Wasm Components and connects their lifecycle to Crystarium. Each plugin reads the same UTF-8 file through its language's usual file API. Crystarium switches the service provider from Rust to TypeScript and restarts the dependent consumer.

The [build script](build.mjs) and host run on Node.js. Crystarium is compiled from MoonBit to JavaScript. `jco transpile` converts each Component into core Wasm modules and JavaScript bindings; Node's Wasm engine executes those modules. The TypeScript Component contains StarlingMonkey. This PoC exercises interoperability on Node.js; it does not measure a standalone Wasm runtime.

## Run the PoC

Use Crystarium's [development environment](../../README.md#development-setup) and install [rustup](https://rustup.rs/). The local [Rust toolchain file](rust-toolchain.toml) pins the compiler and target. From this directory:

```sh
mise exec -- npm ci --ignore-scripts
rustup toolchain install 1.94.0 --profile minimal --target wasm32-wasip2
mise exec -- npm run build
mise exec -- npm test
```

The test creates its own temporary directory and removes it afterward. Success reports both languages, two consumer activations, and denial when the TypeScript filesystem provider is absent. A failed assertion exits unsuccessfully. `dist/results.json` records the results and the uncompressed Component sizes; those sizes include each language's runtime and are not execution-speed measurements.

## What runs where

| Part | Implementation and responsibility |
| --- | --- |
| [Crystarium example](crystarium/main.mbt) | Registers a file-reader service and its dependent consumer, changes the provider, and closes the runtime |
| [Host](host/run.mjs) | Instantiates Components, supplies imports, creates temporary files, and asserts results |
| [Rust plugin](rust/src/lib.rs) | Calls `std::fs::read_to_string` through WASI filesystem interfaces |
| [TypeScript plugin](typescript/plugin.ts) | Calls `node:fs.readFileSync` through jco's Node compatibility layer and the host's `jco:node/fs` provider |

The shared [WIT contract](wit/plugin.wit) defines `start`, `read-text`, and `stop`, plus a host callback for recording lifecycle events. Each language supplies its own implementation. Build tools generate the bindings. Additional runtime imports differ across languages; `dist/{language}.wit` shows the actual imports and exports.

Rust uses a WASI preopen mapping `/workspace` to the workspace inside the temporary directory. TypeScript receives a provider that implements only reading `/workspace/note.txt`; other filesystem operations retain jco's default denial behavior. This is a fixture-specific provider, not a complete Node filesystem implementation.

## Verified behavior and limits

The [recorded run](results/reference.json) passed with the pinned toolchain on macOS arm64. Rerunning the test writes a fresh report to `dist/results.json` and leaves that reference unchanged.

The test checks the following behavior on each run:

- Both plugins return the exact same UTF-8 contents, including Japanese text and newlines.
- Reads of an existing host file outside the workspace, a `..` traversal, and an outward symlink fail through the declared `result` error path.
- Crystarium stops Rust before starting TypeScript and stops TypeScript on shutdown. The dependent consumer runs twice without being manually reinstalled.
- TypeScript cannot read the permitted file when its filesystem provider is absent.

The adapters currently call synchronous exports. Both Components are instantiated before Crystarium starts and remain referenced until the host exits; stopping a Crystarium plugin invokes its `stop` export but does not unload the Wasm instance. The PoC does not yet cover HTTP, asynchronous I/O, package compatibility, Wasmtime, or per-plugin CPU/memory limits. The access checks above are examples, not a complete sandbox security evaluation.

The pinned npm toolchain currently reports a moderate-severity `minimatch` advisory ([GHSA-g3hv-75wg-m249](https://github.com/advisories/GHSA-g3hv-75wg-m249)) through jco's dependencies. The fixture does not call glob APIs. Review or update the toolchain before using it for untrusted production inputs.

## Extend the experiment

Change the common WIT contract to add a plugin operation, implement it in both guest sources, and rebuild. Changes to host capabilities belong in `componentImports` and the host providers. Changes to plugin lifetime or dependencies belong in the MoonBit example. The adapter is experimental and does not establish a stable Crystarium plugin ABI or a published SDK.

The implementation follows the official [Rust Component tutorial](https://component-model.bytecodealliance.org/language-support/building-a-simple-component/rust.html) and [jco filesystem adapter documentation](https://bytecodealliance.github.io/jco/interop/nodejs-builtins/supported-modules/fs.html).
