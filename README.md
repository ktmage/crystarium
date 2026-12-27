<h1 align="center">
  <img src="site/assets/readme-banner.svg" width="100%" alt="Crystarium">
</h1>
<p align="center">
  <strong>A WIT-first plugin framework core for Wasm components</strong><br>
  Register, replace, and stop Wasm Component plugins while the host keeps running.
</p>
<p align="center">
  <a href="https://github.com/ktmage/crystarium/actions/workflows/ci.yml"><img src="https://github.com/ktmage/crystarium/actions/workflows/ci.yml/badge.svg?branch=main" alt="CI"></a>
  <a href="mise.toml"><img src="https://img.shields.io/badge/MoonBit-1.0.0--rc2-6956E8.svg" alt="Tested with MoonBit 1.0.0-rc2"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/License-MIT-blue.svg" alt="License: MIT"></a>
  <img src="https://img.shields.io/badge/Status-Experimental-orange.svg" alt="Status: Experimental">
</p>
<p align="center">
  <a href="wit/world.wit">WIT contracts</a> ·
  <a href="docs/requirements.md">Requirements</a> ·
  <a href="docs/design-decisions.md">Design decisions</a> ·
  <a href="docs/internal-spec.md">Internal specification</a> ·
  <a href="CONTRIBUTING.md">Contributing</a>
</p>
<p align="center">English | <a href="README.ja.md">日本語</a></p>

> [!WARNING]
> Crystarium is experimental. Its public boundary is the WIT contract and the core Wasm Component. API stability, security, and continued maintenance are not guaranteed.

Crystarium is a plugin framework core for the Wasm Component Model. The core is a Wasm Component, and plugins are Wasm Components. Their boundary is defined by WIT, not by a language-specific API.

The core decides dependency resolution, provider selection, startup and shutdown order, event delivery order and modes, and when to cancel work. The host runtime loads and instantiates components, links imports, provides operating-system capabilities and sandboxing, and executes the calls requested by the core. Crystarium does not provide an SDK, official samples, a plugin manifest, or a build tool. The WIT files and the core are the official boundary.

The previous JavaScript and native targets, the SDK and build/distribution prototype, the proof-of-concept host, and the examples have been removed. The public boundary is WIT; the MoonBit packages remain as internal implementation.

## Features

- Core operations are WIT functions. They cover runtimes, scopes, registrations, loaders, operations, retries, and shutdown recovery.
- The host owns plugin definitions. A definition's stable identity is the SHA-256 of the final component bytes, and its metadata includes provided and required services and lifecycle exports.
- The core resolves service dependencies and restarts consumers when a provider is updated.
- For the test echo service, the host obtains the selected provider and service context from the core, calls the provider's `create`, and bridges the service resource to the consumer. The host runtime passes a service resource directly when its execution environment supports it, and otherwise implements a consumer-facing service resource and forwards calls to the provider. The test contract makes `client.get`, `optional-client.get`, and service operations async. The host currently copies the core service context layers into a host service context. The layers place the usage conditions passed to `get` first, followed by scope usage conditions from `scope.intercept`, from outer to inner scope. An optional consumer starts without a provider; when the provider appears, the core restarts the consumer and its `optional-client.get` returns `Some`. When the provider's `create` fails, the host returns the error to `client.get` and drops the service context; the test host verifies this cleanup. A consumer can acquire and call a service during cleanup while the provider remains active.
- The host calls a plugin's validation before the core applies a registration, update, or replacement. Stop and cleanup failures resume from the failed step through `retry_stop`.
- Plugins may omit any lifecycle export. The test host runs a start-only plugin and a plugin without a start export; missing lifecycle steps are completed without calling an absent export.
- The core records event subscriptions and orders them by ascending priority and registration order. Test sender and receiver plugins use the emit-style `test:tick-events` contract: the host calls the typed handler, dropping a subscription resource stops later delivery, and stopping an activation removes its subscriptions.
- A `loader` resource applies a declared set of entries by stable declaration ID, replaces changed definitions or configurations, keeps per-entry snapshots, and removes its entries on close.
- Plugin context resources are created by the core and bridged to plugins by the host runtime. Plugins can register effects, install child plugins, receive futures, and consume or drop streams through the context. The host disposes effects before cleanup, ties child plugins to the parent activation, and cancels dropped streams.
- The core, host runtime, and plugins use resource, async, future, and stream bindings generated from WIT. The test basic plugin exercises effects, child plugin registration, futures, streams, and cancellation.
- The reference host crate in `host/` exposes a `ReferenceHost` API for loading plugins and running runtime, registration, update, removal, and close operations. Its configuration covers WASI policy, resource limits, fuel, epoch-based timeouts, and allowed service and event contracts. The host records diagnostics and aborts its epoch ticker on drop. Test scenarios use this crate from `tests/host/`. The Wasmtime host for Crystal Harness is built on this reference host crate in the Crystal Harness repository.
- The core has no JavaScript or native target. The reference host and test plugins are built with Rust and Wasmtime; test scenarios live under `tests/`.

