# Crystarium external specification

## Using Crystarium

Crystarium is a MoonBit library that lets you build applications by combining plugins. Plugins expose functions and values to other plugins as services. Crystarium starts each plugin when all its required services are available. When you stop or replace a plugin, Crystarium waits for the affected plugins to finish their work.

To get started, [run the clock example](#run-the-clock-example) and see what happens when you add a provider after its consumer or change its configuration. To look up a type or method, go to the [API reference](#api-reference).

### Find a topic by task

| Task | Where to look |
| --- | --- |
| Integrate Crystarium into an application | [From registration to shutdown](#from-registration-to-shutdown) · [Runtime and Scope](#runtime-and-scope) |
| Write a plugin and release resources when it stops | [Plugin](#plugin) · [Context and cleanup](#context-and-cleanup) |
| Connect plugins | [Services and dependencies](#services-and-dependencies) · [Events](#events) · [Command service](#command-service) |
| Change a configuration or replace an implementation | [Handle](#handle) · [Loader and configuration changes](#loader-and-configuration-changes) |
| Check the result of a change and the current state | [Operation](#operation) · [Snapshot and state notifications](#snapshot-and-state-notifications) |
| Find out why a plugin won't start and recover from failures | [Startup and shutdown](#startup-and-shutdown) · [Errors and recovery](#errors-and-recovery) |
| Set up your environment | [Async driver](#async-driver) · [Environments and compatibility](#environments-and-compatibility) |
| Write plugins in a preferred language, build them, and distribute them (planned) | [Plugin SDK, build, and distribution](#plugin-sdk-build-and-distribution) |

### Version and scope

This specification covers the development version of `ktmage/crystarium` 0.1.0. The application (the host) chooses the plugins and their configurations. Each plugin defines its services, event handlers, and resource cleanup functions. Crystarium manages the work you register. The host is responsible for canceling network operations, fetching code, saving state, and displaying information on screen.

Crystarium ties undo actions to each [activation](#registration-and-startup), restarts plugins when their dependencies change, and lets you group operations through a [context](#operations-and-results). These principles come from the Cordis Context Paradigm. Crystarium is not a compatibility layer for running existing TypeScript plugins unchanged.

> Crystarium is experimental. There are no guarantees of API stability, security, or ongoing maintenance. Review the [tested environments and open questions](#environments-and-compatibility) before using it.

## Run the clock example

Register the plugin that displays the time first, then add the plugin that provides it. The host changes the clock configuration once. Check that the display changes too.

### Set up your environment

To run the example from the repository, use macOS on Apple silicon with Git and mise installed. Review the mise configuration before approving it with `mise trust`, then install MoonBit and Node.js.

```sh
git clone https://github.com/ktmage/crystarium.git
cd crystarium
mise trust
mise install
mise exec -- moon update
mise exec -- moon run examples/clock --target js
```

To try WebAssembly, replace the last command with `mise exec -- moon run examples/clock --target wasm`. Both versions print these two lines:

```text
12:00
13:00
```

### Package imports

In `examples/clock/moon.pkg`, import the public API and the [async driver](#async-driver). The example uses the module in the repository, so you don't need to publish a separate package.

```text
import {
  "ktmage/crystarium",
  "ktmage/crystarium/adapters/async_driver",
}

pkgtype(kind: "executable")
```

### Registration and updates

Here is the complete `examples/clock/main.mbt` file. `clock` is a key shared by the provider and the consumer, not the time itself. To keep the example short, `wait_for_change` aborts the program if a change fails or is canceled.

```moonbit
///|
async fn wait_for_change(operation : @crystarium.Operation) -> Unit {
  match operation.wait() {
    @crystarium.OperationResult::Succeeded(_) => ()
    @crystarium.OperationResult::Failed(_, _) => abort("change failed")
    @crystarium.OperationResult::Cancelled(_, _) => abort("change cancelled")
  }
}

///|
async fn main {
  @async_driver.with_driver(driver => {
    let runtime = @crystarium.Runtime::new(driver)
    let clock : @crystarium.ServiceKey[String] = @crystarium.ServiceKey::new(
      "clock",
    )
    let display : @crystarium.Plugin[Unit] = @crystarium.Plugin::new(
      (ctx, _) => println(ctx.service(clock).call(time => time)),
      requires=[{ key: clock.id(), required: true, }],
    )
    let fixed_clock : @crystarium.Plugin[String] = @crystarium.Plugin::new(
      (ctx, time) => ctx.provide(clock, time),
      provides=[clock.id()],
    )
    let (_, waiting) = runtime.root().install(display, ())
    wait_for_change(waiting)
    let (handle, installed) = runtime.root().install(fixed_clock, "12:00")
    wait_for_change(installed)
    wait_for_change(handle.update(fixed_clock, "13:00"))
    wait_for_change(runtime.close())
  })
}
```

### Understand the output

1. The host registers only `display` at first. The required clock service is missing, so the plugin enters `Waiting` and prints nothing yet. The first call to `wait_for_change` returns at this point. Registration is complete, but startup is not.
2. `fixed_clock` provides the time with `ctx.provide(clock, time)`. Once the clock starts successfully, the display plugin reads the value and prints `12:00`.
3. The host [changes the configuration with update](#change-the-configuration-with-update) to set a new time. The display plugin also stops, then restarts with the new value and prints `13:00`. You don't need to register it again.
4. The host waits for the [Operation](#operation) returned by `runtime.close()` to complete before exiting the driver.

If you see no output, keep the handle from the first registration by writing `let (display_handle, waiting) = …` and inspect `display_handle.snapshot().missing`. Keys created separately don't match, even if they have the same display name. See [Keys and types](#typed-keys).

## Glossary

These terms distinguish what you register, what starts, and what you get back when you request a change. Even with just one registration, each configuration change starts a new activation.

### Plugins and how they communicate

| Term | Meaning | Example |
| --- | --- | --- |
| Plugin | An implementation of a feature you add to an application. You register it with Crystarium and can start and stop it independently. | A clock plugin that reads the time |
| Service | A function or value that a plugin exposes to other plugins | A function that gets the current time from a clock |
| Event | A notification or request for work sent between plugins. Crystarium calls the handler and passes it the data sent with the event. | The clock sends the current time (“12:00”) and the display receives it. |
| Key | A value that identifies a service or event. Service keys and event keys are distinct, and each key also specifies the data type. | The sender and receiver share clock&#95;tick for time notifications. |
| Dependency | The provider of a service a plugin uses | The clock plugin is a dependency of the plugin that displays the time. |

<a id="events-and-keys"></a>
<details>
<summary>How to use events and keys</summary>

The display code registers a handler to receive the time, using `clock_tick` as the event key. When the clock code sends “12:00” with the same `clock_tick` key, Crystarium passes “12:00” to the registered handler.

When you send “12:01” next, use the same key. The key `clock_tick` identifies the event, while “12:00” and “12:01” are the data sent with each notification.

</details>

### Registration and startup

| Term | Meaning | Example | Identifier |
| --- | --- | --- | --- |
| Host | The application that integrates Crystarium and requests plugin registrations and configuration changes | An application that combines a clock and a display |  |
| Plugin definition | Specifies the service keys a plugin consumes and provides, how to validate its configuration, and which function to call at startup | A definition that validates the time zone setting and sets up the clock at startup |  |
| Instance | The object created each time you register a plugin definition. It has its own configuration and state and retains the same registration across restarts. | Registering a clock creates one instance. Changing its configuration and restarting it keeps the same instance. |  |
| Activation | One run of an instance, from startup until cleanup is complete | Stopping and restarting the same clock instance creates a new activation. |  |
| Runtime | An object that manages instances, checks whether required services are available, and starts and stops instances accordingly | One runtime manages startup and shutdown for both the clock and the display. | <code>Runtime</code> |
| Scope | A group of instances in a runtime whose lifetimes you manage together. Closing a parent also closes its children. You can select service providers and event channels separately. | Closing a screen also stops the plugins that belong to it. | <code>Scope</code> |
| Service realm | The set of scopes that share a provider for a given service key. Scopes that specify the same realm share the provider regardless of the parent-child relationships that govern their lifetimes. |  | <code>ServiceRealm</code> |

By assigning different service realms to the clock key, you can use separate clocks for Tokyo and London. Creating scopes to manage lifetimes together does not, by itself, separate service providers. The [service lookup rules](#scope-contract) determine which providers are visible.

A plugin can start once all its required services are available. Its scope determines which provider supplies each service.

### Operations and results

| Term | Meaning | Example | Identifier |
| --- | --- | --- | --- |
| Context | An object you use during an activation to access services and events and register undo actions with the owner. Pass each nested operation the context that owns it. | The display code uses a context to get the clock service. | <code>Context</code> |
| Service call context | An object for a single service call. Use it to access the provider's dependencies, read service metadata, and register undo actions with the caller. It becomes invalid when the call returns. | A logging service called during cleanup uses it to get the clock service. | <code>ServiceContext</code> |
| Handle | A return value that lets you manage a registration | Use a handle to change the configuration of a registered clock or unsubscribe from notifications. | <code>Handle</code> |
| Operation | A return value that lets you check the progress and final result of one registration, change, or removal request | Use an operation to wait for a change to the clock configuration to complete. | <code>Operation</code> |
| Reversible side effect | A change made by registering something or acquiring a resource, paired with an action that undoes the change. Crystarium undoes the change when the owner finishes. You can also request that it undo just that change. |  | <code>EffectHandle</code> |

### Instance states

These states track an instance as it starts and stops.

| Term | Meaning | Identifier |
| --- | --- | --- |
| Waiting to start | Registration is complete, but the instance is waiting for required services before it can start. | <code>Waiting</code> |
| Starting | Startup is in progress. The instance has not yet published its services. | <code>Starting</code> |
| Running | Startup is complete. The instance can now provide services and receive events. | <code>Active</code> |
| Stopping | The instance no longer accepts new calls and is waiting for work in progress and cleanup to finish. | <code>Stopping</code> |
| Failed | An error occurred during startup, while the instance was running, or while it was stopping. Crystarium also reports which step failed and whether cleanup is complete. | <code>Failed</code> |
| Removed | Removal and cleanup are complete. Registering the plugin again returns a different handle. | <code>Removed</code> |

## From registration to shutdown

<a id="workflow"></a>

The host manages registrations. When a plugin stops, it releases what it acquired during that activation. The [clock example](#run-the-clock-example) illustrates what each does and when.

### Implement a plugin

As the application developer, define keys for the services and events that plugins share. Make sure all implementations can refer to the same keys. See [Keys and types](#typed-keys) for how keys are typed and identified.

1. In [Plugin](#plugin), list the keys you provide in `provides`. In `requires`, list the keys you use and mark each as required or optional.
2. Use the [Context](#context-and-cleanup) passed to your startup function to access and provide the services you declared. For each resource you acquire, provide a way to release it. Make sure long-running tasks can respond to cancellation requests.
3. Once the startup function returns successfully, Crystarium makes the services and event handlers available. It won't call the startup function while a required service is missing. If the function fails, handle [startup and cleanup errors](#causes-and-next-steps) separately.

### Register and replace plugins

The application creates a runtime and a scope, then registers a plugin definition and its configuration. Once all required services are available, Crystarium starts the plugin by passing a context to the function in the plugin definition.

When you request a configuration change or a replacement, Crystarium waits for the old activation to finish before starting the plugin with the new configuration or definition. Check the operation for the results of stopping and starting the plugins.

This diagram assumes the application has already created a runtime and a scope. It shows what happens when you register a consumer before its provider and then replace the provider.

```mermaid
sequenceDiagram
    participant H as Host application
    participant O as Crystarium
    participant P as Service provider plugin
    participant C as Service consumer plugin
    rect rgba(128, 128, 128, 0.12)
        H->>O: Register a state change handler with observe
        H->>O: Call install for the consumer
        O-->>H: Return a Handle and an Operation
        H->>O: operation.wait()
        O-->>H: Return the Waiting state and a list of missing services
        H->>O: Register the service provider
        O->>P: Pass a context and run the startup function
        P->>O: Provide the service with ctx.provide
        P-->>O: Report that startup is complete
        O->>C: Pass a context and run the startup function
        O-->>H: Notify the host that the plugin is running (Active)
        H->>O: Request a provider change with replace
        O-->>H: Return an Operation
        H->>O: operation.wait()
        O->>C: Request a stop and wait for cleanup
        O->>P: Request a stop and wait for cleanup
        O->>P: Start with the new definition
        O->>C: Restart with the new provider's service available
        O-->>H: Return the result of the replacement request
    end
```

The diagram shows a case where both stopping and starting succeed. Work begins as soon as Crystarium accepts `replace`. Call `wait()` to wait for the result. For the state after a failure and how to retry, see [Errors and recovery](#error-contract).

### Shut down the application

Call `handle.remove()` to remove one registration, `scope.close()` to close everything associated with a screen or unit of work, or `runtime.close()` to shut down the entire application. In each case, wait for the returned operation to complete. Neither `Cancelled` nor a timeout while waiting means that shutdown is complete. If a stop fails, [resume cleanup](#state-after-retrying-cleanup). For the guarantees that apply on completion, see [State and completion](#state-contract).

## API reference

<a id="operations"></a>

Import the core types from `ktmage/crystarium`. The host manages configurations and registrations. Plugins use the `Context` they receive at startup to access services and events. The tables group the public API by task. Follow the links for types, arguments, results, and failure conditions.

### Manage registrations from the host

| Feature | Entry points | Results and how to check them |
| --- | --- | --- |
| F-001 Connect to the environment | [with_driver / Driver](#async-driver) · [Runtime](#create-and-close-a-runtime) | Create a runtime that can start and cancel tasks |
| F-002 Choose a registration scope | [Scope](#scope-contract) | Select lifetimes, service providers, and event channels |
| F-003 Register and remove plugins | [Scope.install](#register-a-plugin-in-a-scope) · [Handle.remove](#identify-and-remove-a-registration) | Validate the configuration before registration and wait for cleanup on removal |
| F-004 Change a configuration or implementation | [Handle.update](#change-the-configuration-with-update) · [Handle.replace](#switch-definitions-with-replace) | Start a new activation under the same registration and restart dependent plugins too |
| F-005 Check completion | [Operation / OperationResult](#operation) | Check whether each change succeeded, failed, or was canceled |
| F-006 Get the current state | [Handle.snapshot / Snapshot](#snapshot-and-state-notifications) | Inspect missing keys, dependencies, errors, and unfinished work |
| F-007 Subscribe to changes | [Runtime.observe / StateChange](#when-you-receive-state-notifications) | Receive notifications and unsubscribe when you no longer need them |
| F-008 Recover from failures | [Handle.retry / retry_stop](#retry-startup-or-resume-a-stop) | Choose between retrying startup and resuming unfinished cleanup |
| F-009 Apply a configuration | [Loader / Entry](#apply-a-declared-configuration) · [Resolver](#code-loading-and-hmr) | Apply changes to match the declaration and try to restore the previous configuration on failure |

### Operations available to plugins

| Feature | Entry points | Results and how to check them |
| --- | --- | --- |
| F-010 Declare startup requirements | [Plugin / Requirement](#plugin-definitions-and-configuration) | Wait to start until all required dependencies are available |
| F-011 Provide and use services | [ServiceKey / ServiceRealm](#typed-keys) · [ServiceRef](#provide-and-call-services) | Use only values that match the types and declarations |
| F-012 Set metadata for each call | [ServiceContext](#service-metadata) · [Commands](#command-service) | Merge settings and register undo actions with the caller |
| F-013 Subscribe to and send events | [Event keys and handlers](#event-keys-and-handlers) · [Dispatch modes](#event-dispatch-modes) | Collect an array of results, stop early, or wrap downstream handlers |
| F-014 Manage tasks and resources | [Context / TaskHandle](#start-and-cancel-tasks) · [CleanupContext](#cleanupcontext) | Wait for tasks to actually finish and release acquired resources |
| F-015 Compose operations | [Register children](#child-registrations-and-ownership) · [EffectHandle](#undo-a-nested-group-of-operations) | End operations with their parent or end just the group you specify |

### Read API signatures

Blocks that begin with `pub fn` are type declarations, not executable code. `Self` refers to the type in the heading. A leading `Self` argument is the object you call the method on. For example, call `Scope::install(Self, Plugin[C], C)` as `scope.install(plugin, config)`. Here, `C` is the configuration type set by the plugin definition. `async` marks an asynchronous function, and `raise` means a synchronous call can raise an exception. You may also receive an exception while waiting for asynchronous work.

`name? : T` is an optional named argument. A `T?` is either `Some(value)` or `None`. The signatures omit package qualifiers on types for readability. Import `Loader` from `ktmage/crystarium/loader`, `Commands` from `ktmage/crystarium/extensions/commands`, and `with_driver` from `ktmage/crystarium/adapters/async_driver`. For exception names, see [Errors and recovery](#errors-and-recovery).

### Choose the right identifier

Compare identifiers of the same type. For example, `snapshot.instance == handle.id()` checks whether the snapshot and handle refer to the same registration. To distinguish activations before and after a restart, also compare `snapshot.activation`. A `KeyId` identifies a key or definition, a `RealmId` identifies a service realm, and a `RegistrationId` identifies a registered undo action. `RuntimeId`, `ScopeId`, and `OperationId` identify a runtime, a scope, and a change request, respectively.

`fresh()` creates an identifier but does not register anything. To look up an existing registration, use the identifier you obtained from the object, not a newly created one. Don't rely on the identifier's internal representation or assume it keeps its identity across processes.

<details>
<summary>Functions that create identifiers</summary>

```mbti
pub fn ActivationId::fresh() -> Self
pub fn InstanceId::fresh() -> Self
pub fn KeyId::fresh() -> Self
pub fn OperationId::fresh() -> Self
pub fn RealmId::fresh() -> Self
pub fn RegistrationId::fresh() -> Self
pub fn RuntimeId::fresh() -> Self
pub fn ScopeId::fresh() -> Self
```

</details>

## Runtime and Scope

A `Runtime` manages the plugins in one application. A `Scope` groups registrations within that runtime so you can close them together. Providers and events in other runtimes are not visible.

### Create and close a runtime

```mbti
pub fn Runtime::new(Driver) -> Self
pub fn Runtime::id(Self) -> RuntimeId
pub fn Runtime::root(Self) -> Scope
pub fn Runtime::close(Self) -> Operation
```

In the host, pass a [driver](#async-driver) to `Runtime::new(driver)`. Use `runtime.id()` to identify the runtime. Each call to `runtime.root()` returns the same root scope, not a new one.

`runtime.close()` requests that all scopes close, including the root. When `close()` returns, shutdown isn't necessarily complete. In the host, check the [result](#read-an-operationresult) of `runtime.close().wait()`. If closing fails, call `close()` again to retry the remaining work. You can't reopen a closed runtime.

Use [Runtime.observe](#when-you-receive-state-notifications) to monitor state changes while the application runs and [Runtime.observe_operation](#let-the-host-wait-for-a-plugin-request) to wait for a request made by a plugin to complete.

### Register a plugin in a scope

```mbti
pub fn Scope::id(Self) -> ScopeId
pub fn[C] Scope::install(Self, Plugin[C], C) -> (Handle, Operation) raise
pub fn Scope::close(Self) -> Operation
```

`scope.install(plugin, config)` registers a [Plugin](#plugin) and its configuration in an open scope. A configuration type mismatch is a compile-time error. If [validation at request time](#when-crystarium-accepts-a-change) raises an exception, Crystarium adds no registration. If it accepts the request, it returns a [Handle](#handle) for managing that one registration and an [Operation](#operation) for tracking the initial request.

This excerpt adapts the host in the [clock example](#registration-and-updates) so each screen can manage the lifetime of its display plugin independently. `screen.close()` closes that screen and its child scopes without removing the clock registered in the root scope.

```moonbit
let screen = runtime.root().child()
let (display_handle, first) = screen.install(display, ())
wait_for_change(first)
let current = display_handle.snapshot()
assert_true(current.scope == screen.id())
wait_for_change(screen.close())
```

<a id="scope-contract"></a>
### Scopes

```mbti
pub fn Scope::child(Self) -> Self raise
pub fn[T] Scope::isolate(Self, ServiceRealm[T]) -> Self raise
pub fn Scope::shadow(Self) -> Self raise
pub fn Scope::isolate_events(Self) -> Self raise
pub fn[T] Scope::intercept(Self, ServiceKey[T], Json) -> Self raise
```

Parent-child relationships between `Scope` objects determine which registrations close together. A child created with `child()` inherits its parent's service realms and event channel, so plugins in sibling scopes can use each other's services. Closing one scope stops its providers, which also affects consumers in other scopes that depend on them.

To isolate service lookup, create a realm with `key.realm()` and pass it to `scope.isolate(realm)`. Isolation applies only to the specified key. If the realm has no provider, the service is unavailable. Lookup does not fall back to the parent. Pass the same realm to two sibling scopes to let them share the service while keeping their lifetimes separate.

| How to create the scope | Clock lookup | Other service keys | Event channel |
| --- | --- | --- | --- |
| `root.child()` | Shared with the root | Shared with the root | Shared with the root |
| `root.isolate(clock.realm())` | New realm. Consumers that require the clock wait if it has no provider. | Shared with the root | Shared with the root |
| `root.isolate(shared_realm)` | Shared with scopes that specify the same `shared_realm` | Shared with the root | Shared with the root |
| `root.isolate_events()` | Shared with the root | Shared with the root | New, independent channel |
| `root.shadow()` | Prefer the child's provider | Prefer the child's provider | Shared with the root |
| `root.intercept(clock, metadata)` | Pass [metadata](#service-metadata) to the same provider | Shared with the root | Shared with the root |

To enable fallback to the parent, explicitly call `scope.shadow()`. If no provider currently offers the service in that scope, Crystarium uses the inherited lookup rules. It never searches beyond an outer `isolate` boundary. This differs from strict isolation.

Each operation returns a new child scope and leaves the original scope unchanged. Creating a child raises `ClosedScope` if the parent is closing or `UnknownScope` if the parent is no longer registered. Calling `child()` on a scope owned by a plugin raises `ContractViolation`. In a plugin, use [ctx.child_scope()](#child-registrations-and-ownership) instead.

## Plugin

A `Plugin[C]` definition pairs a startup function with a configuration type `C`. Creating the definition does not start the plugin. The host can register the same definition more than once.

### Plugin definitions and configuration

```mbti
pub fn[C] Plugin::new(async (Context, C) -> Unit, provides? : Array[KeyId], requires? : Array[Requirement], intercepts? : Array[(KeyId, Json)], validate? : (C) -> Unit raise) -> Self[C]
pub fn[C] Plugin::id(Self[C]) -> KeyId
pub fn[C] Plugin::validate(Self[C], C) -> Unit raise
```

Create a definition with `Plugin::new(start, provides=..., requires=..., intercepts=..., validate=...)`. Each definition has a distinct `plugin.id()`. The `start` and `validate` functions receive the `config` value you supplied to [scope.install](#register-a-plugin-in-a-scope) or [handle.update](#change-the-configuration-with-update). If the plugin needs no configuration, use `Plugin[Unit]` and `()`.

| Input | Type and usage | If omitted |
| --- | --- | --- |
| `start` | An asynchronous function of type `async (Context, C) -> Unit`. Receives a context and configuration each time the plugin starts. | Required |
| `provides` | An array of IDs for the keys the plugin provides, such as `[clock.id()]` | Empty array |
| `requires` | An array of `Requirement { key : KeyId, required : Bool }` values. `true` marks a required dependency and `false` an optional one. | Empty array |
| `intercepts` | An array of `(service key ID, JSON)` pairs that declare [service metadata](#service-metadata) | Empty array |
| `validate` | A synchronous function of type `(C) -> Unit raise`. Raises an exception if the configuration is invalid. | No additional validation |

For keys marked `required: true`, use `ctx.service(key)`. If the flag is `false`, use `ctx.optional_service(key)`, which returns `None` when the optional dependency has no provider. When a provider is available, use `ServiceRef.call` in either case.

Even if you register the same definition multiple times in the same scope, each registration has its own instance and activations. Crystarium rejects a registration if it would add a second provider for the same key in the same realm. To use multiple providers for the same key at once, give them separate service realms for that key.

Each plugin definition has its own configuration type. When loading configuration from JSON or another format, convert it to the appropriate type and validate both the type and the value before passing it to Crystarium. How to pass keys between processes and exchange data with TypeScript or a Wasm Component remains undecided.

### When validation runs

`plugin.validate(config)` checks the configuration and declarations without starting or registering the plugin. An exception raised by the validation function becomes `InvalidConfig(cause)`. Listing the same key twice within `provides` or within `requires` raises `ContractViolation`. Successful validation does not rule out provider conflicts in the target scope or dependency cycles.

This clock definition rejects empty strings. It uses the same `clock` key as the [clock example](#registration-and-updates). The last line only validates the configuration, so the service is not yet available.

```moonbit
let checked_clock : @crystarium.Plugin[String] = @crystarium.Plugin::new(
  (ctx, time) => ctx.provide(clock, time),
  provides=[clock.id()],
  validate=fn(time) raise { guard !time.is_empty() else { fail("empty time") } },
)
checked_clock.validate("12:00")
```

Crystarium also calls the validation function during registration and replacement. Make it safe to call repeatedly, and acquire resources in `start`. If any declared service is still missing when the startup function returns, [startup fails](#plugin-startup-and-shutdown).

## Handle

A `Handle` refers to one registration. In the host, keep the handle you get when you register a plugin in a scope. Use it to change the configuration, replace the definition, recover from failures, or remove the registration. Check the current state with [handle.snapshot()](#inspect-the-current-state).

### Identify and remove a registration

```mbti
pub fn Handle::id(Self) -> InstanceId
pub fn Handle::remove(Self) -> Operation
```

`handle.id()` returns an `InstanceId` that stays the same across restarts and replacements. `handle.remove()` stops dependent plugins first. Removal completes only after the target plugin finishes cleanup. Its state then becomes `Removed`. Calling `remove()` again does not repeat any undo actions. To use the plugin again, create a new registration.

`remove()` and the other methods in this section that request changes return an [Operation](#operation). The examples check the result with the same `wait_for_change` function the host uses in the [clock example](#registration-and-updates).

### Change the configuration with update

```mbti
pub fn[C] Handle::update(Self, Plugin[C], C) -> Operation raise
```

`handle.update(plugin, config)` replaces the configuration but keeps the current definition. For example, `wait_for_change(handle.update(fixed_clock, "13:00"))` waits for the old clock and display activations to finish cleanup, starts the clock with the new value, then starts the display plugin.

Even if you recreate a definition from the same code, it's a different definition. Passing it to `update` raises `ContractViolation`. To skip the restart when the configuration hasn't changed, pass your declaration to [Loader](#apply-a-declared-configuration) instead of requesting an `update` directly.

### Switch definitions with replace

```mbti
pub fn[C] Handle::replace(Self, Plugin[C], C) -> Operation raise
```

Pass a new definition and a matching configuration to `handle.replace(plugin, config)`. The new definition can use a different configuration type. For example, here's how to replace the clock with one that takes the hour as an integer:

```moonbit
let hourly : @crystarium.Plugin[Int32] = @crystarium.Plugin::new(
  (ctx, hour) => ctx.provide(clock, "\{hour}:00"),
  provides=[clock.id()],
)
wait_for_change(handle.replace(hourly, 14))
```

The display plugin prints `14:00`. To change the configuration after the replacement, use `handle.update(hourly, 15)`. If the replacement fails to start, Crystarium does not automatically restore the old definition. Check [when the failure occurred](#identify-when-a-failure-occurred) and the current state before deciding what to do next.

### Retry startup or resume a stop

```mbti
pub fn Handle::retry(Self) -> Operation raise
pub fn Handle::retry_stop(Self) -> Operation
```

| Condition | What to do and what to expect |
| --- | --- |
| The plugin failed during startup or while running, and the previous activation has ended | Call `handle.retry()` to clear the error and try to start the plugin. If required services are missing, the state becomes `Waiting`. |
| Cleanup failed and work remains | Call `handle.retry_stop()` to resume at the failed step. Calling `retry()` raises `StopFailed`. |
| The plugin is only waiting for required services | Register a provider. No need to call `retry()`. |

If an activation hasn't ended, `retry()` raises `StopFailed` without waiting. Once you've requested removal, it raises `Closed`. `retry_stop()` is not a simple restart. Check [what resumes for each kind of change](#state-after-retrying-cleanup).

<a id="operation-contract"></a>

### When Crystarium accepts a change

Crystarium validates the configuration and the target scope before accepting a change. It returns an error without applying the change if any of the following conditions hold:

- The configuration is invalid.
- The target scope is closed.
- The change would create duplicate providers for the same service.

Crystarium checks the target scope and looks for duplicate providers both at request time and just before applying a queued request. For a configuration change with `update`, it also checks that the supplied definition still matches the current one. If an earlier `replace` switched to a different definition, Crystarium skips the update and reports `Failure.phase=Request` with `ContractViolation` as the cause. The operation result is `Failed`. If another request claims the same key after Crystarium accepts yours, your operation returns `Failed` and reports the cause with `Failure.phase=Request`. At this point, Crystarium has not stopped the previous activation.

Crystarium also rejects configurations with circular service dependencies. For example, suppose plugin A needs a service from B to start, and B needs a service from A to start. Each waits for the other, so neither can start. A dependency cycle occurs when following dependencies leads back to the original plugin. A cycle can also involve three or more plugins.

Crystarium checks these dependencies even when you register a provider for a previously missing service. If the new registration would create a service dependency cycle, Crystarium rejects the request and keeps the existing configuration.

## Operation

An `Operation` tracks a single change request. Unlike a `Handle`, which reports the current state of a registration, an operation keeps the same result after it completes, even if the registration changes again.

### Track a configuration change to completion

```mbti
pub fn Operation::id(Self) -> OperationId
pub fn Operation::result(Self) -> OperationResult?
pub fn Operation::resumed_from(Self) -> OperationId?
pub async fn Operation::wait(Self, timeout_ms? : Int32) -> OperationResult
```

Crystarium starts processing a change as soon as it accepts the request. It doesn't wait for you to call `wait()`. In the host, use `operation.result()` to check the result immediately or `operation.wait()` to wait for a final result. `result()` returns `None` while the request is pending and `Some(result)` once the result is final.

`operation.id()` identifies the request. If the operation resumes an earlier one, `operation.resumed_from()` returns `Some(originalOperationId)`; otherwise, it returns `None`. This lets you record the original failure and a successful recovery separately, even for requests that affect the same registration.

### Read an OperationResult

The first argument of every result is an `Array[Snapshot]` for the affected registrations. The second argument of `Failed` is an `Array[Failure]` for this operation. The second argument of `Cancelled` is the `OperationId` of the request that caused the cancellation. These snapshots capture a different point in time than the [current snapshot](#snapshot-fields).

| When the operation returns | Result of this operation |
| --- | --- |
| All required cleanup is complete and every affected instance is `Active`, `Waiting`, or `Removed` | `Succeeded` with the state of each instance |
| After a startup or runtime error, `retry_stop()` completes only the cleanup | `Succeeded`. The instance stays `Failed` with cleanup complete and the earlier error on record |
| The change or retry fails | `Failed` with the errors from this attempt and any unfinished work |
| A request to remove a registration or close a scope or runtime cancels a change in progress | `Cancelled` with the state at the time of cancellation. This doesn't mean cleanup is complete |

If a required service is missing, `Succeeded` includes an instance in the `Waiting` state. `wait()` returns without waiting for a provider to become available. Use [Runtime.observe](#when-you-receive-state-notifications) to find out when the instance starts.

If you retry only cleanup, `wait()` reports success once cleanup completes, even if an earlier startup error remains on record. If the retry starts a new activation, the wait also covers that startup attempt. See [State after retrying cleanup](#state-after-retrying-cleanup) for what happens next.

### Set a timeout

Specify the timeout in milliseconds, as in `wait(timeout_ms=1000)`. A timeout ends only the wait. It doesn't cancel the original operation or its cleanup, so you can keep monitoring the same operation.

This example shows how asynchronous host code can keep waiting for the same request after a timeout. The second wait has no time limit because it omits `timeout_ms`. Calling `update()` or another change method again would create a new request instead of checking the original one.

```moonbit
let result = operation.wait(timeout_ms=1000) catch {
  @crystarium.CrystariumError::WaitTimeout => operation.wait()
  error => raise error
}
```

### Let the host wait for a plugin request

```mbti
pub fn Runtime::observe_operation(Self, Operation) -> Operation raise
```

`Operation.wait()` is for the host. In a plugin, don't wait for an operation on the same runtime from any of the following:

- Startup code
- Cleanup code
- Asynchronous tasks registered with Crystarium
- Functions provided as services
- Event handlers

To request a configuration change from a plugin, pass the request to the host and return from the current call. If the plugin has already created an operation, it can pass that operation to the host. The host then calls `observe_operation(operation)` on the originating runtime to get a reference it can wait on. Calling this method on a different runtime raises `ContractViolation`. If the runtime detects an invalid wait on a call path it manages, it raises `ReentrantOperation`. The reentrancy check doesn't cover host references passed in through call paths the runtime doesn't manage.

If the target has already been removed or closed, `remove()` and `close()` return a completed result. A failed operation's result never changes to success. Crystarium records each retry as a new operation.

## Snapshot and state notifications

A `Snapshot` records state at a specific point in time. If you need only the current state, get it from the handle. To track changes, register an observer with the runtime.

### Inspect the current state

```mbti
pub fn Handle::snapshot(Self) -> Snapshot
```

`handle.snapshot()` returns the instance's state at the time of the call. This point-in-time record is called a snapshot. Use it to see why the instance is waiting to start, which services it uses, and what errors occurred most recently.

### Snapshot fields

| Field | Type | What it tells you |
| --- | --- | --- |
| `runtime` / `scope` | `RuntimeId` / `ScopeId` | The runtime and scope where you registered the instance |
| `instance` | `InstanceId` | The registration ID. Compare it with `handle.id()` |
| `activation` | `ActivationId?` | The ID of a single activation, or `None` if no activation remains |
| `operation` | `OperationId?` | The most recent request associated with the instance. Use [Operation.result](#track-a-configuration-change-to-completion) to see if it's still in progress |
| `state` | `State` | The [state of the instance](#instance-states), from waiting to start through removal |
| `dependencies` | `Array[Selection]` | For each `key : KeyId`, the selected `provider : InstanceId?`. An empty array if there's no activation |
| `missing` | `Array[KeyId]` | Required keys the instance still needs to start. Unavailable optional dependencies don't appear here |
| `failures` | `Array[Failure]` | What failed, when, and why. See [Identify the phase of a failure](#identify-when-a-failure-occurred) |
| `pending_cleanup` | `Array[RegistrationId]` | IDs of unfinished undo operations. Compare them with `EffectHandle.id()` |
| `pending_tasks` | `Int32` | The number of running tasks, calls, and other operations that Crystarium is waiting for |

For example, if the display plugin is `Waiting`, check whether `display_handle.snapshot().missing` contains `clock.id()`. If it's `Failed`, look in `failures` and check each entry's `phase` first. A `pending_tasks` count of zero doesn't necessarily mean cleanup is complete.

### When you receive state notifications

```mbti
pub fn Runtime::observe(Self, (StateChange) -> Unit raise) -> Observation
pub fn Runtime::observation_errors(Self) -> Array[Error]
```

```mbti
pub fn Observation::remove(Self) -> Unit
```

`runtime.observe(callback)` subscribes to future notifications. It doesn't send the full current state when you subscribe. You receive notifications as instances start and stop, when the set of missing keys changes, and when the runtime starts applying a change request. In each `StateChange`, `sequence : Int64` is the sequence number within the runtime, and `snapshot : Snapshot` records the state at the time of the change.

```moonbit
let observation = runtime.observe(change => {
  if change.snapshot.state == @crystarium.State::Waiting {
    println(change.sequence)
  }
})
// Register or update plugins here
observation.remove()
```

You may receive multiple notifications with the same state name. Use the sequence number to tell them apart. Not every field change triggers a notification. For example, you won't receive one for every change in task count or every cleanup function registration. The host stores and displays the history. Notifications don't include configuration or service values.

Keep observer callbacks short and synchronous. If one throws an exception, the other observers and plugin lifecycle operations continue. `runtime.observation_errors()` returns an empty array if no observer has failed, or an array containing only the most recent error. `observation.remove()` cancels just that subscription.

## Context and cleanup

The startup function receives a `Context` that tracks the resources acquired and work started during that activation. Don't reuse an old `ctx` after the activation stops. You'll get `Closed` if the scope has closed or `StaleContext` if the scope is still open but the activation is no longer valid.

Use [service / provide](#provide-and-call-services) to read and provide service values, and [on_emit / emit and related methods](#events) to receive and send events. This section explains who undoes those operations and when.

### Child registrations and ownership

```mbti
pub fn Context::child_scope(Self) -> Scope raise
pub fn[C] Context::install(Self, Plugin[C], C) -> (Handle, Operation) raise
pub fn[T] Context::publish(Self, ServiceKey[T], T) -> (Handle, Operation) raise
```

| Call | What it registers | When the owner stops |
| --- | --- | --- |
| `ctx.child_scope()` | A child scope owned by the current activation | Registrations in the child scope end too |
| `ctx.install(plugin, config)` | A child plugin. Configuration validation works as in [Scope.install](#register-a-plugin-in-a-scope) | Crystarium stops the child before proceeding with the parent's cleanup |
| `ctx.publish(key, value)` | A child plugin that provides `value`. The key determines `T` | Crystarium waits for consumers to release their references before withdrawing the service |

Both `install` and `publish` return a `Handle` for the child registration and an `Operation` for the request to register it. If you call either method inside `with_effect`, the child belongs to that group. A child with missing required dependencies enters `Waiting`. In a plugin, [let the host wait for the request](#let-the-host-wait-for-a-plugin-request).

Use `provide` and `provide_with` on the context passed directly to the startup function. To provide a service inside a nested operation or after startup, use `publish` or `install`.

### Start and cancel tasks

```mbti
pub fn Context::spawn(Self, async () -> Unit) -> TaskHandle raise
```

```mbti
pub fn TaskHandle::cancel(Self) -> Unit
pub fn TaskHandle::cancel_requested(Self) -> Bool
pub fn TaskHandle::on_cancel(Self, () -> Unit) -> Unit
pub fn TaskHandle::result(Self) -> Completion[Unit]?
pub async fn TaskHandle::wait(Self) -> Completion[Unit]
```

`ctx.spawn(body)` starts an asynchronous task that ends with this activation. `task.cancel()` only requests cancellation. The task may still be running even if `task.cancel_requested()` returns `true`. `task.on_cancel(notify)` calls `notify()` synchronously when cancellation is requested. If cancellation has already been requested, it calls the function when you register it. If the task finished without a cancellation request, it doesn't register the function.

`task.result()` returns `None` while the task is pending and `Some(result)` once it finishes. `task.wait()` waits for the task to finish and returns `Succeeded(())`, `Failed(cause)`, or `Cancelled`. This is the task's `Completion[Unit]`, not the [OperationResult](#read-an-operationresult) of a configuration change.

This excerpt from a startup function requests cancellation of the asynchronous `watch()` function and waits for it to finish. For external I/O that doesn't support cancellation, provide a separate way to interrupt it in the host.

```moonbit
let task = ctx.spawn(() => watch())
task.cancel()
let outcome = task.wait()
```

To cancel an individual task started with `ctx.spawn`, call `cancel()` on its handle. If that task raises `ExecutionCancelled`, `AcquisitionCancelled`, or `DispatchCancelled` after your request, it completes with `Cancelled` without causing the entire plugin to fail. Crystarium treats any of these exceptions as a task failure if no one requested cancellation. Any other exception counts as a task failure regardless of cancellation.

### Acquire and release resources

```mbti
pub async fn[T] Context::acquire(Self, async () -> T, async (T) -> Unit) -> T
pub fn Context::effect(Self, async (CleanupContext) -> Unit) -> EffectHandle raise
```

`ctx.acquire(open, release)` registers the value returned by `open()` for cleanup by `release` before returning that value to you. For resources you've already acquired or custom operations, register a cleanup function with `ctx.effect(dispose)`. This example assumes your application implements `open_file()` and `close_file(file)`.

```moonbit
let file = ctx.acquire(() => open_file(), file => close_file(file))
let flush = ctx.effect(_ => flush_file(file))
```

During cleanup, `flush_file` runs first because you registered it last. If it fails, the file stays open until a [retry](#pending-cleanup) successfully flushes the data. Only then does the file close.

Use `ctx.acquire` to acquire files, connections, and other resources asynchronously. If a stop is requested during acquisition and the resource arrives later, Crystarium passes it to the registered cleanup function to close it, not to the plugin. If acquisition is canceled or succeeds while the plugin is stopping, the caller gets `AcquisitionCancelled`. If the acquisition function raises an exception, Crystarium propagates it unchanged.

If your acquisition function reports an error or cancellation, close any files or connections it opened before it returns. Crystarium can't guarantee that it will automatically find and release resources it never received or stop work that has no cancellation mechanism.

### CleanupContext

```mbti
pub fn[T] CleanupContext::service(Self, ServiceKey[T]) -> ServiceRef[T] raise
pub fn[T] CleanupContext::optional_service(Self, ServiceKey[T]) -> ServiceRef[T]? raise
```

Cleanup functions receive a dedicated `CleanupContext`. It can access only the service providers the activation was using. You can't register new tasks, event handlers, or services through it. The regular context becomes invalid when the activation stops, but `CleanupContext` still lets you use the services you need for cleanup. It never looks up new providers.

### Undo a nested group of operations

```mbti
pub async fn[T] Context::with_effect(Self, async (Self) -> T) -> (T, EffectHandle)
```

```mbti
pub fn EffectHandle::id(Self) -> RegistrationId
pub async fn EffectHandle::dispose(Self) -> Unit
pub fn EffectHandle::unregister(Self) -> Unit raise LifecycleError
```

`effect.id()` identifies the cleanup action. `effect.dispose()` undoes the effect immediately and waits for completion. `effect.unregister()` removes the registration without calling the cleanup function, so use it only if you release the resource another way. Unregistering while the activation is stopping raises `Stopping`. Unregistering an undo operation already in progress raises `CleanupInProgress`.

This example removes only a temporary subscription early. Here, `tick` is an `EmitKey[String, Unit]`. After `dispose()`, subscriptions registered on the outer `ctx` remain in place.

```moonbit
let (_, group) = ctx.with_effect(child => {
  ignore(child.on_emit(tick, time => println(time)))
})
group.dispose()
```

`ctx.with_effect(body)` passes `body` a child context with the same dependencies as the parent. The returned handle owns the child's tasks, acquired resources, event subscriptions, child plugins, and reversible operations performed through services. Stopping the parent or calling `handle.dispose()` undoes them. Crystarium never repeats a successful undo. Concurrent requests to undo the same operation wait for the result of the attempt in progress. If an undo operation fails, it stays pending. Crystarium retries it on the next `dispose()` call or during the parent's cleanup.

To undo the group, Crystarium stops delivering events to its subscriptions and requests task cancellation. Once the tasks have finished, it runs cleanup functions in reverse registration order. A cleanup function must never wait for `dispose()` on itself or on a parent that's waiting for the function to finish.

If `body` fails, Crystarium undoes the registered operations before propagating the original exception. If undo also fails, Crystarium raises `EffectFailed(original_error, cleanup_error)` and leaves the unfinished undo operations with the parent. Even on cancellation, it waits for undo to finish. Once Crystarium starts undoing the child's operations, you can no longer start new ones through that child context.

## Services and dependencies

To share values or functions between plugins, use the same `ServiceKey[T]`. Both the provider and the consumer specify the key's ID in their [plugin definitions](#plugin-definitions-and-configuration) and pass the typed key itself when reading or providing a value.

<a id="typed-keys"></a>
### Keys and types

```mbti
pub fn[T] ServiceKey::new(String, initial_metadata? : Json, merge? : (Json, Json) -> Json raise) -> Self[T]
pub fn[T] ServiceKey::id(Self[T]) -> KeyId
pub fn[T] ServiceKey::name(Self[T]) -> String
pub fn[T] ServiceKey::realm(Self[T]) -> ServiceRealm[T]
pub fn[T] ServiceKey::metadata(Self[T], Array[Json]) -> Json raise
pub fn[T] ServiceRealm::id(Self[T]) -> RealmId
pub fn[T] ServiceRealm::key(Self[T]) -> KeyId
```

When you create a service key, specify the type of value the service provides.

```moonbit
let clock : @crystarium.ServiceKey[String] = @crystarium.ServiceKey::new("clock")
```

`clock.name()` returns the display name, and `clock.id()` returns the `KeyId` to use in the plugin definition. `clock.realm()` creates a new realm for this key. `realm.id()` identifies the realm, and `realm.key()` identifies its key. Pass the same realm to [Scope.isolate](#scope-contract) to share just the clock while keeping the scopes' lifetimes separate.

Use `ServiceKey[T]` for services and the typed event key for each dispatch mode. Creating a key assigns it an opaque ID. The consumer and provider must share the same key. The display name is for diagnostics only. Two keys created separately from the same string are distinct.

### Provide and call services

```mbti
pub fn[T] Context::provide(Self, ServiceKey[T], T) -> Unit raise
pub fn[T] Context::provide_with(Self, ServiceKey[T], (ServiceContext) -> T raise) -> Unit raise
pub fn[T] Context::service(Self, ServiceKey[T]) -> ServiceRef[T] raise
pub fn[T] Context::optional_service(Self, ServiceKey[T]) -> ServiceRef[T]? raise
```

```mbti
pub async fn[T, R] ServiceRef::call(Self[T], async (T) -> R) -> R
```

| Call | When to use it | Result |
| --- | --- | --- |
| `ctx.provide(key, value)` | In the startup function, set a value once for a declared key | After startup succeeds, every call receives the same value |
| `ctx.provide_with(key, factory)` | Under the same conditions, register a synchronous function that creates the value | Each call passes a `ServiceContext` to the factory to create a value |
| `ctx.service(key)` | A dependency declared with `required: true` | The `ServiceRef[T]` for this activation |
| `ctx.optional_service(key)` | A dependency declared with `required: false` | `Some(ref)` if a provider is available, otherwise `None` |
| `ref.call(operation)` | A valid service reference | Runs an asynchronous operation on the value of type `T` and returns the result of type `R` or propagates the exception to the caller |

Using the wrong method for a required or optional dependency or providing an undeclared service raises `ContractViolation`. Even `optional_service` won't return `None` for an undeclared key. Setting a value twice for the same key raises `DuplicateValue`. Don't reuse a service reference across [dependency changes](#service-contract).

For example, in the [clock consumer](#registration-and-updates), `let time = ctx.service(clock).call(value => value)` gives `time` the type `String`. If the service provides a function, make sure the function finishes running inside `call`.

Use `ServiceRef.call` to invoke a service function. Crystarium waits for the call to finish before it lets either the provider or the caller stop.

If you save the service value passed to the callback and call it directly outside the callback, Crystarium doesn't guarantee that it will wait for that call to finish. Likewise, if you save a context and use it from a different activation, Crystarium doesn't guarantee that it will reject that use or wait for the work to finish.

### Service metadata

```mbti
pub fn ServiceContext::metadata(Self) -> Json raise
```

Use the plugin's `intercepts` and `Scope.intercept(key, metadata)` to specify JSON metadata that tells the service for a given key how to handle the call. For example, a scope can specify a prefix for command names. The service implementation reads the merged value with `ServiceContext.metadata()`. Instead of sharing a value with `provide`, use `provide_with` to create a value for each call.

Crystarium merges the key's `initial_metadata` (default `{}`) first, then the plugin's declarations in order, then the scopes from outermost to innermost. `key.metadata(layers)` returns the result of starting with the initial value and passing each element of `layers` to `merge` in order. By default, Crystarium performs a shallow merge of JSON objects. Later values override earlier ones for fields with the same name. Merging a non-object raises `InvalidMetadata`. The default merge doesn't recursively merge nested JSON objects.

For example, if the plugin specifies `{"prefix":"dev-","locale":"ja"}`, the outer scope specifies `{"prefix":"team-"}`, and the inner scope specifies `{"prefix":"app-"}`, the service reads `{"prefix":"app-","locale":"ja"}`.

As a service author, you can define a custom merge rule when you call `ServiceKey::new` by specifying `initial_metadata` and `merge`. Use `initial_metadata` as the identity element and implement `merge` as a pure, associative operation. You're responsible for these properties. Crystarium doesn't prove them for arbitrary functions. Don't mutate configuration or metadata directly after passing it in.

### Use services during cleanup

```mbti
pub fn[T] ServiceContext::service(Self, ServiceKey[T]) -> ServiceRef[T] raise
pub fn[T] ServiceContext::optional_service(Self, ServiceKey[T]) -> ServiceRef[T]? raise
pub fn ServiceContext::ensure(Self) -> Unit raise CrystariumError
```

Suppose the display plugin calls a logging service to record the time when it stops. The logging plugin gets the time from a clock service. A call made during cleanup can pass through several services this way.

Provide this kind of service with `ctx.provide_with(key, factory)`. For each `ServiceRef.call`, Crystarium calls `factory` with a `ServiceContext` that gives it access to the provider plugin's dependencies. The same service implementation works for regular calls and calls made during cleanup. Use `ctx.provide` for services that simply share a value.

`factory` is a synchronous function of type `(ServiceContext) -> T raise`. Put asynchronous work such as network I/O in the service function that `factory` returns. If `factory` throws an exception, Crystarium propagates it unchanged to the caller of `ServiceRef.call`. That exception alone doesn't stop the provider plugin.

`ServiceContext.service(key)` and `optional_service(key)` give you the dependencies declared by the provider plugin. The distinction between required and optional dependencies is the same as for a regular context. Use `effect` to register a reversible service operation with the caller. Don't use this context to start tasks, register event handlers, or provide additional services.

This context and any service references obtained from it expire when that `ServiceRef.call` returns. If you save them and try to look up or call a service later, you'll get `StaleContext`. Wait for all work that uses the service to finish before returning from the `call` callback.

<details>
<summary>Example of a logging service that uses the clock</summary>

Put this code in the logging plugin's startup function. Here, `clock_key` provides the time as an integer, and `log_key` is a key for `async () -> Int32`. In the plugin definition, declare the dependency on the clock and specify that the plugin provides the logging service.

```moonbit
ctx.provide_with(log_key, call => {
  let clock = call.service(clock_key)
  () => clock.call(time => time)
})
```

The display plugin calls the logging service through the context passed to its cleanup function.

```moonbit
ignore(ctx.effect(cleanup => {
  let time = cleanup.service(log_key).call(log => log())
  println(time)
}))
```

If the logging plugin saves a regular reference from `ctx.service(clock_key)` at startup, Crystarium rejects calls through that reference after the plugin stops. It raises `StaleContext` if the scope is still open or `Closed` once it has accepted a request to close the scope. Receiving a call from a cleanup function doesn't make a regular reference valid again.

</details>

### Reversible service operations

```mbti
pub fn[T] ServiceContext::effect(Self, () -> (T, async () -> Unit) raise) -> (T, async () -> Unit) raise
```

`ServiceContext.effect(apply)` calls the synchronous `apply` function, which returns `(value, async_undo)`. The method then returns `(value, undo)` so you can undo this operation individually. Crystarium registers the effect with the caller. Even if the service calls another service, ownership doesn't transfer to the provider. The rules for accessing the provider's dependencies stay the same.

If `apply` fails partway through, `apply` itself must undo any changes it made before returning a value. The undo function must leave other registrations intact and be able to undo any remaining changes on retry after a failure. Crystarium rejects attempts to register new effects during cleanup. A function returned by a service can call `ServiceContext.ensure()` to check whether the call is still valid.

The [command service](#command-service) uses this API for registration and removal. Registering commands with distinct names in any order produces the same set of commands. When one consumer stops, the other commands remain available. Crystarium doesn't automatically undo arbitrary changes to shared state or retract data you've already sent.

## Events

Share a typed key and use `Context` to call handlers in plugins on the same event channel. Choose `emit` or `parallel` if you need every handler's result, `bail` or `serial` to stop early, or `waterfall` to run code before and after downstream handlers.

### Event dispatch modes

Events use the following modes to call registered handlers.

| Mode | Execution and return value | On failure |
| --- | --- | --- |
| `emit` | Calls synchronous handlers in registration order. You can't register asynchronous handlers | Runs the remaining handlers and returns an array of `Outcome` values that includes failures |
| `parallel` | Runs handlers concurrently and waits for all of them to finish. Results appear in registration order | Collects each call's success or failure |
| `serial` | Awaits asynchronous handlers in registration order. Continues on `Continue` and stops on `Stop(value)` | Stops at the first failure without calling later handlers |
| `bail` | Uses the same early stopping rules as `serial` with synchronous handlers | Stops at the first failure |
| `waterfall` | Middleware wraps downstream calls through `next` and returns a value | Propagates the failure to the caller without rolling back downstream effects that have already occurred |

### Event keys and handlers

For each event key, specify the input type `I` and result type `O`. Use a different key for each dispatch mode. Import the following types from the public API package `ktmage/crystarium`. The `name` argument is a display name string for diagnostics.

| Type | Constructor | Handler |
| --- | --- | --- |
| `EmitKey[I, O]` | `EmitKey::new(name)` | Synchronous `(I) -> O raise` |
| `BailKey[I, O]` | `BailKey::new(name)` | Synchronous `(I) -> Decision[O] raise` |
| `ParallelKey[I, O]` | `ParallelKey::new(name)` | Asynchronous `async (I) -> O` |
| `SerialKey[I, O]` | `SerialKey::new(name)` | Asynchronous `async (I) -> Decision[O]` |
| `WaterfallKey[I, O]` | `WaterfallKey::new(name)` | Asynchronous `async (I, async (I) -> O) -> O` |

A `Decision` is either `Continue` or `Stop(value)`. A handler registered with a `WaterfallKey` receives `next` as its second argument to invoke the next step. See [Event dispatch modes](#event-dispatch-modes) for call order and results.

Create each key with `new(name : String)`. Its `id()` method returns a `KeyId`, and `name()` returns a `String` for diagnostics. Pass the same key value to both sender and receiver. An event won't reach handlers registered with a different key, even if the names match.

<details>
<summary>Create keys and get their IDs and display names</summary>

```mbti
pub fn[I, O] EmitKey::new(String) -> Self[I, O]
pub fn[I, O] EmitKey::id(Self[I, O]) -> KeyId
pub fn[I, O] EmitKey::name(Self[I, O]) -> String
pub fn[I, O] BailKey::new(String) -> Self[I, O]
pub fn[I, O] BailKey::id(Self[I, O]) -> KeyId
pub fn[I, O] BailKey::name(Self[I, O]) -> String
pub fn[I, O] ParallelKey::new(String) -> Self[I, O]
pub fn[I, O] ParallelKey::id(Self[I, O]) -> KeyId
pub fn[I, O] ParallelKey::name(Self[I, O]) -> String
pub fn[I, O] SerialKey::new(String) -> Self[I, O]
pub fn[I, O] SerialKey::id(Self[I, O]) -> KeyId
pub fn[I, O] SerialKey::name(Self[I, O]) -> String
pub fn[I, O] WaterfallKey::new(String) -> Self[I, O]
pub fn[I, O] WaterfallKey::id(Self[I, O]) -> KeyId
pub fn[I, O] WaterfallKey::name(Self[I, O]) -> String
```

</details>

### Subscribe and unsubscribe

```mbti
pub fn[I, O] Context::on_emit(Self, EmitKey[I, O], (I) -> O raise, priority? : Int32) -> Subscription raise
pub fn[I, O] Context::on_parallel(Self, ParallelKey[I, O], async (I) -> O, priority? : Int32) -> Subscription raise
pub fn[I, O] Context::on_bail(Self, BailKey[I, O], (I) -> Decision[O] raise, priority? : Int32) -> Subscription raise
pub fn[I, O] Context::on_serial(Self, SerialKey[I, O], async (I) -> Decision[O], priority? : Int32) -> Subscription raise
pub fn[I, O] Context::on_waterfall(Self, WaterfallKey[I, O], async (I, async (I) -> O) -> O, priority? : Int32) -> Subscription raise
```

```mbti
pub fn Subscription::new(() -> Unit) -> Self
pub fn Subscription::remove(Self) -> Unit
```

`ctx.on_emit(key, callback, priority=0)` and the other `on_*` methods take a matching key and handler and return a `Subscription`. Handlers with lower numeric priorities run first. Crystarium determines the [order within the same priority](#event-contract) at registration time. `subscription.remove()` removes just this subscription. Any subscriptions you don't remove end when their owner stops.

`Subscription::new(remove)` wraps a custom removal function. It doesn't register an event subscription by itself. Use `on_*` to subscribe to Crystarium events.

Share the following `tick` key between plugins. Once the receiving plugin finishes startup, a sender on the same event channel can call `ctx.emit(tick, "12:00")` to make the receiver print the time. If this is the only handler, the result is `[Success(())]`.

```moonbit
let tick : @crystarium.EmitKey[String, Unit] = @crystarium.EmitKey::new("tick")
// In the receiving plugin's startup function
let subscription = ctx.on_emit(tick, time => println(time), priority=0)
```

### Send events

```mbti
pub fn[I, O] Context::emit(Self, EmitKey[I, O], I) -> Array[Outcome[O]] raise
pub async fn[I, O] Context::parallel(Self, ParallelKey[I, O], I) -> Array[Outcome[O]]
pub fn[I, O] Context::bail(Self, BailKey[I, O], I) -> Decision[O] raise
pub async fn[I, O] Context::serial(Self, SerialKey[I, O], I) -> Decision[O]
pub async fn[I, O] Context::waterfall(Self, WaterfallKey[I, O], I, async (I) -> O) -> O
```

In the sending plugin, call the method for the key's dispatch mode on the plugin's own context. Pass an `input` value of the type specified by the key. The event goes to handlers registered in scopes that share the sender's event channel. You can't pass a key with a different dispatch mode or type.

You can send events while the plugin is `Starting` or `Active`. Even during startup, only published handlers receive events. The sender's unpublished handlers aren't called. Once Crystarium accepts a request to close the scope, it rejects sends with `Closed`. Even if the scope is still open, it raises `StaleContext` if stopping the activation has invalidated the regular context. `CleanupContext` has no methods for sending events.

### How waterfall returns values

In `ctx.waterfall(key, input, terminal)`, `terminal` is the last function in that dispatch. Pass it on every call. The key doesn't store it. Each registered handler receives the input and `next`. To continue, call `next(input)` with an input that matches the key's type. If dispatch reaches the end of the chain, Crystarium calls `terminal(input)`. If a handler returns without calling `next`, the terminal function doesn't run. Both the handlers and the terminal function can be asynchronous and must return a value of the type specified by the key.

A handler that calls `next` can transform the downstream value before returning it. Here's what each caller receives.

| Call awaiting a result | Value it receives |
| --- | --- |
| `next(input)` inside a registered handler | The value returned by the next handler, or by the terminal function for the last `next` call |
| `ctx.waterfall(...)` with registered handlers | The value returned by the first handler. If it transforms a downstream or terminal value, you get the transformed value |
| `ctx.waterfall(...)` with no registered handlers | The value returned by the terminal function |

If a handler stops the chain early, its return value goes back to the `next` call that invoked it. If the first handler stops the chain, its return value becomes the result of the dispatch.

For asynchronous dispatch, the caller awaits the result. Crystarium tracks each handler it calls and the terminal function as part of that dispatch. It includes them when requesting cancellation and waiting for completion. The following rules describe results and cancellation for each mode.

<a id="event-contract"></a>
### Event dispatch rules

An event key's input type, return type, and dispatch mode are fixed when you define it. Registration order here means ascending `priority`, then instance creation order, then handler registration order within the same activation. For `on_*` methods, `priority` defaults to 0. Restarting or replacing the same instance preserves its position. Removing an instance and registering it again gives it a new position. For order-sensitive operations such as `waterfall`, reordering handlers arbitrarily may change the result.

See [Event dispatch modes](#event-dispatch-modes) for the basic behavior and return value of each mode.

`serial` and `bail` use `Continue` and `Stop(value)` to decide whether to continue, not the truth value of the result. If there are no handlers, `emit` and `parallel` succeed with an empty result, and `serial` and `bail` return `Continue`. `waterfall` calls the required terminal function directly.

Every dispatch method, including `ctx.parallel`, `ctx.serial`, and `ctx.waterfall`, takes a snapshot of the handler list when you call it, before the first asynchronous wait. Handlers added during dispatch take effect on the next dispatch. Crystarium skips handlers removed before their turn. When a plugin stops, Crystarium requests cancellation of any asynchronous callbacks it registered that are still running and waits for them to finish.

The reports from `emit` and `parallel` keep one entry per handler in registration order as of the start of dispatch. Each entry is `Success(value)`, `Failed(error)`, `Cancelled`, or `Skipped`. A handler removed before it starts keeps its place in the array. Crystarium records `Cancelled` for a handler interrupted when its plugin stops. It still collects results for the remaining handlers.

### Cancel dispatch and event handlers

In `serial` and `waterfall`, if a running handler is canceled, dispatch ends with `DispatchCancelled` and no later handlers start. In the asynchronous modes `parallel`, `serial`, and `waterfall`, canceling the sender also requests cancellation of work still running as part of that dispatch. Crystarium waits for that work to finish before raising `ExecutionCancelled` at the sender's call site.

When event dispatch is canceled, cancellation of the sender takes precedence. An error a handler reports after cancellation doesn't turn the sender's task into a failure. This differs from `ctx.acquire`, which propagates the acquisition function's exception unchanged.

An asynchronous handler can propagate `DispatchCancelled` from a nested dispatch unchanged. If the handler raises this exception itself, Crystarium also treats it as a cancellation signal. For a synchronous handler, Crystarium preserves the source and cause of any exception in `DispatchFailed`, regardless of the exception type.

In `waterfall`, stopping a plugin triggers a cancellation request for any running handler that plugin registered. Crystarium immediately propagates the request to the entire dispatch, without waiting for the handler to finish. The cancellation request covers the following work in that dispatch:

- Downstream handlers that are still running.
- The terminal function if it's still running.
- Upstream handlers waiting for `next` to finish.

Crystarium waits for all of them to finish before raising `DispatchCancelled`. This cancellation doesn't affect other tasks in the same plugin or other dispatches.

In `waterfall`, call `next` at most once inside the callback that receives it. If you call it, wait for it to finish. Return without calling it to stop the chain early. Calling it twice raises `NextAlreadyCalled`, and calling it after the handler returns raises `NextAfterReturn`. If the handler returns without waiting for `next` to finish, Crystarium requests cancellation of downstream work, waits for that work to finish, and then raises `NextNotAwaited`. Crystarium also reports these exceptions as the cause of `DispatchFailed` along with information identifying the receiver.

These are Crystarium's typed APIs. They differ from [Cordis dispatch modes](https://github.com/deepseek-ai/deepseek-harness/blob/master/docs/cordis-primer.md#dispatch-modes) in several ways, including how they distinguish synchronous from asynchronous handlers and how they aggregate failures.

## Loader and configuration changes

Use [Handle](#handle) when the host needs to request a specific change, such as replacing a single registration. Use `Loader` when you want to supply the full list of desired registrations each time and apply only the differences. Pass an array that describes the entire configuration you want to keep, not just the changes.

### Apply a declared configuration

```mbti
pub fn Loader::new(Scope) -> Self
pub fn Entry::new(String, Plugin[Json], Json, enabled? : Bool) -> Self
pub async fn Loader::reconcile(Self, Array[Entry]) -> Unit
pub fn Loader::snapshots(Self) -> Array[EntrySnapshot]
pub async fn Loader::close(Self) -> Unit
```

In `ktmage/crystarium/loader`, call `Loader::new(scope)` with an open scope managed by the host. The `reconcile(entries)` call takes an array of entries created with `Entry::new(id, plugin, config, enabled=true)` and waits for the operation to complete. Supply the plugin as a `Plugin[Json]`. The loader rejects the request before changing the configuration if an ID is empty, an ID appears more than once in the request, or configuration validation fails.

Use `id : String` as a stable name for the same registration across requests. The `config : Json` field holds the settings to pass to the plugin at startup. If you omit `enabled : Bool`, it defaults to `true`. This example starts with an existing `plugin : Plugin[Json]` and switches the entry from enabled to disabled without changing its ID.

```moonbit
let loader = @loader.Loader::new(runtime.root())
let entry = @loader.Entry::new("clock", plugin, { "time": "12:00" })
loader.reconcile([entry])
loader.reconcile([{ ..entry, enabled: false }])
let records = loader.snapshots()
loader.close()
```

`snapshots()` returns an `Array[EntrySnapshot]` sorted by declared ID. In each element, `id : String` and `enabled : Bool` describe the declaration, and `instance : Snapshot?` describes the actual registration. After the second call in the example, `clock` has `enabled: false` and `instance: None`. After `reconcile([])`, it no longer appears in the list.

| Change to the declaration | Loader behavior |
| --- | --- |
| The ID, plugin definition identity, JSON settings, and enabled flag are unchanged | Keeps the current activation. Reordering the array alone does not trigger a restart. If an enabled registration is in the `Failed` state, however, the loader tries to replace it. |
| The definition or settings change for the same enabled ID | Replaces the plugin on the same instance. Also restarts consumers whose provider gets a new activation. |
| You enable a new ID | Registers the plugin. If required services are missing, the request can complete with the instance in `Waiting`. |
| You disable an ID or omit it from the array | Waits for the plugin to stop and for removal to complete. Keeps disabled IDs in the declaration. |
| You enable a disabled ID again | Creates a new instance under the same declared ID. |

### When a configuration change fails

Use `@loader.LoaderError` to identify the error. `InvalidEntry(id)` indicates an empty or duplicate declared ID. Configuration validation can also raise an exception before the loader applies any changes. If an operation does not succeed while the loader is applying changes, the cause includes `ApplyFailed(id, result)`, where `result` is an [OperationResult](#read-an-operationresult).

If the loader fails to apply a change, it tries to restore the last successful configuration in full. `ReconcileFailed(cause, None)` means restoration succeeded. `ReconcileFailed(cause, Some(rollback))` means restoration is also incomplete. In the latter case, the loader retains any pending cleanup and resumes restoring the previous configuration at the start of the next request. If recovery fails again, the loader returns `RecoveryFailed(cause)` without applying the new configuration. Use `snapshots()` to compare the declared IDs with the actual state.

The loader restores the configuration by stopping and restarting plugins. You can observe intermediate state changes. This is not a transaction that restores the IDs of removed instances or undoes external output. If two entries swap the keys they provide, the order of the changes can cause a conflict. First apply a configuration that disables the entries, then enable them again.

The loader processes requests one at a time. Once it starts applying a change, it waits for the change or the rollback to finish, even if the caller is canceled, so that cleanup is not abandoned. Do not modify the handles or scopes it manages through another API at the same time. `close()` removes all managed entries but leaves the scope supplied by the host open. After it succeeds, the loader rejects new requests with `Closed`. Calling `close()` again has no effect.

### Code loading and HMR

```mbti
pub fn Resolver::new(async (ModuleRef) -> Plugin[Json]) -> Self
pub async fn Loader::reload(Self, Array[ModuleEntry], Resolver) -> Unit
```

`loader.reload(entries, resolver)` takes an array of `ModuleEntry` values. For each entry, specify `id : String`, `config : Json`, and `enabled : Bool`, and use `module_ref : ModuleRef` in place of a plugin definition. In `ModuleRef`, `source : String` identifies what to load and `revision : String` identifies its version. The host passes `Resolver::new` an async function that takes a reference and returns a `Plugin[Json]`. Crystarium resolves and validates the required definitions before applying any differences. A failure or cancellation during preparation does not stop the current activations.

The loader reuses the same definition for the same `source` and `revision`. Assign a new `revision` whenever the code changes. The cache retains only the definitions referenced by the last successful `reload`. The loader resolves and validates disabled entries as well, so you can catch problems with the code before enabling them.

The host fetches the code, detects changes, and loads the code for execution. When preparing definitions in the resolver, do not hold on to resources. Acquire them during plugin startup instead. Crystarium does not include an adapter that loads arbitrary JS files or Wasm binaries directly. JS and Wasm use the same loader to apply revision changes, stop and restart plugins, and restore the configuration.

### Example of a revision change

[Set up your environment](#set-up-your-environment), then run `mise exec -- moon run examples/reload --target js` or `mise exec -- moon run examples/reload --target wasm` from the repository root. The `examples/reload` example imports `ktmage/crystarium/loader` in addition to the packages used in the clock example.

The following code passes the same declaration twice, then changes only the revision. The second call does not restart the display plugin, so the output consists of two lines: `v1` and `v2`.

```moonbit
///|
async fn main {
  @async_driver.with_driver(driver => {
    let runtime = @crystarium.Runtime::new(driver)
    let loader = @loader.Loader::new(runtime.root())
    let key : @crystarium.ServiceKey[String] = @crystarium.ServiceKey::new(
      "version",
    )
    let display : @crystarium.Plugin[Unit] = @crystarium.Plugin::new(
      (ctx, _) => println(ctx.service(key).call(version => version)),
      requires=[{ key: key.id(), required: true, }],
    )
    ignore(runtime.root().install(display, ()).1.wait())
    let resolver = @loader.Resolver::new(reference => {
      @crystarium.Plugin::new(
        (ctx, _) => ctx.provide(key, reference.revision),
        provides=[key.id()],
      )
    })
    let entry : @loader.ModuleEntry = {
      id: "version-service",
      module_ref: { source: "version", revision: "v1", },
      config: null,
      enabled: true,
    }
    loader.reload([entry], resolver)
    loader.reload([entry], resolver)
    loader.reload(
      [{ ..entry, module_ref: { source: "version", revision: "v2", }, }],
      resolver,
    )
    loader.close()
    ignore(runtime.close().wait())
  })
}
```

## Command service

The `ktmage/crystarium/extensions/commands` extension lets you register functions by name. Each function takes a string and returns a string. The extension does not start a command-line interface or parse command-line arguments. It also illustrates how a service can [undo a registration when the caller stops](#reversible-service-operations).

### Provide a registry

```mbti
pub fn CommandRegistry::new() -> Self
pub fn CommandRegistry::plugin(Self, ServiceKey[Commands]) -> Plugin[Unit]
```

The host manages registered names separately for each registry. The following snippet provides the service in the root scope of `runtime`. The consumer must declare the same `key.id()` with `required: true`.

```moonbit
let key : @crystarium.ServiceKey[@commands.Commands] = @crystarium.ServiceKey::new("commands")
let registry = @commands.CommandRegistry::new()
let (_, installed) = runtime.root().install(registry.plugin(key), ())
wait_for_change(installed)
```

### Register and run commands

```mbti
pub fn Commands::register(Self, String, (String) -> String raise) -> (async () -> Unit) raise
pub fn Commands::execute(Self, String, String) -> String raise
pub fn Commands::names(Self) -> Array[String] raise
```

`register(name, run)` returns an async function that undoes only that registration. Run the following code in the consumer's startup function to print `hello` and immediately remove the registration. If you do not explicitly undo the registration, Crystarium undoes it when the plugin that registered the command stops.

```moonbit
ctx.service(key).call(commands => {
  let remove = commands.register("echo", input => input)
  println(commands.execute("echo", "hello"))
  remove()
})
```

`execute(name, input)` returns the result of the synchronous function `run(input)` or propagates its exception. Both `register` and `execute` prepend a prefix to the name if the [service metadata](#service-metadata) includes a `prefix` string. `names()` returns all names in the registry, including their prefixes, in ascending order. A `prefix` does not provide access control.

The `CommandError` variants are `DuplicateCommand(name)` for a name already in use, `UnknownCommand(name)` for an unregistered name, and `InvalidPrefix` for a prefix that is not a string. Check the name and service metadata instead of trying to recover by removing another registration. If you undo a registration and someone registers a new command under the same name, the old undo function cannot remove the new registration.

## Async driver

`Driver` is the interface Crystarium uses to start async work in the host environment, request cancellation, and receive confirmation that the work has finished. In most cases, use the bundled adapter.

### Use the default driver

```mbti
pub async fn[T] with_driver(async (Driver) -> T) -> T
```

In `ktmage/crystarium/adapters/async_driver`, `@async_driver.with_driver(body)` passes `body` a driver that uses a MoonBit task group. It returns the callback's result of type `T`. Inside `body`, create the [Runtime](#runtime-and-scope) and close the entire runtime before returning. Do not reuse the driver after `with_driver` returns.

```moonbit
@async_driver.with_driver(driver => {
  let runtime = @crystarium.Runtime::new(driver)
  // Register plugins and run the application here
  wait_for_change(runtime.close())
})
```

`wait_for_change` is defined in the [clock example](#registration-and-updates). In a real application, check for [pending cleanup](#pending-cleanup) if cleanup fails.

### Connect a host environment

```mbti
pub fn Driver::new((async () -> Unit, (Completion[Unit]) -> Unit) -> CancelHandle) -> Self
pub fn Driver::start(Self, async () -> Unit, (Completion[Unit]) -> Unit) -> CancelHandle
pub fn CancelHandle::new(() -> Unit) -> Self
pub fn CancelHandle::cancel(Self) -> Unit
```

1. In the host, pass a synchronous function to `Driver::new(launch)`. When Crystarium calls `driver.start(body, completed)`, `launch` starts the async function `body()` and returns `CancelHandle::new(cancel)`.
2. When Crystarium calls `cancel_handle.cancel()`, have the host signal cancellation to the work in progress. Do not report completion just because cancellation was requested.
3. Once the work actually ends, call `completed` exactly once. Pass `Completion::Succeeded(())` for normal completion, `Completion::Failed(error)` for an exception, or `Completion::Cancelled` if the work ended in response to cancellation.

Without a completion notification, Crystarium cannot confirm that the work has ended. Any cleanup or replacement that depends on it cannot proceed. A [timeout](#set-a-timeout) limits how long the host waits for a result. It does not forcibly terminate the task.

## Plugin SDK, build, and distribution

This section specifies the planned facilities that let plugin authors write plugins in their own language and libraries, build them, and distribute them. They are not included in the current development version of 0.1.0. The basic behavior of services, contexts, startup, shutdown, and replacement is specified in the existing sections from [From registration to shutdown](#from-registration-to-shutdown) through [Environments and compatibility](#environments-and-compatibility).

The repository contains a prototype of the SDK, build, and distribution facilities under `sdk/`, implementing part of this section. It covers Rust, TypeScript, and Python with the `hybrid`, `wasm-only`, and `native-embedded` profiles, and limits authority through a workspace capability and a host-owned allowlist. See the [Japanese README](https://github.com/ktmage/crystarium/blob/main/sdk/README.ja.md) and the [English README](https://github.com/ktmage/crystarium/blob/main/sdk/README.md) for details. The prototype does not generate SDKs or general applications and does not implement this section's full specification.

### Writing plugins

A plugin author uses the SDK for their language and a service contract. A service contract defines a service's name, typed inputs and outputs, errors, events, usage conditions, and versions. A plugin declares the service contracts it provides and uses, and the SDK is generated from the service contracts. The SDK provides typed service calls, events, startup and shutdown, cancellation, and declarations of required capabilities.

Authors implement service behavior in their language and with its libraries. When calling another plugin's service, they do not write the provider's language, execution mode, connection endpoint, serialization format, or startup order. Crystarium waits until the required services are available, then stops and restarts consumers when a provider is stopped or replaced.

Providers and consumers use the same service contract. A consumer can call a service through the SDK for that contract without knowing the provider's language or execution mode. The provider's implementation language does not change the types or meaning of the SDK's methods. This is not a compatibility layer for running existing plugins unchanged.

### Plugin packages

A plugin package contains a manifest, service contracts, execution artifacts, required capabilities, and execution mode. The manifest contains at least the following information. The field names and file format are undecided.

| Field | Contents |
| --- | --- |
| Name and version | The name that identifies the package and the versions of the service contracts and implementation |
| Provided services | The service contracts and versions that this plugin implements |
| Required services | The service contracts and versions that this plugin requires |
| Required capabilities | The host capabilities the plugin needs, such as files, network, and child processes |
| Execution mode | Whether the plugin runs as a Wasm component or in a native host, the SDK it uses, and the runtime it requires |
| Execution artifacts | The component itself, the native-host program, and configuration and assets |
| Build information | The toolchain used and the versions of the service contracts |

### Building and testing

A plugin author builds a plugin package, tests it in a local test host, and then distributes it. The build and test operations return the following results.

| Operation | Input | Result |
| --- | --- | --- |
| Build a plugin | Service contracts, manifest, plugin source | Plugin package |
| Test a plugin | Plugin package, mock services | Test results for registration, startup, shutdown, and replacement |
| Build an application | Plugins to use, distribution profile | Application artifact |

Building a plugin generates the SDK for its language from the service contracts and uses the language's toolchain to produce the execution artifacts. Before completing the package, the build verifies that the execution artifacts provide the declared service contracts and match the types of the service contracts they use. Crystarium does not replace language compilers or package managers; it invokes each language's toolchain.

Building an application selects the plugins and distribution profile and checks whether the required services, capabilities, host facilities, and execution modes can be satisfied for that profile. If they cannot, the build reports which plugin and condition do not match and does not complete the artifact.

The test host supplies mock services in place of other plugins. It lets the author check registration, startup, shutdown, and replacement without assembling the real application. The names of build and test operations, the command-line interface, and error identifiers are undecided.

### Distribution profiles

An application artifact takes one of the following forms, depending on its distribution profile.

| Distribution profile | Plugins | Final artifact | Runs on | Conditions |
| --- | --- | --- | --- | --- |
| wasm-only | All Wasm components | A single Wasm artifact containing Crystarium and the plugins | A compatible Wasm host | Every plugin is a Wasm component and the required host imports are provided. Native-host plugins cannot be included |
| hybrid | Wasm components and native-host plugins | A single bundle containing the Crystarium host, the execution artifacts of all plugins, and the native-host runtimes | The target OS | The target OS and the native-host runtimes are required. This is not a single Wasm artifact |
| native-embedded | Wasm components | A single native executable containing the Crystarium host and Wasm components | The target OS | The host embeds the ability to run Wasm components. This is not a deployment to a Wasm environment |

The SDK type determines the execution artifact that is built and the distribution profiles that are available. The following table shows examples of the intended combinations. The first languages and SDKs to be supported are undecided.

| SDK type | Execution artifact built | Available distribution profiles |
| --- | --- | --- |
| SDK for Wasm (Rust, MoonBit, etc.) | Wasm component | wasm-only, hybrid, native-embedded |
| SDK for Node.js (TypeScript, etc.) | Execution artifact that runs in a Node.js host | hybrid |
| SDK for Python | Execution artifact that runs in a Python host | hybrid |

Clients such as CLIs, TUIs, and web screens are not included in the application artifact. Clients connect through the API provided by the host.

### Conditions for a single Wasm artifact

A single Wasm artifact can be distributed as a `.wasm` file, but it is not an execution environment. It is loaded by a Wasm host that runs Crystarium and the plugins. The artifact uses files, network, child processes, and other facilities through the imports provided by the host. Facilities that the host does not provide cannot be used.

A single Wasm artifact is possible only when every plugin is built as a Wasm component and the required service contracts and host imports are available. Native libraries of Node.js or Python, code that directly uses the GPU, and plugins that require an SDK available only in a native host cannot be included. The application build verifies that the host provides the required facilities.

When components are statically composed into one Wasm artifact, Crystarium does not guarantee plugin replacement or restart while the application is running. If these operations are required, choose a distribution form in which the host dynamically loads multiple Wasm components. A hybrid bundle packages such a host and its plugins together. Even when Crystarium and the plugins are combined into Wasm, the OS facilities and client API provided by the host remain.

### Build and runtime errors

When a condition is not met, the build and runtime behave as follows.

| Condition | When it is known | Behavior |
| --- | --- | --- |
| A plugin's execution mode does not match the distribution profile | Application build | The build does not complete the artifact |
| No selected plugin or host facility provides a required service contract | Application build | The build does not complete the artifact |
| A required capability or host facility is missing | Build or before startup | The build does not complete the artifact, or the plugin does not start |
| Service contract, plugin, or Crystarium versions do not match | Build or before startup | The build does not complete the artifact, or the plugin does not start |
| A required service is not yet available | Startup | The plugin waits and starts when a provider starts |
| The other side of a service call has stopped or communication fails | Call | The error is returned to the caller. Cleanup follows [Startup and shutdown](#startup-and-shutdown) |

Build errors identify the plugin, service contract, capability, execution mode, or distribution profile that does not meet the conditions. The notation for service contracts and the error names for build operations are undecided.

### Unresolved items

- The notation for service contracts and the method for generating SDKs for each language.
- The first languages and SDKs to be supported and the order of subsequent support.
- The names of build and test operations, the command-line interface, and the file formats for manifests and packages.
- The communication method between a native host and Crystarium, including how services, events, cancellation, and streams are passed.
- How to handle plugin replacement and restart during execution in wasm-only.
- The Wasm host environments and minimum versions targeted by a single Wasm artifact.
- Build reproducibility and the extent to which the same inputs can produce the same artifact.
- The runtime environments and minimum versions for each distribution profile.

## Startup and shutdown

The state of a registration and the [result of a change request](#read-an-operationresult) for that registration can change independently. When stopping a plugin, distinguish a request to cancel work from confirmation that the work has actually ended.

<a id="what-happens"></a>

<a id="state-contract"></a>
### State and completion

See [State names](#instance-states) for the meaning of each state. The following diagram shows what happens when you change the settings, definition, or dependencies without removing the registration. The arrows show how the instance changes state, assuming startup and shutdown both succeed.

```mermaid
stateDiagram-v2
    state "Waiting to start (Waiting)" as Waiting
    state "Startup in progress (Starting)" as Starting
    state "Running (Active)" as Active
    state "Stop in progress (Stopping)" as Stopping
    Waiting --> Starting: All required services are available
    Starting --> Active: Startup completes
    Active --> Stopping: Settings, definition, or<br/>dependencies change
    Stopping --> Starting: Cleanup finishes and all required services are available
    Stopping --> Waiting: Cleanup finishes and required services are missing
```

For state changes and retries after a failure, see [Errors and recovery](#error-contract).

If missing dependencies are the only issue, the instance enters `Waiting`. Crystarium automatically reevaluates it when a provider becomes available. If an instance fails during startup or while running, Crystarium does not keep retrying just because a dependency becomes available again. It waits for `retry()`, `update()`, or `replace()`. Crystarium rejects `retry()` with `StopFailed` while the previous activation or its cleanup is still in progress. If the stop failed, call `retry_stop()` first. If the stop is still in progress, wait for the result.

By the time an instance reaches `Removed`, all tasks, function calls, event subscriptions, child scopes, and cleanup functions that the instance started or registered through Crystarium have ended. A successful `runtime.close()` provides the same guarantee for every scope. Crystarium does not guarantee that work the host runs without registering it with Crystarium will stop.

<a id="service-contract"></a>
### Dependencies and replacement

- A plugin starts when all its required dependencies are available. Missing optional dependencies do not block startup.
- When a service gets a different provider, Crystarium stops and reevaluates its consumers, whether the dependency is required or optional. This also applies when a previously unavailable optional dependency becomes available.
- Crystarium rejects attempts by multiple instances to provide the same key in the same service realm.
- Crystarium stops consumers before their providers. A consumer that is stopping can still use the providers it already acquired for cleanup.
- Crystarium does not expose the replacement service until all work from the previous activation has ended. `Handle.replace` alone does not automatically restore the old definition. The [loader](#apply-a-declared-configuration) restores the declared configuration.
- A `ServiceRef` is valid only for the activation that obtained it. Crystarium rejects new calls from an activation that has ended instead of silently redirecting them to the next activation.

### Plugin startup and shutdown

To complete startup, provide every service listed in the plugin definition. If startup fails, Crystarium does not expose the services. It runs cleanup to close open files, connections, and other resources.

Event handlers become eligible to receive calls only when the instance enters `Active`. Tasks started during startup belong to the same activation. Crystarium stops them if startup fails.

Accessing an undeclared dependency or providing an undeclared service is an error. When a service provider changes, Crystarium ends the current activation and restarts the plugin. A running plugin never switches to a different provider without a restart.

### Overlapping changes

Once Crystarium begins to stop an activation, it continues even if the operation is canceled or another request takes over the same target. If cleanup has already failed, Crystarium reports that failure to the new request as well so you can resume with `retry_stop()`. During a retry, the instance returns to the stopping state. Crystarium does not report completion until the cleanup function returns. Providers keep the services needed for cleanup available until all dependent plugins have stopped.

Crystarium applies ordinary configuration changes in the order it accepts them. If two requests affect any of the same instances, the later request waits for the earlier result to become final. If their effects do not overlap, the later request can proceed before the earlier startup or stop operation finishes. Removal and close requests [can stop a plugin during startup](#request-removal-or-closure-during-startup) without waiting for an earlier change to finish.

### Request removal or closure during startup

When Crystarium accepts `handle.remove()`, `scope.close()`, or `runtime.close()`, it blocks new registrations and changes for the target and requests cancellation of any startup in progress. It still stops plugins in the order required by their service dependencies. It waits for cleanup already in progress instead of requesting cancellation.

An earlier operation that can no longer complete gets a final result of `Cancelled`. The result includes the ID of the operation that caused the cancellation and the state at that point. Results that are already final do not change. Work outside the scope of the closure continues if it can. Crystarium does not stop it just because it was part of a canceled request.

The operation that requested the stop waits for the target and all work that must end before it. Even if a late notification reports that startup succeeded, Crystarium does not expose services from a plugin that must stop. If cleanup fails, the operation returns `Failed`. Crystarium records the exception that caused the failure in `Failure` and retains the unfinished work.

The following diagram shows a network request that responds to cancellation during startup, followed by successful cleanup. Cancellation of the registration request and completion of runtime shutdown are separate results.

```mermaid
sequenceDiagram
    participant H as Host
    participant R as Crystarium
    participant P as Plugin starting up
    H->>R: install
    R->>P: Begin startup
    Note over P: Waiting for a network response
    H->>R: runtime.close
    R-->>H: install returns Cancelled
    R->>P: Request cancellation of startup work
    P-->>R: Cancellation and cleanup complete
    R-->>H: close completes
```

## Errors and recovery

<a id="error-contract"></a>

First, check whether the call raised an exception or an accepted change failed. `Waiting` means the instance is waiting for dependencies. `WaitTimeout` means the wait timed out. Neither alone means that the change failed.

### Identify when a failure occurred

If Crystarium cannot accept a request, the call raises an exception. If the request fails after acceptance, the operation returns `OperationResult::Failed`. Each `Failure` identifies the target, the activation, the phase in which the error occurred, and the cause. You can also inspect this record when you query the state. The exact wording of error messages is not part of the contract.

Use `Failure.instance : InstanceId` and `activation : ActivationId?` to identify the affected instance and activation, then check `phase : Phase` and `cause : Error`. `Request` refers to the conditions for applying a change, `Start` to startup, `Run` to a running activation, and `Stop` to stopping. `Phase` also includes `Observe`, but to retrieve exceptions raised by the observer itself, use [observation_errors](#when-you-receive-state-notifications).

For events, `EventFailure` contains the `runtime`, `scope`, `instance`, `activation`, and `key` IDs, along with `cause : Error`. Unlike the `Failure` record for a change request, this record tells you which plugin failed to handle which event.

Even when the cause is the same, the point at which Crystarium rejects the change determines how it reports the error and whether the original activation keeps running.

| When validation occurs | How Crystarium reports the error | Original activation |
| --- | --- | --- |
| Before accepting the request | The call raises an exception. | Keeps running. |
| Before starting to apply an accepted request | `Failed` with `Failure.phase` set to `Request`. | Keeps running. |
| When applying the replacement definition after the original activation stops | `Failed` with `Failure.phase` set to `Request`. | Already stopped. Crystarium does not restore it automatically. |

### Causes and next steps

Use `@crystarium.CrystariumError` to distinguish `Closed`, `StaleContext`, `InvalidConfig(Error)`, `ContractViolation(String)`, `StopFailed`, `ReentrantOperation`, `WaitTimeout`, `ExecutionCancelled`, and `DispatchFailed(EventFailure)`. For example, [catch WaitTimeout](#set-a-timeout) when only the wait has ended.

The table also covers other errors involving dependencies, events, and resource acquisition, as well as states that can look like failures. The respective packages handle [loader failures when applying changes](#when-a-configuration-change-fails) and [command errors](#register-and-run-commands).

| Condition or error | Result or state | How to recover and what remains |
| --- | --- | --- |
| Invalid settings: `InvalidConfig` | Crystarium rejects the request. | Fix the settings. The previous configuration keeps running. |
| Duplicate provider: `ProviderConflict` | The call raises an exception or the request fails, depending on [when validation occurs](#identify-when-a-failure-occurred). | Fix the [service realm](#scope-contract) or configuration. Do not take over a key held by another registration. |
| Circular service dependencies: `DependencyCycle` | Crystarium rejects the request and identifies the plugins in the cycle. | Review the services each plugin requires. If Crystarium rejects the request before it starts stopping plugins, existing activations keep running. |
| Missing required services | The state is `Waiting`, and the result includes the missing keys. | Register a provider. Crystarium automatically reevaluates the dependencies. |
| Violation of a declaration: `ContractViolation` | The result identifies the failed operation. A violation during startup counts as a startup failure. | Correct the definition or the call. Files, connections, and other resources opened during startup are closed. |
| Startup error | The state is `Failed`, and `Failure.phase` is `Start`. | Once cleanup finishes, call `retry`, `update`, or `replace`. |
| Error in a task started with `ctx.spawn` | Crystarium stops the activation and sets the state to `Failed`. `Failure.phase` is `Run`. | Dependent plugins also stop. Unrelated plugins keep running. |
| Event error: `DispatchFailed(EventFailure)` | The failure result depends on the dispatch mode. | Side effects that have already occurred remain in place. An event failure alone does not trigger an automatic retry. |
| Cancellation while an event handler is running: `DispatchCancelled` | The cancellation result depends on the dispatch mode. | Side effects that have already occurred remain in place. The caller decides whether to resend the event. |
| Cleanup error | The state is `Failed`, and `Failure.phase` is `Stop`. Compare `CleanupFailed(registration ID, cause)` with `pending_cleanup`. | Cleanup in the same context stops at the first failure. Files, connections, and other resources not yet closed remain open. |
| Change canceled by a stop request: `Cancelled` | The result of the canceled request includes the ID of the request that caused the cancellation. | Wait for the operation that requested the stop to complete. The canceled request's result does not change. |
| Cancellation during acquisition: `AcquisitionCancelled` | `ctx.acquire` ends without returning a value. | The registered cleanup function closes the resource even if acquisition succeeds later. |
| Sender of an async event stops: `ExecutionCancelled` | The call raises an exception after all work for that dispatch has ended. | The application decides whether to resend the event. |
| Timeout while waiting for completion: `WaitTimeout` | The operation remains in progress. | Check the same operation again. A timeout does not mean that a stop or rollback has completed. |
| Reference to an activation that has ended: `StaleContext` | Crystarium rejects new operations. | Obtain a new reference in the current activation. Do not reuse an old reference in the next activation. |
| Already closed: `Closed` | Crystarium rejects registrations, updates, and event dispatches. | Create a new runtime or scope. |
| Invalid reentry: `ReentrantOperation` | Crystarium rejects attempts to wait for an operation on the same runtime from a plugin function that Crystarium calls. | Pass the change request to the host and have it act after the current function returns. |
| Incomplete stop: `StopFailed` | An activation still needs to stop, or a change needs to resume. | Choose between [retry and retry_stop](#retry-startup-or-resume-a-stop). |
| Both a nested operation and its undo fail: `EffectFailed` | Crystarium retains both the original exception and the exception raised during undo. | Crystarium retries any pending undo actions when the parent stops. |
| Metadata merge failure: `InvalidMetadata` | The default merge rule received a value other than an object. | Correct the [service metadata](#service-metadata) or define a custom `merge`. |

### Pending cleanup

Crystarium does not replace an activation until it can confirm that the activation has stopped. It also keeps the providers of services needed for cleanup. If a cleanup function raises an exception, Crystarium cannot tell how much work the function completed, so it treats that cleanup as incomplete.

When you write a plugin, make sure you can safely rerun each cleanup function if it fails partway through. Crystarium runs functions registered in the same context one at a time, in reverse registration order.

A retry resumes with the function that failed and skips functions that already completed. Crystarium leaves files, connections, and other resources acquired earlier open because the retry might need them. It does not automatically undo writes or network requests made by the application.

### State after retrying cleanup

The result of `retry_stop()` depends on the state of the change associated with the handle.

| When you call it | What it returns |
| --- | --- |
| A stop failure has interrupted the change | A new operation that resumes pending cleanup and the entire change. |
| The change is in progress | The same operation. Crystarium does not start another retry. |
| No change is associated with the handle | An already completed operation with a `Succeeded` result that includes the current snapshot. Nothing starts or stops. |

If the stop failed, Crystarium keeps the original failure result. The retry result includes the ID of the operation it resumed and the affected instances. If the retry starts a new activation, it waits for the outcome of that startup.

Suppose you replace provider P and cleanup fails for plugin C, which must stop first. Calling `retry_stop()` on either P's handle or C's handle resumes the same replacement. The new operation performs the following steps before returning its result:

1. Retry C's pending cleanup.
2. Stop P and start it with the new definition.
3. Restart C or, if required services are missing, leave it waiting to start.

The operation does not report success after stopping only C while P's replacement is still pending.

If you call `retry_stop()` from another handle while a retry of the same change is in progress, you get the same operation. While any part of the failed change remains unfinished, Crystarium rejects new updates or replacements for the affected instances with `StopFailed`. If you request removal or closure, Crystarium stops the target without restarting it. If removing only the failed instance allows the original change to proceed, Crystarium creates a new operation for the remaining instances and continues. You can get its ID from state notifications and snapshots. The original failure result does not change.

Use the following table based on the purpose of the change you are resuming, not the individual reasons why other plugins stopped with it.

| Original reason for the stop | What happens after cleanup finishes |
| --- | --- |
| Error during startup or in a task started through Crystarium | The instance returns to `Failed` with cleanup complete, and the current operation succeeds. To start the instance again, make a separate request such as `retry`. |
| Dependency change | Crystarium reevaluates the current dependencies and either starts the plugin or puts it in `Waiting`. |
| `update` or `replace` | Crystarium tries to start the plugin with the new settings or definition from the accepted request. |
| `remove` or closure of the scope or runtime | Crystarium completes removal. |

If both startup of the replacement and the subsequent cleanup fail, use the row for “Error during startup or in a task started through Crystarium.” In this case, `retry_stop()` retries only cleanup. Once cleanup completes, the operation succeeds and leaves the instance in `Failed`. Even if a replacement request triggered startup, you must make a separate request such as `retry()` to start the instance again. If a stop failure interrupts a close operation, call the same `close()` again to try to finish the remaining work.

## Environments and compatibility

This guide covers the development version of the MoonBit module `ktmage/crystarium`. I/O implementations vary by environment, but service selection, the order of stops and replacements, and how you interpret event and change results are the same across environments.

### Stopping work in the host environment

Plugins register tasks started through Crystarium and cleanup functions that close files, connections, and other resources. Give CPU-bound work opportunities to respond to cancellation. For external I/O, use the host's mechanisms to request cancellation and detect completion.

For the JavaScript `js` target, use Node.js. For the WebAssembly `wasm` target, use `moonrun`, which comes with MoonBit. Both use `moonbitlang/core/async` from the standard library for async work. The same public API and async behavior have been tested on both targets with MoonBit 1.0.0-rc2. Testing does not cover `wasm-gc`, native, or browser I/O. Plans for testing with the final 1.0 release and the minimum supported version are still undecided.

Start async work through the [driver](#async-driver). When switching environments, verify that the [clock example](#run-the-clock-example) and the [revision change example](#example-of-a-revision-change) produce the same output as before. Also verify that release functions run only after the work you asked to stop has ended.

### Scope of the guarantees

| Aspect | How to verify it and what limits apply |
| --- | --- |
| Independence of operations | Register [commands with different names](#register-and-run-commands). After removing one, you can still run the other. You cannot freely reorder or undo operations such as dispatching order-sensitive events or sending data to external systems. |
| Impact of a failure | Crystarium follows service dependencies to consumers and ownership relationships to children, stopping the affected plugins. Use [Snapshot](#snapshot-fields) to verify that registrations with neither relationship keep running. |
| Records and retries | Use [OperationId](#track-a-configuration-change-to-completion) to distinguish the result of the original request from the result of a retry. The host is responsible for preserving history across process restarts. |
| Performance | Vary the number of registrations, dependencies, and subscriptions. Measure the time from registration to startup and from sending an event to receiving it. Time replacements and stops, and measure memory use over repeated operations. Account separately for time spent in the services themselves and time spent waiting for external I/O. No upper bounds have been set yet. |

### Versions and distribution

Crystarium uses the MIT license. The distribution method and the policy for maintaining public API compatibility across releases are still undecided. The distribution profiles described in Plugin SDK, build, and distribution are also planned and not yet implemented. The current [run instructions](#set-up-your-environment) apply to the examples included in the repository.
