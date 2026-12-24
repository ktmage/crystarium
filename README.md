<h1 align="center">
  <img src="site/assets/readme-banner.svg" width="100%" alt="Crystarium">
</h1>
<p align="center">
  <strong>A plugin framework for MoonBit</strong><br>
  Add, replace, and stop plugins without restarting your application.
</p>
<p align="center">
  <a href="https://github.com/ktmage/crystarium/actions/workflows/ci.yml"><img src="https://github.com/ktmage/crystarium/actions/workflows/ci.yml/badge.svg?branch=main" alt="CI"></a>
  <a href="mise.toml"><img src="https://img.shields.io/badge/MoonBit-1.0.0--rc2-6956E8.svg" alt="Tested with MoonBit 1.0.0-rc2"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/License-MIT-blue.svg" alt="License: MIT"></a>
  <img src="https://img.shields.io/badge/Status-Experimental-orange.svg" alt="Status: Experimental">
</p>
<p align="center">
  <a href="https://ktmage.github.io/crystarium/docs/en/getting-started.html"><strong>Get started</strong></a> ·
  <a href="https://ktmage.github.io/crystarium/docs/en/">Documentation</a> ·
  <a href="https://ktmage.github.io/crystarium/docs/en/external-spec.html">API reference</a> ·
  <a href="https://ktmage.github.io/crystarium/?lang=en">Website</a> ·
  <a href="CONTRIBUTING.md">Contributing</a>
</p>
<p align="center">English | <a href="README.ja.md">日本語</a></p>

> [!WARNING]
> Crystarium is experimental. Features and documentation may be incomplete. API stability, security, and continued maintenance are not guaranteed.

Plugins register operations and their cleanup with a context. For example, if two plugins register `help` and `echo` respectively, stopping the plugin that registered `help` leaves `echo` available.

A service is a function or value that a plugin exposes to other plugins. Crystarium waits until the required services are available before starting a plugin. When a service provider's configuration or implementation changes, Crystarium also restarts the plugins that depend on it.

You can embed Crystarium in command-line tools, desktop applications, and other hosts. Crystarium is based on Cordis's [Context Paradigm](https://arxiv.org/pdf/2608.25512v1) but is not API-compatible with Cordis.

## Features

- Register the same plugin multiple times, each with its own configuration and state.
- Identify services with typed keys and access functions or values provided by other plugins.
- Group nested operations with `ctx.with_effect` and dispose of that group independently with `EffectHandle.dispose()`. Tasks, resources, subscriptions, and child plugins are cleaned up together.
- Group lifetimes with `scope.child()` and isolate service resolution for individual keys with `scope.isolate(key.realm())`. Sibling scopes can share a provider by using the same realm.
- Supply service metadata with `scope.intercept`. Services can also use `ServiceContext.effect` to bind their own operations to the caller's lifetime.
- Dispatch events sequentially or in parallel. Other modes support stopping dispatch early or letting each handler invoke the next one.
- Request cancellation of asynchronous work, such as network operations, when a plugin stops. Wait for that work to finish and for cleanup, such as closing files, to complete.
- Retry failed cleanup from the point of failure. Completed cleanup is not repeated, and the pending configuration update or removal can resume.
- Pass a declarative configuration to the loader to apply changes using stable entry IDs. Unchanged instances keep running, and a failed update triggers an attempt to restore the previous configuration.
- Inspect plugin state, selected service providers, errors, and the results of configuration changes.

The host implements code loading through `Resolver`. `Loader.reload` prepares all definitions before replacing running plugins and preserves the current configuration if loading fails. File watching and loaders for arbitrary JavaScript or Wasm binaries are not included.

Service authors are responsible for ensuring that cleanup reverses an operation's changes and that independent operations can be reordered without changing the result. Crystarium retains and executes the cleanup functions. It does not automatically undo data already sent externally or changes to shared state outside its control. For events where order matters, priorities and instance registration order are preserved across restarts.

## Documentation