## Migration status

The following are implemented and covered by the component tests: the core WIT operations for runtimes, scopes, registrations, loaders, and operations; async operations; host-owned definitions, the core's notification when no registration uses a definition, and host release and regeneration of definitions and component instances; per-registration component instances; configuration validation; stop and cleanup recovery; the plugin context bridge with effects, child plugin registration, futures, streams, and cancellation; declared configuration reconciliation through the loader; optional lifecycle exports; the emit-style event subscription and dispatch protocol with typed sender and receiver plugins, including event scope separation; provider selection, service context acquisition with scope usage conditions, optional-client acquisition, provider creation failure cleanup, cleanup-time service acquisition, typed service calls in the test echo service, host bridging of service resources, and bridging v0.1.0 and v0.2.0 echo contracts; the core's retrieval of the host's supported service and event contract set; service dependency resolution; and consumer restarts after a provider update.

## Documentation

- [WIT contracts](wit/)
- [Requirements](docs/requirements.md)
- [Design decisions](docs/design-decisions.md)
- [Internal specification](docs/internal-spec.md)

The public documentation site is generated from the WIT-boundary external specification.

## Supported targets

The core supports only the Wasm target. JavaScript and native targets are not provided.

The component checks use MoonBit 1.0.0-rc2, Rust 1.100.1 for the reference host, Rust 1.94.0 with `wasm32-wasip2` for test plugins, wit-bindgen 0.64.1, wasm-tools 1.264.0, Wasmtime 52.0.1, and Node.js 26.13.0 for documentation checks.

## Development setup

[mise.toml](mise.toml) specifies MoonBit, Node.js, and actionlint. The core, host, and plugin builds also need Rust and the WIT tools.

Install [mise](https://mise.jdx.dev/getting-started.html) and Rust with rustup, then run:

```sh
mise trust
mise install
mise exec -- moon update
rustup toolchain install 1.100.1
rustup toolchain install 1.94.0 --target wasm32-wasip2
cargo +1.100.1 install --locked --version 0.64.1 wit-bindgen-cli
cargo +1.100.1 install --locked --version 1.264.0 wasm-tools
```

The reference host crate is [host/](host/) and uses the toolchain selected by [host/rust-toolchain.toml](host/rust-toolchain.toml). The test binary is under [tests/host/](tests/host/). The test plugin crates select Rust 1.94.0 and the `wasm32-wasip2` target.

## Running the component tests

Run the component tests from the repository root:

```sh
sh tools/test_component.sh
```

The script builds the core Wasm Component with MoonBit, embeds its WIT metadata, builds the Rust test plugins for the basic plugin, the echo service provider and required and optional consumers, the start-only plugin, the no-start plugin, and the event sender and receiver plugins, validates the components with wasm-tools, runs the reference host unit tests, and runs the Rust/Wasmtime test scenarios through the reference host. The host tests cover registration, update, removal, per-registration component instances, configuration validation, recovery from stop and cleanup failures, service dependency resolution, consumer `client.get` through the core provider selection, provider `create` with a service context, a typed echo call, service resource and service context disposal, restarting a consumer after a provider update, an optional consumer that starts without a provider and restarts when the provider appears, scope usage conditions in service context layers, service context cleanup when provider `create` fails, service acquisition during cleanup, the core's notification when no registration uses a plugin definition, host release of definitions and component instances and their regeneration on reuse, the core's retrieval of the host's supported contract set, loader reconciliation with configuration replacement and validation rejection, a start-only plugin without stop, cleanup, or validate exports, a plugin without a start export, and typed event delivery through the sender and receiver plugins, including priority order, registration order, subscription removal, activation cleanup, and event scope separation.

To regenerate the MoonBit bindings from WIT first, run:

```sh
sh tools/generate_component.sh
```

## Tests and static checks

CI runs the same checks as:

```sh
mise run ci
```

The task checks MoonBit formatting for the maintained packages, Rust formatting for the reference host, test binary, and test plugins, workflow syntax, the documentation tool tests and generated documentation, regenerates the component bindings, type-checks the MoonBit workspace for Wasm, and runs the component tests.

The old MoonBit tests and the verification tools that depended on them have been removed. The WIT boundary tests in `tests/` are the test suite.
