# Crystarium external specification

## Using Crystarium

Crystarium is a plugin framework that builds application features by combining plugins written as Wasm components. A plugin defines, as WIT contracts, the services other plugins can use and the events it receives. The core is a Wasm component that manages registrations, startup, shutdown, replacement, and declared configuration changes.

Start with [Run a WIT example](#run-a-wit-example) to run the reference host and plugins. To look up the WIT contracts, open the [API reference](#api-reference). The implemented scope and supported environments are in [Migration status and open questions](#migration-status-and-open-questions).

### Find a topic by task

| Task | Where to look |
| --- | --- |
| Run a WIT example | [Run a WIT example](#run-a-wit-example) · [From registration to shutdown](#from-registration-to-shutdown) |
| Look up core and host contracts | [API reference](#api-reference) · [Core operations](#core-operations) · [Host runtime](#host-runtime) |
| Write a plugin | [Plugins](#plugins) · [Services and dependencies](#services-and-dependencies) · [Events](#events) |
| Apply changes to a whole configuration | [Loader and configuration changes](#loader-and-configuration-changes) |
| Recover from a startup or shutdown failure | [Startup and shutdown](#startup-and-shutdown) · [Errors and recovery](#errors-and-recovery) |
| Check supported environments and implemented scope | [Environments and compatibility](#environments-and-compatibility) · [Migration status and open questions](#migration-status-and-open-questions) |

### Scope

This specification covers the development version of `ktmage/crystarium` 0.1.0. The application host chooses plugins and their configurations. Plugins define services, event handling, and resource cleanup. Crystarium manages the work you register. The host is responsible for canceling network operations, fetching code, saving state, and displaying information.

WIT is the official boundary. Crystarium supplies the core and WIT; it does not supply language-specific SDKs, official examples, its own build tools, or a plugin manifest. Build plugins with existing toolchains such as wit-bindgen, wasm-tools, JCO, and componentize-py.

### Not distributed

- Static composition distribution profiles: wasm-only, hybrid, and native-embedded
- Plugin manifests and a custom build tool
- Official examples and SDKs

Only the model in which a host loads multiple Wasm components and replaces them while running is supported. The reference host under `host/`, and plugins under `tests/`, are fixtures, not product examples or SDKs.

## Run a WIT example

Use the reference host under `host/` and the test plugins under `tests/plugins` to run the WIT boundary. The reference host is written in Rust and Wasmtime, the plugins in Rust, and the core is built from MoonBit as a Wasm component. Test scenarios are under `tests/host`. The Wasmtime host for Crystal Harness is built on this reference host crate in the Crystal Harness repository.

### Environment

| Item | Content |
| --- | --- |
| Core build | MoonBit 1.0.0-rc2 |
| Reference host | Rust 1.100.1 |
| Test plugins | Rust 1.94.0, `wasm32-wasip2` |
| WIT bindings | wit-bindgen 0.64.1 |
| Component validation | wasm-tools 1.264.0 |
| Execution | Wasmtime 52.0.1 |

### Run the reference host

From the repository root, build the core, test plugins, and reference host, then run them.

```sh
sh tools/test_component.sh
```

This command embeds generated WIT artifacts into the component and runs the host and plugin tests. When a WIT contract changes, regenerate the bindings with `sh tools/generate_component.sh` first.

### A minimal plugin

A plugin that implements only startup has this world.

```wit
package crystarium:test-minimal@0.1.0;

world plugin-minimal {
  import crystarium:plugin/context@0.1.0;
  export crystarium:plugin/start@0.1.0;
}
```

A plugin does not import the core or host runtime WIT directly. It uses the plugin-facing context, service contracts, and event contracts.

### Registration and updates

The reference host creates a plugin definition from the component bytes and calls the core's `scope.install`, `registration.update`, and `registration.replace`. Before a registration or replacement, it validates the configuration when the plugin exports `validate`. It waits for a change with the `operation` `wait` and reads the state with `snapshot`. The steps are in [From registration to shutdown](#from-registration-to-shutdown), and service acquisition is in [Services and dependencies](#services-and-dependencies).

## Glossary

These are the main terms used in this specification.

| Term | Meaning |
| --- | --- |
| Core | The Crystarium body running as a Wasm component. Decides registrations, startup, shutdown, dependency resolution, and event dispatch order |
| Host runtime | Loads components, instantiates them, links imports, provides OS capabilities, and executes the core's instructions |
| Plugin | A Wasm component that provides services and event handling. Has no manifest |
| Plugin definition | A resource the host creates from a component's WIT. Its identity is the SHA-256 of the component bytes |
| Registration | A definition and configuration bound to a scope. The host refers to it by ID; the core holds its state |
| Activation | One execution of a registration. The host creates it and releases it after cleanup |
| Instance | A plugin component instance the host creates for each registration |
| Operation | A core resource used to wait for the result of a registration, startup, shutdown, close, or other change |
| service resource | A WIT resource with a service's operations. A provider plugin creates one for each service acquisition |
| service context | A WIT resource holding the ordered layers of usage conditions for one service acquisition. The provider keeps it in the service resource |
| Event contract | A WIT package defining the sender's emitter, the receiver's handler, and the subscribe interface |
| Service ID | The WIT package name and `service` interface name. An event ID is the package name and emitter interface name |
| Loader | A core resource that compares the declared list of registrations and applies differences through core operations |

## From registration to shutdown

This is the flow from the host loading a plugin to shutting it down.

1. The host loads the plugin's Wasm component and computes the SHA-256 of its bytes. It reads services, requirements, lifecycle, and event imports and exports from the component's WIT imports and exports.
2. The host checks the versions of the service and event contracts. It rejects a component that uses an unsupported contract. Otherwise it creates a plugin definition resource.
3. The core validates the configuration and registers the definition and configuration in a scope. For each registration, the host creates a plugin component instance.
4. The core resolves dependencies and starts the required provider. It starts the consumer once the provider is available.
5. The host calls the plugin's `start`. The plugin uses the plugin-facing context, services, and event subscriptions.
6. A configuration change, definition replacement, or stop request becomes a change to a registration. The core applies it after validation and restarts consumers when needed.
7. For shutdown, the host calls the plugin's `stop`, then `cleanup` after success. After both succeed, it releases the activation and context.

When a change fails partway, follow [Startup and shutdown](#startup-and-shutdown) and [Errors and recovery](#errors-and-recovery). To apply a declared configuration as a whole, use [Loader and configuration changes](#loader-and-configuration-changes).

## API reference

The official API of Crystarium is the WIT contracts. The packages have these roles.

| Package | Role |
| --- | --- |
| `crystarium:core` | Core operations, and runtime, scope, registration, operation, and loader resources |
| `crystarium:runtime` | Plugin definition, activation, validation, and event dispatch commands the host runtime provides to the core |
| `crystarium:plugin` | Lifecycle a plugin implements, plugin-facing context, common error and configuration types |
| `crystarium:<service>` | Each service contract: service resource, provider, client, optional-client |
| `crystarium:<name>-events` | Each event contract: emitter, handler, subscribe |

The `crystarium:` namespace is reserved for Crystarium contracts. Third-party service and event contracts use their own namespaces.

### Version compatibility

Each package has a version. Before starting a plugin, the host checks requested and provided versions. The same major version is compatible, and while at 0.x the same minor version is compatible. The host holds the set of supported contracts and versions and does not accept a contract for which it lacks typed code.

### Contract details

Core operations are in [Core operations](#core-operations), host commands in [Host runtime](#host-runtime), and plugin implementations in [Plugins](#plugins). Service and event contracts are in [Services and dependencies](#services-and-dependencies) and [Events](#events).

## Wasm components and WIT

The Crystarium core is a Wasm component. WIT defines the boundary between the core and the host runtime, and between the core and plugins. The core's public operations live in `crystarium:core/operations`.

### Plugin shape

A plugin is a Wasm component that implements service resources and provider interfaces for the services it provides and handler interfaces for the events it receives. It imports client interfaces for required services and emitter and subscribe interfaces for events. A plugin does not import the core or host runtime WIT directly. It does not know which plugin or host provides a service, the startup and shutdown order, or how dependencies are resolved.

For each registration of the same plugin with a different configuration, the host creates a new Wasm component instance.

### WIT packages

WIT uses the `crystarium:` namespace and divides contracts into core, host runtime, plugin, service, and event packages. Crystarium's own service contracts live in `crystarium:<service>` and event contracts in `crystarium:<name>-events`.

A service package contains a service resource in the `service` interface, a `provider` interface, a `client` interface for required dependencies, and an `optional-client` interface for optional dependencies. An event contract package contains, for each event, an emitter interface, a handler interface, and a subscribe interface. A service ID is the package name and `service` interface name; an event ID is the package name and emitter interface name.

### Trust boundary and resources

Plugin Wasm components are untrusted code; the core and host runtime are trusted code. A plugin's WIT imports are permission requests, including imports of OS capabilities, service contracts, and event contracts. When creating the component instance for each registration, the host passes only the permitted imports. Permission to use a service or event contract is decided when the instance is created, not when the plugin definition is created. When creating a plugin definition, the host rejects service and event contracts it does not support.

The core resolves service dependencies and selects providers only within the contracts the host permits. Permission decisions and records, and artifact provenance verification, are the host product's responsibility; Crystarium defines no manifest, signature, or verification format. The host runtime enforces resource limits and backpressure for futures and streams. The exact limits and mechanisms are chosen per product.

### Ownership of resources

The host runtime creates and owns plugin definitions. The core receives borrowed handles to plugin definitions in registration and update calls, reads them, and does not retain the handles. The core reports through `definition-unused` in `crystarium:runtime/host` when no registration uses a definition, and the host releases the definition after its last use. The host creates activations; the core instructs startup, shutdown, and release by ID. The host creates an activation for each execution and releases it after cleanup completes.

Registrations, operations, plugin-facing contexts, and service contexts are WIT resources created by the core. The provider creates a service resource for each consumer service acquisition. The side that implements a resource handles its destruction, and the side that receives it is responsible for releasing it.

## Core operations

As a Wasm component, the core exposes runtime creation, plugin registration, updates, removal, declared configuration reconciliation, state inspection, close, startup retry, and cleanup resumption through WIT. Operations that create an Operation are async functions; the host awaits them to receive a handle and an Operation. Operation `wait` is an async function.

### Resources and functions

| Name | Role |
| --- | --- |
| `runtime` | Creates a runtime; `root` returns the root scope, and `close` closes it |
| `scope` | `install` registers a plugin, `child` creates a child scope, `intercept` creates a scope with usage conditions, `isolate-events` separates event scopes, and `close` closes it |
| `registration` | `id`, `update`, `replace`, `remove`, `retry`, `retry-stop`, and `snapshot` |
| `operation` | `id`, `wait`, and `outcome` return the result and state |
| `loader` | `reconcile`, `snapshots`, and `close`. `create-loader` binds it to a scope |
| `acquire-service` | Takes the consumer activation, service ID, and usage conditions, and returns the provider activation and service context |
| `acquire-optional-service` | Takes the consumer activation, service ID, and usage conditions; returns none when no provider is active, otherwise the provider activation and service context |
| `event-subscribe` | Takes an activation, event ID, and priority, and returns a subscription ID |
| `event-dispatch` | Takes an event ID and token, and delivers to the registered handlers |
| `event-dispatch-decision` | Delivers a bail or serial event in priority order and returns the first stop value |
| `event-dispatch-parallel` | Delivers a parallel event to every subscription concurrently and returns the list of outcomes |
| `event-dispatch-waterfall` | Starts a waterfall event, continues delivery as handlers call their continuation, and returns the terminal value |
| `event-waterfall-continue` | Resumes a waterfall delivery with the value passed through the continuation resource |
| `event-unsubscribe` | Removes a subscription by ID |

The host calls `context-for` in `crystarium:core/host` to obtain a plugin-facing context from a startup token. The core exports `crystarium:core/host`'s `context-for`, plus the plugin-facing `crystarium:plugin/context` and `crystarium:plugin/types`.

### Operation and Snapshot

An Operation result contains the list of successful snapshots, the failure phases and failures, and the cancellation cause. A registration state is one of waiting, starting, running, stopping, failed, or removed. A snapshot returns the runtime, scope, registration, activation, Operation, state, failures, and the number of registrations and tasks awaiting cleanup.

Snapshots and failed activations return the activation ID the host issued. The core associates its internal activation ID with the host-issued ID at startup and does not return an internal activation for which the host has not yet issued an ID.

## Host runtime

The host runtime loads Wasm components, instantiates them, links imports, provides OS capabilities, enforces sandboxing, and executes the calls the core requests. It does not decide dependency resolution, provider selection, startup and shutdown order, event delivery, or cancellation triggers.

### Plugin definitions

The host reads services, requirements, lifecycle, and event imports and exports from the component's WIT imports and exports. A definition's identity is the SHA-256 of the final loaded Wasm component bytes. It excludes the registration ID, configuration, enabled flag, file path, and instance ID. The same bytes are the same definition; changed code is a different definition.

The host creates and owns the definition resource. The core receives a borrowed handle in registration and update calls, reads it, and does not retain it. The core reports through `definition-unused` when no registration uses a definition. After receiving that notification, the host releases the definition after its last use completes.

### Activations and cleanup

The host creates a component instance for each registration and an activation for each startup. The core calls the host's `start-activation`, `validate-config`, `stop-activation`, and `cleanup-activation`. The host calls the plugin's `start`, `stop`, `cleanup`, and `validate` exports. When an export is absent, that stage is treated as complete.

For shutdown, the host calls `stop` and, after success, `cleanup`. When `stop` fails, it does not call `cleanup`. It does not call a stage that has already succeeded; it resumes from the failed stage. The activation and plugin-facing context are released after both succeed.

### Host implementations for services and events

The host links a plugin's context import to the core's export and implements the service contract's client interface. Each time a consumer acquires a service, the host gets the provider activation and service context from the core, calls the `create` of the provider the core selected, and returns the service resource to the consumer.

The host implements the event contract's emitter and subscribe interfaces and calls handler interfaces with types as the core instructs. The host implements the subscription resource; when a plugin drops it, the host removes that subscription. The host reports subscriptions to the core so the core can decide registration and removal.

### Permissions and resources

When creating the component instance for each registration, the host passes only permitted imports and does not satisfy imports it does not permit. It does not start a plugin that uses a service or event contract it does not support. Permission records, artifact provenance, resource limits, and backpressure are the host product's responsibility.

## Plugins

A plugin is a Wasm component. WIT imports and exports alone express its services, events, and lifecycle. A plugin has no manifest and does not directly import the core or host runtime packages.

### Lifecycle

All lifecycle exports are optional.

- `start: async func(context: context, config: config) -> result<_, error>`
- `stop: async func() -> result<_, error>`
- `cleanup: async func(context: context) -> result<_, error>`
- `validate: async func(config: config) -> result<_, error>`

`start` and `cleanup` receive the plugin-facing context. `start` also receives the configuration. `validate` validates the configuration and is called before the core applies a registration, update, or replacement. `stop` and `cleanup` are called in that order, not in reverse: stop first, then cleanup. A plugin releases service resources and event subscriptions during cleanup. During cleanup a plugin can still acquire and call services through its client interfaces.

### Plugin context

A plugin imports the context resource in `crystarium:plugin/context`. The plugin receives the context on start and cleanup calls. The context provides, in addition to `activation-id`, the following operations.

- `effect`: causes the host to create an effect for the current activation. The host calls `create` of the `crystarium:plugin/effect` interface exported by the plugin and keeps the returned effect. At activation cleanup, the host calls `dispose` on the effects in reverse order before calling the plugin's cleanup. The test basic plugin exports effects and verifies during cleanup that they were disposed.
- `install`: registers a child plugin for a host-permitted name under the current activation's owned scope. The child follows the parent activation's stop and cleanup. The host resolves the name to a plugin definition and registers it through the core's `install-child`. The reference host registers a child from the basic plugin's child configuration.
- `activation-future`: returns a future that resolves with the activation ID.
- `activation-stream`: returns a stream that yields the activation ID once and ends. Plugins receive futures and streams as WIT values and consume them with await or next. Dropping a stream before it ends cancels it. The test basic plugin verifies the future value, the stream value and end, and a dropped stream.

During cleanup a plugin can acquire services through its client interfaces.

### Services and events in plugins

A provider plugin exports the `create` of `crystarium:<service>/provider` and the service resource of `crystarium:<service>/service`. A consumer plugin imports a `client` or `optional-client` interface and receives a service resource.

A receiving plugin exports the `<event>-handler` interface of an event contract and calls the `<event>-subscribe` interface to receive a subscription resource. A sending plugin imports the `<event>` emitter interface.

## Services and dependencies

A service contract has these roles.

- service resource: a service resource in the `service` interface. It has the service's operations. The provider creates one for each consumer acquisition.
- The consumer receives the service resource and its calls reach the provider. When the host implements a consumer-facing service resource, it forwards the calls to the provider's service resource.
- provider interface: exported by the provider plugin. `create` creates a service resource for each service acquisition. The host calls it as the core instructs.
- client interface: implemented by the host and imported by the consumer plugin. `get` receives a service resource. The argument of `get` carries the usage conditions.
- optional-client interface: the client for optional dependencies. Its `get` returns `option<service>`.

### Service ID and selection

A service ID is the WIT package name and `service` interface name. The core resolves a service required by a consumer definition from the scope and provider relationships. A required dependency makes the consumer wait to start until the provider starts. When a provider is updated, the core stops dependent consumers, starts the new provider, and then restarts the consumers.

### Service context

The core creates a service context for each consumer service acquisition. A service context holds, as ordered layers, the usage conditions the consumer passes to `get` and the scope's usage conditions. The provider keeps the service context in the service resource and merges the layers with the service contract's composition rules at call time. Usage conditions are not part of a plugin definition resource.

### Reference host acquisition and forwarding

In the test echo contract, `client.get`, `optional-client.get`, and service operations are async so the host can await both core async operations and provider calls. The host calls the core's `acquire-service` for a required `client.get` and `acquire-optional-service` for an optional `optional-client.get`. A required acquisition fails when no provider is active; an optional acquisition receives `none` and creates no service resource. When a provider is active, the host reads layers from the core service context, copies them into the host service context, calls the selected provider's `create`, and wraps the provider's service resource before returning it to the consumer. The service context layers place the usage conditions passed to `get` first, followed by the scope usage conditions attached with `scope.intercept`, from outer to inner scope. When the provider's `create` fails, the host returns that error to `client.get` and drops the service context without creating a service resource. Consumer startup fails. The test echo provider is configured to fail `create` to confirm this cleanup. A consumer can still acquire and call services through `client.get` during cleanup. The host does not stop the provider until consumer cleanup finishes. The reference host removes a consumer while its provider is active and has the consumer acquire and call a service during cleanup.

The reference host uses Wasmtime. Wasmtime 52's host linker has no API to link a service resource export of one component directly to another component's import, and it cannot map `ResourceAny` directly as a service resource. The reference host therefore wraps the provider's service resource in a host-owned service resource and forwards the consumer's calls. The host runtime requirement is to pass the service resource directly when the execution environment supports it, and otherwise to implement a consumer-facing service resource and forward to the provider's service resource. In both cases the consumer's service calls do not pass through the core. When the consumer drops the service resource, the host queues the provider's service resource for release and releases it on the next activation operation or service acquisition. Dropping the provider's service resource also drops the service context.

The reference host supports both `test:echo@0.1.0` and `test:echo@0.2.0`. The v0.2.0 service has `echo(message, suffix)`, and the v0.2.0 consumer uses the v0.2.0 client interface. The host selects the v0.1.0 provider, wraps its service resource as the v0.2.0 service resource, and bridges `echo(message, suffix)` to the v0.1.0 `echo(message + ":" + suffix)`. The host exposes its supported version set through `supported-services` to the core.

## Events

An event contract has these roles.

- emitter interface: the interface of event `<event>`. The sending plugin imports it and the host implements it. It has `emit`.
- handler interface: the `<event>-handler` interface. The receiving plugin exports it and it has `handle`.
- subscribe interface: the `<event>-subscribe` interface. The host implements it and it has a `subscription` resource and `subscribe`.

An event contract package is `crystarium:<name>-events` and may contain multiple events. An event ID is the package name and emitter interface name.

### Test emit contract

The test `test:tick-events` defines its emitter, handler, and subscribe as follows.

```wit
package test:tick-events@0.1.0;

interface tick {
  use crystarium:plugin/types@0.1.0.{error};
  emit: async func(value: u32) -> result<_, error>;
}

interface tick-handler {
  use crystarium:plugin/types@0.1.0.{error};
  handle: async func(value: u32) -> result<_, error>;
}

interface tick-subscribe {
  use crystarium:plugin/types@0.1.0.{error};
  resource subscription {}
  subscribe: async func(priority: s32) -> result<own<subscription>, error>;
}
```

A receiving plugin exports a handler interface and calls a subscribe interface to receive a subscription resource. One plugin can export one handler interface for the same event. If multiple distinct handlers are needed, dispatch within the plugin or register the same plugin more than once. Multiple subscriptions to the same handler can be registered.

### Test bail and serial contracts

The test `test:tick-events` also contains the bail event `tick-bail` and the serial event `tick-serial`. Both use a `decision` in their emitter and handler that returns `continue` or `stop(u32)`.

```wit
interface tick-bail {
  use crystarium:plugin/types@0.1.0.{error};
  variant decision { continue, stop(u32), }
  emit: async func(value: u32) -> result<decision, error>;
}

interface tick-bail-handler {
  use crystarium:plugin/types@0.1.0.{error};
  variant decision { continue, stop(u32), }
  handle: async func(value: u32) -> result<decision, error>;
}
```

The subscription uses the subscription resource and `subscribe` of `tick-bail-subscribe` and `tick-serial-subscribe`; their shape is the same as the emit mode. The sender calls the emitter's `emit`, and the receiver exports the handler's `handle`. The shape of the `tick-serial` interfaces is the same as that of `tick-bail`. Because the WIT handlers of bail and serial are both asynchronous, the core uses `event-dispatch-decision` and the host uses `dispatch-handler-decision` for both, and distinguishes them by the mode in the event definition.

### Test parallel contract

The test `test:tick-events` also contains the parallel event `tick-parallel`. Its emitter returns a list of per-handler outcomes, and its handler returns a value or an error.

```wit
interface tick-parallel {
  use crystarium:plugin/types@0.1.0.{error};
  variant outcome { success(u32), failed(error), cancelled, skipped, }
  emit: async func(value: u32) -> result<list<outcome>, error>;
}

interface tick-parallel-handler {
  use crystarium:plugin/types@0.1.0.{error};
  handle: async func(value: u32) -> result<u32, error>;
}
```

The subscription uses the subscription resource and `subscribe` of `tick-parallel-subscribe`. The core calls handlers for the subscriptions concurrently with `event-dispatch-parallel` and returns the `event-outcome` list in subscription order. When a handler returns an error, the outcome for that subscription is `failed`. The host's `dispatch-handler-parallel` calls the typed handler and returns the success value as a string. The reference host registers one receiver that returns an error and one that returns a value, and verifies that the sender receives a failure and a success in subscription order.

### Test waterfall contract

The test `test:tick-events` also contains the waterfall event `tick-waterfall`. A waterfall handler receives a continuation resource created by the host and either calls the next handler or returns its own value.

```wit
interface tick-waterfall-next {
  use crystarium:plugin/types@0.1.0.{error};
  resource next {
    call: async func(value: u32) -> result<u32, error>;
  }
}

interface tick-waterfall {
  use crystarium:plugin/types@0.1.0.{error};
  emit: async func(value: u32, terminal: u32) -> result<u32, error>;
}

interface tick-waterfall-handler {
  use crystarium:plugin/types@0.1.0.{error};
  use tick-waterfall-next.{next};
  handle: async func(value: u32, next: own<next>) -> result<u32, error>;
}
```

The subscription uses the subscription resource and `subscribe` of `tick-waterfall-subscribe`. The sender's `emit` receives the input value and the terminal value returned when every handler passes control to the next handler. The core starts with `event-dispatch-waterfall`, calls the first handler, and gives the continuation ID to the host, which owns the continuation resource. When a handler calls `next.call`, the host calls the core's `event-waterfall-continue`, and the core selects the next handler and continues delivery. When no handler remains, it returns the terminal value. When a handler returns a value without calling `next.call`, that value becomes the result to the sender. The reference host uses two handlers that add a value and pass it on, plus a terminal value, and verifies both a chain that passes control through all handlers and a case where a handler returns without passing control.

### Delivery and removal

When a sending plugin calls the emitter interface, the core orders subscriptions by ascending priority, then by registration order for equal priority, and passes the handler activation, event ID, and token to the host. The host calls the typed handler. In the test emit contract, all handlers are called and then the first error is returned.

In the bail and serial modes, the core calls handlers one at a time in the same order, stops at the first handler that returns `stop`, and returns the stop value to the sender. It continues to the next handler while handlers return `continue`. The stop value is passed between the core and the host as a string, and the host converts it to the type of the event contract. In the test `tick-bail` and `tick-serial`, the stop value is treated as a u32. When a handler returns an error, that error is returned to the sender. For bail, the reference host verifies stopping and stop-value delivery with two receivers of different priorities: for the first value the lower-priority receiver stops, and for the next value both are called and the later receiver stops. For serial, it verifies with a separate receiver and sender that the stop value is returned to the sender.

In the parallel mode, the core calls the handler of every subscription concurrently and collects the success value or error of each handler. The order of the outcomes follows the order of the subscriptions. The reference host uses one receiver that returns an error and one that returns a value, and verifies that `failed` and `success` are returned in subscription order.

In the waterfall mode, each time a handler calls its continuation resource, the core calls the handler of the next subscription, and continues until no handler remains or a handler returns without calling the continuation. The reference host verifies both a chain where two handlers pass control onward and a case where the first handler returns without passing control.

A subscription belongs to an activation and an event scope. Priority is set at subscription time. `scope.isolate-events` separates event scopes, and an ordinary child scope inherits its parent's event scope. The core delivers only to subscriptions in the same event scope as the sending activation. When a plugin drops a subscription resource, the host reports the removal to the core before the next event delivery. An event emitted after the drop does not reach that subscription. When an activation stops, the core removes that activation's subscriptions.

## Loader and configuration changes

The loader is provided by the `loader` resource in `crystarium:core/operations`. Bind it to a scope with `create-loader`, then pass to `reconcile` a list of declaration IDs, borrowed handles to plugin definitions, JSON configurations, and enabled flags.

`reconcile` compares definition identity and configuration, validates through the host, and applies registrations, replacements, and removals through core operations. When applying a change fails, it restores the previous declaration. `snapshots` returns entries sorted by declaration ID with registration snapshots. `close` removes the registrations the loader manages and does not close the scope passed to it.

Plugin definitions passed to the loader are owned by the host. The core tells the host when no registration uses a definition, and the host releases the definition after its last use.

## Startup and shutdown

The registration state and the result of a change request change separately. Shutdown distinguishes a cancellation request to work from confirmation that the work has actually finished.

### States

| State | Meaning |
| --- | --- |
| Waiting | Waiting for required services or dependencies to become available |
| Starting | Starting dependencies and the plugin |
| Running | Plugin startup is complete and its services are available |
| Stopping | Waiting for dependent consumers to finish and stopping the plugin |
| Failed | Startup, change, or shutdown failed partway |
| Removed | The registration and its resources are released |

### Stop and cleanup

The host calls the plugin's `stop` and calls `cleanup` after success. When `stop` fails, the host does not call `cleanup`, and `retry-stop` resumes from `stop`. When `cleanup` fails, the host does not call the successful `stop` again and resumes from `cleanup`. It does not call a stage that has already succeeded.

The activation and plugin-facing context are released after both `stop` and `cleanup` succeed. A provider does not stop until every dependent consumer has stopped and released its service resources. While a consumer's cleanup has failed and waits for a retry, its service resources and the provider remain.

### Optional lifecycle

The `start`, `stop`, `cleanup`, and `validate` exports are optional. The host does not call an export that is absent and treats that stage as complete. A plugin that implements only stop, or only startup, can start.

## Errors and recovery

Configuration between the core and host is passed as JSON values. Errors are returned in a common WIT type with a kind and detail. Service-specific errors are defined by the service contract and returned directly to the caller.

### Failure phases

A failure records the phase (startup, running, shutdown, request, or observation), the failed registration, the activation, and the cause. An Operation result includes the failure phases and failures. A request that fails configuration validation does not add a registration or change.

### Retry

To retry startup, call `retry` on the failed registration. To retry shutdown, call `retry-stop`, which resumes from the failed `stop` or `cleanup`. The host's `stop` and `cleanup` are idempotent and do not call stages that already succeeded. Call Operation `wait` when waiting for completion. The host chooses the wait timeout; the core's `wait` does not take one.

## Environments and compatibility

The core targets Wasm only. Crystarium does not provide JavaScript or native targets, an SDK, official examples, a plugin manifest, or its own build tool. The reference host under `host/`, and plugins under `tests/`, are fixtures, not product examples or SDKs.

### Supported environments

| Item | Content |
| --- | --- |
| Core build | MoonBit 1.0.0-rc2 |
| Reference host | Rust 1.100.1, Wasmtime 52.0.1 |
| Test plugins | Rust 1.94.0, `wasm32-wasip2` |
| WIT bindings | wit-bindgen 0.64.1 |
| Component validation | wasm-tools 1.264.0 |
| Documentation check | Node.js 26.13.0 |

### WIT versions

The host fixes the set of supported service contracts, event contracts, and their versions at build time. The same major version is compatible, and while at 0.x the same minor version is compatible. The host exposes its supported service contracts, event contracts, and versions to the core through `supported-services` and `supported-events` in `crystarium:runtime/host`, and shows the supported contract set to plugin authors through host product documentation and similar material. Bridging interfaces with different versions is done by the host when it has typed code and a compatibility adapter for the versions. The reference host bridges a v0.1.0 echo provider and a v0.2.0 echo consumer with an adapter. Each host product chooses its implementation language and supported environments.

## Migration status and open questions

Crystarium's public boundary has moved to WIT. The core, reference host, test plugins, tests, CI, and internal specification have been updated to the WIT boundary. The MoonBit implementation packages are under internal. The old MoonBit tests, old verification tools, SDK, poc, and examples have been removed.

### Implemented

- Core public operations and runtime, scope, registration, operation, and loader resources
- Plugin definitions, notification when a definition is unused, release and regeneration of definitions and instances, activations, configuration validation, and stop and cleanup resumption
- The host's supported service and event contracts and their versions, exposed to the core
- Optional lifecycle exports
- Plugin-facing context passed to cleanup, effects, child plugin registration, futures, streams, and cancellation
- Loader reconciliation of declared configurations and configuration changes
- Emit-style, bail, serial, parallel, and waterfall event subscription, delivery, subscription removal, removal on activation stop, and event scope separation
- Core provider selection, service context acquisition with scope usage conditions, optional-client acquisition, provider create, typed service calls, service context cleanup when provider create fails, and service acquisition during cleanup
- Service resource bridging by the host runtime (direct passing when the execution environment supports it, forwarding otherwise)
- Bridging v0.1.0 and v0.2.0 echo contracts
- Reference host and test plugins, Rust unit tests, and WIT boundary component tests
- Internalizing the MoonBit implementation packages
- The WIT boundary external specification

### Open questions

The host implementation language and environment, and the minimum supported host version, are chosen per product.