Browse the [documentation](https://ktmage.github.io/crystarium/docs/en/) or read the [full specification](docs/external-spec.en.md) on GitHub. Each page links to its Japanese version.

- [Run the clock example](https://ktmage.github.io/crystarium/docs/en/getting-started.html)
- [API reference](https://ktmage.github.io/crystarium/docs/en/external-spec.html)
- [Startup and shutdown](https://ktmage.github.io/crystarium/docs/en/lifecycle.html)
- [Errors and recovery](https://ktmage.github.io/crystarium/docs/en/errors.html)

See the [documentation build instructions](docs/README.md) to update the pages.

## Supported targets

CI uses **MoonBit 1.0.0-rc2** (`moonc` build `ca74ebe6d`) to test JavaScript (`js`) on Node.js 26.13.0 and WebAssembly (`wasm`) on MoonBit's `moonrun`. A [minimum supported MoonBit version](https://ktmage.github.io/crystarium/docs/en/compatibility.html) has not been set.

## Development setup

[mise.toml](mise.toml) specifies the versions and installation methods for MoonBit, Node.js, actionlint, turtles, and Z3. This configuration and CI target macOS on Apple Silicon.

Install [mise](https://mise.jdx.dev/getting-started.html) and clone the repository. Review `mise.toml` before running `mise trust`:

```sh
git clone https://github.com/ktmage/crystarium.git
cd crystarium
mise trust
mise install
mise exec -- moon update
```

## Running the examples

The [clock service example](examples/clock/main.mbt) registers one plugin that provides a time value and another that prints it to the terminal.

```sh
mise exec -- moon run examples/clock --target js
mise exec -- moon run examples/clock --target wasm
```

Both commands print:

```text
12:00
13:00
```

The display plugin can be registered first: it waits until the clock service is available. Registering the clock produces `12:00`; updating its configuration restarts the plugins and produces `13:00`. The example then shuts down all registered plugins.

See the example's [moon.pkg](examples/clock/moon.pkg) for the required package imports. Import `Runtime`, `Plugin`, and `ServiceKey` from the public API package at the module root, `ktmage/crystarium`. The `adapters/async_driver` package implements the `Driver` contract using MoonBit task groups to start and cancel asynchronous work requested by Crystarium.

The [revision update example](examples/reload/main.mbt) keeps plugins running when the same configuration is reapplied and updates the service and its consumer only when the revision changes. Its Resolver selects from prepared definitions to demonstrate the same update flow on JavaScript and Wasm.

```sh
mise exec -- moon run examples/reload --target js
mise exec -- moon run examples/reload --target wasm
```

Both commands print two lines: `v1` and `v2`. The [command registry](extensions/commands/commands.mbt) demonstrates an extension that uses the service API to register operations and removes them when the consumer stops, without changes to Crystarium's core.

`child()` does not isolate service resolution. Migrate code that needs the previous fallback to parent providers to `shadow()`, or use `isolate()` for strict isolation. Use `isolate_events()` to separate event dispatch channels.

## Wasm plugins in other languages

The [experimental PoC](poc/wasm-plugins/README.md) connects independently built Rust and TypeScript Components to Crystarium. It exercises ordinary file APIs, access denial, service-provider changes, and cleanup on a Node.js host. Its setup and tests are separate from the core checks below.

The [SDK, build, and distribution prototype](sdk/README.md) extends this to Rust, TypeScript, and Python with `hybrid`, `wasm-only`, and `native-embedded` artifacts. Its build and tests are also separate from the core checks below.

## Tests and static checks

Run the following commands from the Crystarium repository root. CI uses the same commands.

```sh
mise run ci js
mise run ci wasm
```

The [mise `ci` task](mise.toml) checks formatting and workflow syntax, then tests the validation tools themselves. It checks package dependency directions, verifies that generated interfaces and documentation are current, and runs Crystarium's tests and examples on the selected target.

| Tests | What they verify |
| --- | --- |
| Package tests | Individual features return the expected results. |
| [Public API integration tests](tests/integration/) | Registration, configuration changes, shutdown, and other operations work together. |
| [Generated operation sequences](tests/sequences/) | Overlapping updates and removals wait for cleanup to finish and leave unrelated plugins running. |
| [Compile-fail tests](tests/compile_fail/) | The compiler rejects incorrect types and access to private fields. |
| [Mutation tests](tools/mutations.mbt) | Tests detect changes that turtles makes to the identifier limit check and the loader's entry comparison. |
| [Proofs of runtime functions](tools/proofs.mbt) | The identifier successor and the lifecycle decision function satisfy their postconditions for every input. |
| [Context Paradigm proofs](tests/context_paradigm/) | If each undo restores the state just before its operation, undoing in reverse order restores the initial state. Independent operations can be undone in any order. |

Run `mise run prove` to check just the proofs. CI runs them once, in the JS job. The cleanup proofs use a [model of recorded operations](tests/context_paradigm/history.mbt). The [command tests](extensions/commands/composition_test.mbt) check that the actual registry can still run `echo` after `help` is removed.

The test runner compares the number of planned tests with the number completed. Compile-fail tests first compile a valid example, then check that an invalid example is rejected at the expected location for the expected reason.

[GitHub Actions](.github/workflows/ci.yml) runs these checks on pushes and when pull requests are opened or updated. JavaScript and WebAssembly run in separate jobs, so their results can be inspected independently. Manual runs are also supported.

## Source layout

| Directory | Responsibility |
| --- | --- |
| [loader](loader/) | Apply declarative configuration changes, update revisions, and restore configurations after failures. |
| [extensions/commands](extensions/commands/) | Provide reversible command registration as a service. |
| [docs](docs/) | External specification, site navigation, and development notes that are not rendered on the site. |
| [tools](tools/) | Run checks and benchmarks in a separate MoonBit module and generate documentation with Node.js. |
| [crystarium (module root)](./) | Public API for plugin authors and host applications: `Runtime`, `Plugin`, `Context`, `Scope`, `Handle`, and the service and event contracts. |
| [internal/engine](internal/engine/) | Hold runtime state, schedule changes, and drive startup, shutdown, and recovery. |
| [core/dependency](core/dependency/) | Resolve service providers and determine shutdown order from dependencies. |
| [core/service](core/service/) | Store service values and return typed references. |
| [core/lifecycle](core/lifecycle/) | Request cancellation, wait for asynchronous work to finish, and run cleanup. |
| [core/event](core/event/) | Register event handlers and invoke them using the selected dispatch mode. |
| [core/identity](core/identity/) | Issue identifiers for plugins, operations, and other managed objects. |
| [adapters/async_driver](adapters/async_driver/) | Execute asynchronous work using MoonBit task groups. |

Each package's `pkg.generated.mbti` lists its public types and functions.

The host application implements networking, file operations, and configuration storage. Crystarium itself does not send configuration or diagnostic data to external services.

## Contributing

You can [open an issue](https://github.com/ktmage/crystarium/issues/new/choose) or send a pull request in English or Japanese. The [contributing guide](CONTRIBUTING.md) explains how to reproduce a bug, run focused tests, and update the docs. For security issues, follow the [private reporting instructions](SECURITY.md) instead.

## License

[MIT License](LICENSE). Copyright ktmage.
