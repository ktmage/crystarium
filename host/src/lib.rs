use std::collections::{HashMap, HashSet};

use anyhow::{Context, Result, bail};
use sha2::{Digest, Sha256};
use wasmtime::component::{Accessor, FutureReader, Resource, ResourceTable, StreamReader};

use crate::exports::crystarium::core::operations::{LoaderEntry, OperationResult, Phase, State};

pub mod api;
pub mod config;

use config::{Diagnostics, HostConfig};
use wasmtime::{Store, StoreLimits};
use wasmtime_wasi::{WasiCtx, WasiCtxView, WasiView};

#[derive(Clone, Copy, Debug)]
pub struct LifecycleFlags {
    pub start: bool,
    pub stop: bool,
    pub cleanup: bool,
    pub validate: bool,
}

#[derive(Clone, Debug)]
pub struct ComponentMetadata {
    pub identity: String,
    pub lifecycle: LifecycleFlags,
    pub provides: Vec<crate::crystarium::runtime::types::Service>,
    pub requires: Vec<crate::crystarium::runtime::types::Requirement>,
    pub event_imports: Vec<crate::crystarium::runtime::types::Event>,
    pub event_exports: Vec<crate::crystarium::runtime::types::Event>,
}

#[derive(Clone, Copy)]
pub enum PluginKind {
    Basic,
    Provider,
    Consumer,
    ConsumerV2,
    OptionalConsumer,
    Minimal,
    NoStart,
    Sender,
    Receiver,
}

struct PluginError {
    kind: String,
    detail: Option<String>,
}

pub struct HostDefinition {
    identity: String,
    lifecycle: LifecycleFlags,
    provides: Vec<crate::crystarium::runtime::types::Service>,
    requires: Vec<crate::crystarium::runtime::types::Requirement>,
    event_imports: Vec<crate::crystarium::runtime::types::Event>,
    event_exports: Vec<crate::crystarium::runtime::types::Event>,
}

impl HostDefinition {
    fn from_metadata(metadata: &ComponentMetadata) -> Self {
        Self {
            identity: metadata.identity.clone(),
            lifecycle: metadata.lifecycle,
            provides: metadata.provides.clone(),
            requires: metadata.requires.clone(),
            event_imports: metadata.event_imports.clone(),
            event_exports: metadata.event_exports.clone(),
        }
    }
}

async fn instantiate_plugin_lifecycle(
    store: &mut wasmtime::Store<HostState>,
    kind: PluginKind,
    component: &wasmtime::component::Component,
    linker: &wasmtime::component::Linker<HostState>,
) -> wasmtime::Result<PluginLifecycle> {
    match kind {
        PluginKind::Basic => {
            let plugin =
                plugin_bindings::Plugin::instantiate_async(store, component, linker).await?;
            Ok(PluginLifecycle::Basic {
                start: plugin.crystarium_plugin_start().clone(),
                stop: plugin.crystarium_plugin_stop().clone(),
                cleanup: plugin.crystarium_plugin_cleanup().clone(),
                validate: plugin.crystarium_plugin_validate().clone(),
                effect: plugin.crystarium_plugin_effect().clone(),
            })
        }
        PluginKind::Provider => {
            let plugin =
                provider_bindings::ProviderPlugin::instantiate_async(store, component, linker)
                    .await?;
            Ok(PluginLifecycle::Provider {
                start: plugin.crystarium_plugin_start().clone(),
                stop: plugin.crystarium_plugin_stop().clone(),
                cleanup: plugin.crystarium_plugin_cleanup().clone(),
                provider: plugin.test_echo_provider().clone(),
                service: plugin.test_echo_service().clone(),
            })
        }
        PluginKind::Consumer => {
            let plugin =
                consumer_bindings::ConsumerPlugin::instantiate_async(store, component, linker)
                    .await?;
            Ok(PluginLifecycle::Consumer {
                start: plugin.crystarium_plugin_start().clone(),
                stop: plugin.crystarium_plugin_stop().clone(),
                cleanup: plugin.crystarium_plugin_cleanup().clone(),
            })
        }
        PluginKind::ConsumerV2 => {
            let plugin =
                echo_v2_bindings::ConsumerPlugin::instantiate_async(store, component, linker)
                    .await?;
            Ok(PluginLifecycle::ConsumerV2 {
                start: plugin.crystarium_plugin_start().clone(),
                stop: plugin.crystarium_plugin_stop().clone(),
                cleanup: plugin.crystarium_plugin_cleanup().clone(),
            })
        }
        PluginKind::OptionalConsumer => {
            let plugin = optional_consumer_bindings::OptionalConsumerPlugin::instantiate_async(
                store, component, linker,
            )
            .await?;
            Ok(PluginLifecycle::OptionalConsumer {
                start: plugin.crystarium_plugin_start().clone(),
                stop: plugin.crystarium_plugin_stop().clone(),
                cleanup: plugin.crystarium_plugin_cleanup().clone(),
            })
        }
        PluginKind::Minimal => {
            let plugin =
                minimal_bindings::PluginMinimal::instantiate_async(store, component, linker)
                    .await?;
            Ok(PluginLifecycle::Minimal {
                start: plugin.crystarium_plugin_start().clone(),
            })
        }
        PluginKind::NoStart => {
            let plugin =
                nostart_bindings::PluginNoStart::instantiate_async(store, component, linker)
                    .await?;
            Ok(PluginLifecycle::NoStart {
                stop: plugin.crystarium_plugin_stop().clone(),
                cleanup: plugin.crystarium_plugin_cleanup().clone(),
            })
        }
        PluginKind::Sender => {
            let plugin =
                sender_bindings::SenderPlugin::instantiate_async(store, component, linker).await?;
            Ok(PluginLifecycle::Sender {
                start: plugin.crystarium_plugin_start().clone(),
                stop: plugin.crystarium_plugin_stop().clone(),
                cleanup: plugin.crystarium_plugin_cleanup().clone(),
            })
        }
        PluginKind::Receiver => {
            let plugin =
                receiver_bindings::ReceiverPlugin::instantiate_async(store, component, linker)
                    .await?;
            Ok(PluginLifecycle::Receiver {
                start: plugin.crystarium_plugin_start().clone(),
                stop: plugin.crystarium_plugin_stop().clone(),
                cleanup: plugin.crystarium_plugin_cleanup().clone(),
                handler: plugin.test_tick_events_tick_handler().clone(),
                bail_handler: plugin.test_tick_events_tick_bail_handler().clone(),
                serial_handler: plugin.test_tick_events_tick_serial_handler().clone(),
                parallel_handler: plugin.test_tick_events_tick_parallel_handler().clone(),
                waterfall_handler: plugin.test_tick_events_tick_waterfall_handler().clone(),
            })
        }
    }
}

async fn ensure_definition(
    store: &mut wasmtime::Store<HostState>,
    factories: &HashMap<String, PluginFactory>,
    metadata: &ComponentMetadata,
) -> anyhow::Result<u32> {
    let identity = metadata.identity.clone();
    if let Some(definition) = store.data().definitions.get(&identity) {
        return Ok(definition.rep());
    }
    let Some(factory) = factories.get(&identity) else {
        bail!("no plugin factory for definition {identity}");
    };
    let kind = factory.kind;
    let component = factory.component.clone();
    let linker = factory.linker.clone();
    let pool_size = factory.pool_size;
    if !store.data().plugin_pools.contains_key(&identity) {
        let mut pool = Vec::with_capacity(pool_size);
        for _ in 0..pool_size {
            let serial = {
                let state = store.data_mut();
                let serial = state.next_plugin_serial;
                state.next_plugin_serial += 1;
                serial
            };
            let lifecycle = instantiate_plugin_lifecycle(store, kind, &component, &linker).await?;
            pool.push(PluginInstance {
                serial,
                identity: identity.clone(),
                lifecycle,
            });
        }
        store.data_mut().plugin_pools.insert(identity.clone(), pool);
    }
    let resource = store
        .data_mut()
        .table
        .push(HostDefinition::from_metadata(metadata))?;
    let rep = resource.rep();
    store.data_mut().definitions.insert(identity, resource);
    Ok(rep)
}

struct PluginInstance {
    serial: u64,
    identity: String,
    lifecycle: PluginLifecycle,
}

struct PluginActivation {
    lifecycle: PluginLifecycle,
    stopped: bool,
    cleanup_done: bool,
}

pub struct HostState {
    table: ResourceTable,
    definitions: HashMap<String, Resource<HostDefinition>>,
    plugin_pools: HashMap<String, Vec<PluginInstance>>,
    plugin_instances: HashMap<u64, PluginInstance>,
    activations: HashMap<u64, PluginActivation>,
    next_activation: u64,
    plugin_starts: u64,
    plugin_stops: u64,
    plugin_cleanups: u64,
    provider_starts: u64,
    consumer_starts: u64,
    optional_consumer_starts: u64,
    core_host: Option<crate::exports::crystarium::core::host::Guest>,
    core_context_guest: Option<crate::exports::crystarium::plugin::context::Guest>,
    core_contexts: HashMap<u64, wasmtime::component::ResourceAny>,
    core_contexts_created: u64,
    event_dispatches: Vec<(u64, String, u64)>,
    decision_results: Vec<Option<u32>>,
    core_operations: Option<crate::exports::crystarium::core::operations::Guest>,
    current_activation: Option<u64>,
    current_lifecycle: Option<(u64, PluginLifecycle)>,
    event_invocations: HashMap<u64, u32>,
    next_event_token: u64,
    pending_event_unsubscribes: Vec<u64>,
    core_plugin_types: Option<crate::exports::crystarium::plugin::types::Guest>,
    pending_provider_service_drops: Vec<wasmtime::component::ResourceAny>,
    service_acquisitions: u64,
    service_calls: u64,
    host_service_contexts_created: u64,
    host_service_contexts_dropped: u64,
    host_services_created: u64,
    host_services_dropped: u64,
    provider_services_dropped: u64,
    host_contexts_created: u64,
    host_contexts_dropped: u64,
    last_echo_result: Option<String>,
    last_service_layers: Vec<String>,
    definition_unused: Vec<String>,
    effects: HashMap<u64, Vec<HostEffect>>,
    effects_created: u64,
    effects_disposed: u64,
    child_definitions: HashMap<String, String>,
    child_install_operations: Vec<wasmtime::component::ResourceAny>,
    next_plugin_serial: u64,
    released_definitions: u64,
    released_plugin_instances: u64,
    released_pool_instances: u64,
    supported_services_calls: u64,
    supported_events_calls: u64,
    config: HostConfig,
    limits: StoreLimits,
    wasi: WasiCtx,
    diagnostics: Diagnostics,
    epoch_task: Option<tokio::task::JoinHandle<()>>,
}

impl HostState {
    /// Returns the diagnostics recorded by this host.
    pub fn diagnostics(&self) -> &[String] {
        self.diagnostics.events()
    }

    fn new(config: HostConfig) -> anyhow::Result<Self> {
        let limits = config.limits.store_limits();
        let wasi = config::build_wasi_ctx(&config.wasi)?;
        let diagnostics = Diagnostics::new(1024);
        Ok(Self {
            table: ResourceTable::new(),
            definitions: HashMap::new(),
            plugin_pools: HashMap::new(),
            plugin_instances: HashMap::new(),
            activations: HashMap::new(),
            next_activation: 1,
            plugin_starts: 0,
            plugin_stops: 0,
            plugin_cleanups: 0,
            provider_starts: 0,
            consumer_starts: 0,
            optional_consumer_starts: 0,
            core_host: None,
            core_context_guest: None,
            core_contexts: HashMap::new(),
            core_contexts_created: 0,
            event_dispatches: Vec::new(),
            decision_results: Vec::new(),
            core_operations: None,
            current_activation: None,
            current_lifecycle: None,
            event_invocations: HashMap::new(),
            next_event_token: 1,
            pending_event_unsubscribes: Vec::new(),
            core_plugin_types: None,
            pending_provider_service_drops: Vec::new(),
            service_acquisitions: 0,
            service_calls: 0,
            host_service_contexts_created: 0,
            host_service_contexts_dropped: 0,
            host_services_created: 0,
            host_services_dropped: 0,
            provider_services_dropped: 0,
            host_contexts_created: 0,
            host_contexts_dropped: 0,
            last_echo_result: None,
            last_service_layers: Vec::new(),
            definition_unused: Vec::new(),
            effects: HashMap::new(),
            effects_created: 0,
            effects_disposed: 0,
            child_definitions: HashMap::new(),
            child_install_operations: Vec::new(),
            next_plugin_serial: 1,
            released_definitions: 0,
            released_plugin_instances: 0,
            released_pool_instances: 0,
            supported_services_calls: 0,
            supported_events_calls: 0,
            config,
            limits,
            wasi,
            diagnostics,
            epoch_task: None,
        })
    }
}

impl Drop for HostState {
    fn drop(&mut self) {
        if let Some(task) = self.epoch_task.take() {
            task.abort();
        }
    }
}

impl WasiView for HostState {
    fn ctx(&mut self) -> WasiCtxView<'_> {
        WasiCtxView {
            ctx: &mut self.wasi,
            table: &mut self.table,
        }
    }
}

fn configure_store(store: &mut Store<HostState>, config: &HostConfig) -> anyhow::Result<()> {
    store.limiter(|state| &mut state.limits);
    if let Some(fuel) = config.fuel {
        store.set_fuel(fuel)?;
    }
    if let (Some(tick), Some(timeout)) = (config.epoch_tick, config.timeout) {
        let ticks = timeout.as_nanos().div_ceil(tick.as_nanos()).max(1) as u64;
        store.set_epoch_deadline(ticks);
    } else if config.epoch_tick.is_some() {
        store.set_epoch_deadline(1);
    }
    Ok(())
}

fn spawn_epoch_ticker(
    engine: &wasmtime::Engine,
    config: &HostConfig,
) -> Option<tokio::task::JoinHandle<()>> {
    let tick = config.epoch_tick?;
    let engine = engine.clone();
    Some(tokio::spawn(async move {
        loop {
            tokio::time::sleep(tick).await;
            engine.increment_epoch();
        }
    }))
}

pub struct PluginFactory {
    kind: PluginKind,
    component: wasmtime::component::Component,
    linker: wasmtime::component::Linker<HostState>,
    pool_size: usize,
}

pub struct HostContext {
    pub activation_id: u64,
}

pub struct HostServiceContext {
    pub layers: Vec<String>,
}

// Wasmtime's host linker defines host functions and resources for imports; it cannot link a
// provider's resource export directly to a different component's import. The host therefore owns
// this resource and forwards the consumer's calls to the provider's service resource.
pub struct HostEchoService {
    provider_service: wasmtime::component::ResourceAny,
    provider_service_guest: provider_bindings::exports::test::echo::service::Guest,
}

pub struct HostEchoV2Service {
    provider_service: wasmtime::component::ResourceAny,
    provider_service_guest: provider_bindings::exports::test::echo::service::Guest,
}

pub struct HostTickSubscription {
    pub token: u64,
}

pub struct HostWaterfallNext {
    pub continuation: u64,
}

pub struct HostEffect {
    resource: wasmtime::component::ResourceAny,
    guest: plugin_bindings::exports::crystarium::plugin::effect::Guest,
}

mod provider_bindings {
    pub use super::{HostContext, HostServiceContext};

    wasmtime::component::bindgen!({
        path: "../tests/plugins/echo/wit",
        world: "provider-plugin",
        imports: { default: trappable },
        exports: { default: async },
        with: {
            "crystarium:plugin/context.context": HostContext,
            "crystarium:plugin/types.service-context": HostServiceContext,
        },
    });
}

mod consumer_bindings {
    pub use super::{HostContext, HostEchoService, HostServiceContext};

    wasmtime::component::bindgen!({
        path: "../tests/plugins/echo/wit",
        world: "consumer-plugin",
        imports: { default: trappable },
        exports: { default: async },
        with: {
            "crystarium:plugin/context.context": HostContext,
            "crystarium:plugin/types.service-context": HostServiceContext,
            "test:echo/service.service": HostEchoService,
        },
    });
}

mod echo_v2_bindings {
    pub use super::{HostContext, HostEchoV2Service, HostServiceContext};

    wasmtime::component::bindgen!({
        path: "../tests/plugins/echo-v2/wit",
        world: "consumer-plugin",
        imports: { default: trappable },
        exports: { default: async },
        with: {
            "crystarium:plugin/context.context": HostContext,
            "crystarium:plugin/types.service-context": HostServiceContext,
            "test:echo/service.service": HostEchoV2Service,
        },
    });
}

mod optional_consumer_bindings {
    pub use super::{HostContext, HostEchoService, HostServiceContext};

    wasmtime::component::bindgen!({
        path: "../tests/plugins/echo/wit",
        world: "optional-consumer-plugin",
        imports: { default: trappable },
        exports: { default: async },
        with: {
            "crystarium:plugin/context.context": HostContext,
            "crystarium:plugin/types.service-context": HostServiceContext,
            "test:echo/service.service": HostEchoService,
        },
    });
}

mod plugin_bindings {
    pub use super::{HostContext, HostServiceContext};

    wasmtime::component::bindgen!({
        path: "../tests/plugins/basic/wit",
        world: "plugin",
        imports: { default: trappable },
        exports: { default: async },
        with: {
            "crystarium:plugin/context.context": HostContext,
            "crystarium:plugin/types.service-context": HostServiceContext,
        },
    });
}

mod minimal_bindings {
    pub use super::{HostContext, HostServiceContext};

    wasmtime::component::bindgen!({
        path: "../tests/plugins/minimal/wit",
        world: "plugin-minimal",
        imports: { default: trappable },
        exports: { default: async },
        with: {
            "crystarium:plugin/context.context": HostContext,
            "crystarium:plugin/types.service-context": HostServiceContext,
        },
    });
}

mod nostart_bindings {
    pub use super::{HostContext, HostServiceContext};

    wasmtime::component::bindgen!({
        path: "../tests/plugins/no-start/wit",
        world: "plugin-no-start",
        imports: { default: trappable },
        exports: { default: async },
        with: {
            "crystarium:plugin/context.context": HostContext,
            "crystarium:plugin/types.service-context": HostServiceContext,
        },
    });
}

mod sender_bindings {
    pub use super::{HostContext, HostServiceContext};

    wasmtime::component::bindgen!({
        path: "../tests/plugins/events/wit",
        world: "sender-plugin",
        imports: { default: trappable },
        exports: { default: async },
        with: {
            "crystarium:plugin/context.context": HostContext,
            "crystarium:plugin/types.service-context": HostServiceContext,
        },
    });
}

mod receiver_bindings {
    pub use super::{HostContext, HostServiceContext, HostTickSubscription, HostWaterfallNext};

    wasmtime::component::bindgen!({
        path: "../tests/plugins/events/wit",
        world: "receiver-plugin",
        imports: { default: trappable },
        exports: { default: async },
        with: {
            "crystarium:plugin/context.context": HostContext,
            "crystarium:plugin/types.service-context": HostServiceContext,
            "test:tick-events/tick-subscribe.subscription": HostTickSubscription,
            "test:tick-events/tick-bail-subscribe.subscription": HostTickSubscription,
            "test:tick-events/tick-serial-subscribe.subscription": HostTickSubscription,
            "test:tick-events/tick-parallel-subscribe.subscription": HostTickSubscription,
            "test:tick-events/tick-waterfall-subscribe.subscription": HostTickSubscription,
            "test:tick-events/tick-waterfall-next.next": HostWaterfallNext,
        },
    });
}

#[derive(Clone)]
enum PluginLifecycle {
    Basic {
        start: plugin_bindings::exports::crystarium::plugin::start::Guest,
        stop: plugin_bindings::exports::crystarium::plugin::stop::Guest,
        cleanup: plugin_bindings::exports::crystarium::plugin::cleanup::Guest,
        validate: plugin_bindings::exports::crystarium::plugin::validate::Guest,
        effect: plugin_bindings::exports::crystarium::plugin::effect::Guest,
    },
    Provider {
        start: provider_bindings::exports::crystarium::plugin::start::Guest,
        stop: provider_bindings::exports::crystarium::plugin::stop::Guest,
        cleanup: provider_bindings::exports::crystarium::plugin::cleanup::Guest,
        provider: provider_bindings::exports::test::echo::provider::Guest,
        service: provider_bindings::exports::test::echo::service::Guest,
    },
    Consumer {
        start: consumer_bindings::exports::crystarium::plugin::start::Guest,
        stop: consumer_bindings::exports::crystarium::plugin::stop::Guest,
        cleanup: consumer_bindings::exports::crystarium::plugin::cleanup::Guest,
    },
    ConsumerV2 {
        start: echo_v2_bindings::exports::crystarium::plugin::start::Guest,
        stop: echo_v2_bindings::exports::crystarium::plugin::stop::Guest,
        cleanup: echo_v2_bindings::exports::crystarium::plugin::cleanup::Guest,
    },
    OptionalConsumer {
        start: optional_consumer_bindings::exports::crystarium::plugin::start::Guest,
        stop: optional_consumer_bindings::exports::crystarium::plugin::stop::Guest,
        cleanup: optional_consumer_bindings::exports::crystarium::plugin::cleanup::Guest,
    },
    Minimal {
        start: minimal_bindings::exports::crystarium::plugin::start::Guest,
    },
    NoStart {
        stop: nostart_bindings::exports::crystarium::plugin::stop::Guest,
        cleanup: nostart_bindings::exports::crystarium::plugin::cleanup::Guest,
    },
    Sender {
        start: sender_bindings::exports::crystarium::plugin::start::Guest,
        stop: sender_bindings::exports::crystarium::plugin::stop::Guest,
        cleanup: sender_bindings::exports::crystarium::plugin::cleanup::Guest,
    },
    Receiver {
        start: receiver_bindings::exports::crystarium::plugin::start::Guest,
        stop: receiver_bindings::exports::crystarium::plugin::stop::Guest,
        cleanup: receiver_bindings::exports::crystarium::plugin::cleanup::Guest,
        handler: receiver_bindings::exports::test::tick_events::tick_handler::Guest,
        bail_handler: receiver_bindings::exports::test::tick_events::tick_bail_handler::Guest,
        serial_handler: receiver_bindings::exports::test::tick_events::tick_serial_handler::Guest,
        parallel_handler:
            receiver_bindings::exports::test::tick_events::tick_parallel_handler::Guest,
        waterfall_handler:
            receiver_bindings::exports::test::tick_events::tick_waterfall_handler::Guest,
    },
}

impl PluginLifecycle {
    fn kind(&self) -> PluginKind {
        match self {
            Self::Basic { .. } => PluginKind::Basic,
            Self::Provider { .. } => PluginKind::Provider,
            Self::Consumer { .. } => PluginKind::Consumer,
            Self::ConsumerV2 { .. } => PluginKind::ConsumerV2,
            Self::OptionalConsumer { .. } => PluginKind::OptionalConsumer,
            Self::Minimal { .. } => PluginKind::Minimal,
            Self::NoStart { .. } => PluginKind::NoStart,
            Self::Sender { .. } => PluginKind::Sender,
            Self::Receiver { .. } => PluginKind::Receiver,
        }
    }

    async fn start(
        &self,
        accessor: &Accessor<HostState, HostState>,
        context: Resource<HostContext>,
        config: String,
    ) -> wasmtime::Result<Result<(), PluginError>> {
        match self {
            Self::Basic { start, .. } => {
                let result = start.call_start(accessor, context, config).await?;
                Ok(result.map_err(|error| PluginError {
                    kind: error.kind,
                    detail: error.detail,
                }))
            }
            Self::Provider { start, .. } => {
                let result = start.call_start(accessor, context, config).await?;
                Ok(result.map_err(|error| PluginError {
                    kind: error.kind,
                    detail: error.detail,
                }))
            }
            Self::Consumer { start, .. } => {
                let result = start.call_start(accessor, context, config).await?;
                Ok(result.map_err(|error| PluginError {
                    kind: error.kind,
                    detail: error.detail,
                }))
            }
            Self::ConsumerV2 { start, .. } => {
                let result = start.call_start(accessor, context, config).await?;
                Ok(result.map_err(|error| PluginError {
                    kind: error.kind,
                    detail: error.detail,
                }))
            }
            Self::OptionalConsumer { start, .. } => {
                let result = start.call_start(accessor, context, config).await?;
                Ok(result.map_err(|error| PluginError {
                    kind: error.kind,
                    detail: error.detail,
                }))
            }
            Self::Minimal { start } => {
                let result = start.call_start(accessor, context, config).await?;
                Ok(result.map_err(|error| PluginError {
                    kind: error.kind,
                    detail: error.detail,
                }))
            }
            Self::NoStart { .. } => {
                accessor.with(|mut access| -> wasmtime::Result<()> {
                    let state = access.get();
                    state.table.delete(context)?;
                    state.host_contexts_dropped += 1;
                    Ok(())
                })?;
                Ok(Ok(()))
            }
            Self::Sender { start, .. } => {
                let result = start.call_start(accessor, context, config).await?;
                Ok(result.map_err(|error| PluginError {
                    kind: error.kind,
                    detail: error.detail,
                }))
            }
            Self::Receiver { start, .. } => {
                let result = start.call_start(accessor, context, config).await?;
                Ok(result.map_err(|error| PluginError {
                    kind: error.kind,
                    detail: error.detail,
                }))
            }
        }
    }

    async fn validate(
        &self,
        accessor: &Accessor<HostState, HostState>,
        config: String,
    ) -> wasmtime::Result<Result<(), PluginError>> {
        match self {
            Self::Basic { validate, .. } => {
                let result = validate.call_validate(accessor, config).await?;
                Ok(result.map_err(|error| PluginError {
                    kind: error.kind,
                    detail: error.detail,
                }))
            }
            _ => Ok(Ok(())),
        }
    }

    async fn stop(
        &self,
        accessor: &Accessor<HostState, HostState>,
    ) -> wasmtime::Result<Result<(), PluginError>> {
        match self {
            Self::Basic { stop, .. } => {
                let result = stop.call_stop(accessor).await?;
                Ok(result.map_err(|error| PluginError {
                    kind: error.kind,
                    detail: error.detail,
                }))
            }
            Self::Provider { stop, .. } => {
                let result = stop.call_stop(accessor).await?;
                Ok(result.map_err(|error| PluginError {
                    kind: error.kind,
                    detail: error.detail,
                }))
            }
            Self::Consumer { stop, .. } => {
                let result = stop.call_stop(accessor).await?;
                Ok(result.map_err(|error| PluginError {
                    kind: error.kind,
                    detail: error.detail,
                }))
            }
            Self::ConsumerV2 { stop, .. } => {
                let result = stop.call_stop(accessor).await?;
                Ok(result.map_err(|error| PluginError {
                    kind: error.kind,
                    detail: error.detail,
                }))
            }
            Self::OptionalConsumer { stop, .. } => {
                let result = stop.call_stop(accessor).await?;
                Ok(result.map_err(|error| PluginError {
                    kind: error.kind,
                    detail: error.detail,
                }))
            }
            Self::Minimal { .. } => Ok(Ok(())),
            Self::NoStart { stop, .. } => {
                let result = stop.call_stop(accessor).await?;
                Ok(result.map_err(|error| PluginError {
                    kind: error.kind,
                    detail: error.detail,
                }))
            }
            Self::Sender { stop, .. } => {
                let result = stop.call_stop(accessor).await?;
                Ok(result.map_err(|error| PluginError {
                    kind: error.kind,
                    detail: error.detail,
                }))
            }
            Self::Receiver { stop, .. } => {
                let result = stop.call_stop(accessor).await?;
                Ok(result.map_err(|error| PluginError {
                    kind: error.kind,
                    detail: error.detail,
                }))
            }
        }
    }

    async fn cleanup(
        &self,
        accessor: &Accessor<HostState, HostState>,
        context: Resource<HostContext>,
    ) -> wasmtime::Result<Result<(), PluginError>> {
        match self {
            Self::Basic { cleanup, .. } => {
                let result = cleanup.call_cleanup(accessor, context).await?;
                Ok(result.map_err(|error| PluginError {
                    kind: error.kind,
                    detail: error.detail,
                }))
            }
            Self::Provider { cleanup, .. } => {
                let result = cleanup.call_cleanup(accessor, context).await?;
                Ok(result.map_err(|error| PluginError {
                    kind: error.kind,
                    detail: error.detail,
                }))
            }
            Self::Consumer { cleanup, .. } => {
                let result = cleanup.call_cleanup(accessor, context).await?;
                Ok(result.map_err(|error| PluginError {
                    kind: error.kind,
                    detail: error.detail,
                }))
            }
            Self::ConsumerV2 { cleanup, .. } => {
                let result = cleanup.call_cleanup(accessor, context).await?;
                Ok(result.map_err(|error| PluginError {
                    kind: error.kind,
                    detail: error.detail,
                }))
            }
            Self::OptionalConsumer { cleanup, .. } => {
                let result = cleanup.call_cleanup(accessor, context).await?;
                Ok(result.map_err(|error| PluginError {
                    kind: error.kind,
                    detail: error.detail,
                }))
            }
            Self::Minimal { .. } => {
                accessor.with(|mut access| -> wasmtime::Result<()> {
                    let state = access.get();
                    state.table.delete(context)?;
                    state.host_contexts_dropped += 1;
                    Ok(())
                })?;
                Ok(Ok(()))
            }
            Self::NoStart { cleanup, .. } => {
                let result = cleanup.call_cleanup(accessor, context).await?;
                Ok(result.map_err(|error| PluginError {
                    kind: error.kind,
                    detail: error.detail,
                }))
            }
            Self::Sender { cleanup, .. } => {
                let result = cleanup.call_cleanup(accessor, context).await?;
                Ok(result.map_err(|error| PluginError {
                    kind: error.kind,
                    detail: error.detail,
                }))
            }
            Self::Receiver { cleanup, .. } => {
                let result = cleanup.call_cleanup(accessor, context).await?;
                Ok(result.map_err(|error| PluginError {
                    kind: error.kind,
                    detail: error.detail,
                }))
            }
        }
    }
}

async fn create_effect_for_activation(
    accessor: &Accessor<HostState, HostState>,
    activation: u64,
) -> wasmtime::Result<Result<(), PluginError>> {
    let lifecycle = accessor.with(|mut access| -> wasmtime::Result<Option<PluginLifecycle>> {
        let state = access.get();
        Ok(state
            .activations
            .get(&activation)
            .map(|entry| entry.lifecycle.clone())
            .or_else(|| {
                state
                    .current_lifecycle
                    .as_ref()
                    .filter(|(id, _)| *id == activation)
                    .map(|(_, lifecycle)| lifecycle.clone())
            }))
    })?;
    let Some(PluginLifecycle::Basic { effect, .. }) = lifecycle else {
        return Ok(Err(PluginError {
            kind: "effect-unavailable".to_string(),
            detail: Some("the activation does not export effects".to_string()),
        }));
    };
    let result = effect.call_create(accessor).await?;
    match result {
        Ok(resource) => {
            accessor.with(|mut access| -> wasmtime::Result<()> {
                let state = access.get();
                state
                    .effects
                    .entry(activation)
                    .or_default()
                    .push(HostEffect {
                        resource,
                        guest: effect.clone(),
                    });
                state.effects_created += 1;
                state
                    .diagnostics
                    .record(format!("effect-created activation={activation}"));
                Ok(())
            })?;
            Ok(Ok(()))
        }
        Err(error) => Ok(Err(PluginError {
            kind: error.kind,
            detail: error.detail,
        })),
    }
}

async fn dispose_effects(
    accessor: &Accessor<HostState, HostState>,
    activation: u64,
) -> wasmtime::Result<Result<(), PluginError>> {
    let mut effects = accessor.with(|mut access| -> wasmtime::Result<Vec<HostEffect>> {
        Ok(access.get().effects.remove(&activation).unwrap_or_default())
    })?;
    while let Some(effect) = effects.pop() {
        let result = effect
            .guest
            .effect()
            .call_dispose(accessor, effect.resource)
            .await;
        match result {
            Ok(Ok(())) => {
                effect.resource.resource_drop_concurrent(accessor).await?;
                accessor.with(|mut access| -> wasmtime::Result<()> {
                    access.get().effects_disposed += 1;
                    access
                        .get()
                        .diagnostics
                        .record(format!("effect-disposed activation={activation}"));
                    Ok(())
                })?;
            }
            Ok(Err(error)) => {
                effects.push(effect);
                accessor.with(|mut access| -> wasmtime::Result<()> {
                    if !effects.is_empty() {
                        access.get().effects.insert(activation, effects);
                    }
                    Ok(())
                })?;
                return Ok(Err(PluginError {
                    kind: error.kind,
                    detail: error.detail,
                }));
            }
            Err(error) => {
                effects.push(effect);
                accessor.with(|mut access| -> wasmtime::Result<()> {
                    if !effects.is_empty() {
                        access.get().effects.insert(activation, effects);
                    }
                    Ok(())
                })?;
                return Err(error);
            }
        }
    }
    Ok(Ok(()))
}

async fn install_child_for_activation(
    accessor: &Accessor<HostState, HostState>,
    activation: u64,
    name: String,
    config: String,
) -> wasmtime::Result<Result<wasmtime::component::ResourceAny, PluginError>> {
    let definition = accessor.with(|mut access| -> wasmtime::Result<Result<u32, PluginError>> {
        let state = access.get();
        let Some(identity) = state.child_definitions.get(&name) else {
            return Ok(Err(PluginError {
                kind: "unknown-child-definition".to_string(),
                detail: Some("the host has no definition for this child name".to_string()),
            }));
        };
        let Some(definition) = state.definitions.get(identity) else {
            return Ok(Err(PluginError {
                kind: "unknown-child-definition".to_string(),
                detail: Some("the child definition is not loaded".to_string()),
            }));
        };
        Ok(Ok(definition.rep()))
    })?;
    let definition_rep = match definition {
        Ok(rep) => rep,
        Err(error) => return Ok(Err(error)),
    };
    let ops = accessor.with(
        |mut access| -> wasmtime::Result<Option<crate::exports::crystarium::core::operations::Guest>> {
            Ok(access.get().core_operations.clone())
        },
    )?;
    let Some(ops) = ops else {
        return Ok(Err(PluginError {
            kind: "core-operations-unavailable".to_string(),
            detail: Some("the core operations export is not available".to_string()),
        }));
    };
    let result = ops
        .call_install_child(
            accessor,
            activation,
            Resource::<HostDefinition>::new_borrow(definition_rep),
            config,
        )
        .await?;
    match result {
        Ok(operation) => Ok(Ok(operation)),
        Err(error) => Ok(Err(PluginError {
            kind: error.kind,
            detail: error.detail,
        })),
    }
}

async fn create_activation_future(
    accessor: &Accessor<HostState, HostState>,
    activation: u64,
) -> wasmtime::Result<FutureReader<u64>> {
    accessor.with(|mut access| -> wasmtime::Result<FutureReader<u64>> {
        Ok(FutureReader::new(
            &mut access,
            std::future::ready(Ok::<u64, wasmtime::Error>(activation)),
        )?)
    })
}

async fn create_activation_stream(
    accessor: &Accessor<HostState, HostState>,
    activation: u64,
) -> wasmtime::Result<StreamReader<u64>> {
    accessor.with(|mut access| -> wasmtime::Result<StreamReader<u64>> {
        Ok(StreamReader::new(&mut access, vec![activation])?)
    })
}

impl plugin_bindings::crystarium::plugin::context::HostContext for HostState {
    fn activation_id(&mut self, this: Resource<HostContext>) -> wasmtime::Result<u64> {
        Ok(self.table.get(&this)?.activation_id)
    }

    fn drop(&mut self, this: Resource<HostContext>) -> wasmtime::Result<()> {
        self.table.delete(this)?;
        self.host_contexts_dropped += 1;
        Ok(())
    }
}

impl plugin_bindings::crystarium::plugin::context::Host for HostState {}

impl plugin_bindings::crystarium::plugin::context::HostContextWithStore<HostState> for HostState {
    async fn effect(
        accessor: &Accessor<HostState, HostState>,
        this: Resource<HostContext>,
    ) -> wasmtime::Result<Result<(), plugin_bindings::crystarium::plugin::types::Error>> {
        let activation = accessor.with(|mut access| -> wasmtime::Result<u64> {
            Ok(access.get().table.get(&this)?.activation_id)
        })?;
        match create_effect_for_activation(accessor, activation).await? {
            Ok(()) => Ok(Ok(())),
            Err(error) => Ok(Err(plugin_bindings::crystarium::plugin::types::Error {
                kind: error.kind,
                detail: error.detail,
            })),
        }
    }

    async fn install(
        accessor: &Accessor<HostState, HostState>,
        this: Resource<HostContext>,
        name: String,
        config: String,
    ) -> wasmtime::Result<Result<(), plugin_bindings::crystarium::plugin::types::Error>> {
        let activation = accessor.with(|mut access| -> wasmtime::Result<u64> {
            Ok(access.get().table.get(&this)?.activation_id)
        })?;
        match install_child_for_activation(accessor, activation, name, config).await? {
            Ok(operation) => {
                accessor.with(|mut access| -> wasmtime::Result<()> {
                    access.get().child_install_operations.push(operation);
                    Ok(())
                })?;
                Ok(Ok(()))
            }
            Err(error) => Ok(Err(plugin_bindings::crystarium::plugin::types::Error {
                kind: error.kind,
                detail: error.detail,
            })),
        }
    }

    async fn activation_future(
        accessor: &Accessor<HostState, HostState>,
        this: Resource<HostContext>,
    ) -> wasmtime::Result<
        Result<FutureReader<u64>, plugin_bindings::crystarium::plugin::types::Error>,
    > {
        let activation = accessor.with(|mut access| -> wasmtime::Result<u64> {
            Ok(access.get().table.get(&this)?.activation_id)
        })?;
        Ok(Ok(create_activation_future(accessor, activation).await?))
    }

    async fn activation_stream(
        accessor: &Accessor<HostState, HostState>,
        this: Resource<HostContext>,
    ) -> wasmtime::Result<
        Result<StreamReader<u64>, plugin_bindings::crystarium::plugin::types::Error>,
    > {
        let activation = accessor.with(|mut access| -> wasmtime::Result<u64> {
            Ok(access.get().table.get(&this)?.activation_id)
        })?;
        Ok(Ok(create_activation_stream(accessor, activation).await?))
    }
}

impl plugin_bindings::crystarium::plugin::types::HostServiceContext for HostState {
    fn layers(&mut self, this: Resource<HostServiceContext>) -> wasmtime::Result<Vec<String>> {
        Ok(self.table.get(&this)?.layers.clone())
    }

    fn drop(&mut self, this: Resource<HostServiceContext>) -> wasmtime::Result<()> {
        self.table.delete(this)?;
        self.host_service_contexts_dropped += 1;
        Ok(())
    }
}

impl plugin_bindings::crystarium::plugin::types::Host for HostState {}

macro_rules! impl_service_plugin_host {
    ($module:ident) => {
        impl $module::crystarium::plugin::context::HostContext for HostState {
            fn activation_id(&mut self, this: Resource<HostContext>) -> wasmtime::Result<u64> {
                Ok(self.table.get(&this)?.activation_id)
            }

            fn drop(&mut self, this: Resource<HostContext>) -> wasmtime::Result<()> {
                self.table.delete(this)?;
                self.host_contexts_dropped += 1;
                Ok(())
            }
        }

        impl $module::crystarium::plugin::context::Host for HostState {}

        impl $module::crystarium::plugin::context::HostContextWithStore<HostState> for HostState {
            async fn effect(
                accessor: &Accessor<HostState, HostState>,
                this: Resource<HostContext>,
            ) -> wasmtime::Result<Result<(), $module::crystarium::plugin::types::Error>> {
                let activation = accessor.with(|mut access| -> wasmtime::Result<u64> {
                    Ok(access.get().table.get(&this)?.activation_id)
                })?;
                match create_effect_for_activation(accessor, activation).await? {
                    Ok(()) => Ok(Ok(())),
                    Err(error) => Ok(Err($module::crystarium::plugin::types::Error {
                        kind: error.kind,
                        detail: error.detail,
                    })),
                }
            }

            async fn install(
                accessor: &Accessor<HostState, HostState>,
                this: Resource<HostContext>,
                name: String,
                config: String,
            ) -> wasmtime::Result<Result<(), $module::crystarium::plugin::types::Error>> {
                let activation = accessor.with(|mut access| -> wasmtime::Result<u64> {
                    Ok(access.get().table.get(&this)?.activation_id)
                })?;
                match install_child_for_activation(accessor, activation, name, config).await? {
                    Ok(operation) => {
                        accessor.with(|mut access| -> wasmtime::Result<()> {
                            access.get().child_install_operations.push(operation);
                            Ok(())
                        })?;
                        Ok(Ok(()))
                    }
                    Err(error) => Ok(Err($module::crystarium::plugin::types::Error {
                        kind: error.kind,
                        detail: error.detail,
                    })),
                }
            }

            async fn activation_future(
                accessor: &Accessor<HostState, HostState>,
                this: Resource<HostContext>,
            ) -> wasmtime::Result<
                Result<FutureReader<u64>, $module::crystarium::plugin::types::Error>,
            > {
                let activation = accessor.with(|mut access| -> wasmtime::Result<u64> {
                    Ok(access.get().table.get(&this)?.activation_id)
                })?;
                Ok(Ok(create_activation_future(accessor, activation).await?))
            }

            async fn activation_stream(
                accessor: &Accessor<HostState, HostState>,
                this: Resource<HostContext>,
            ) -> wasmtime::Result<
                Result<StreamReader<u64>, $module::crystarium::plugin::types::Error>,
            > {
                let activation = accessor.with(|mut access| -> wasmtime::Result<u64> {
                    Ok(access.get().table.get(&this)?.activation_id)
                })?;
                Ok(Ok(create_activation_stream(accessor, activation).await?))
            }
        }

        impl $module::crystarium::plugin::types::HostServiceContext for HostState {
            fn layers(
                &mut self,
                this: Resource<HostServiceContext>,
            ) -> wasmtime::Result<Vec<String>> {
                Ok(self.table.get(&this)?.layers.clone())
            }

            fn drop(&mut self, this: Resource<HostServiceContext>) -> wasmtime::Result<()> {
                self.table.delete(this)?;
                self.host_service_contexts_dropped += 1;
                Ok(())
            }
        }

        impl $module::crystarium::plugin::types::Host for HostState {}
    };
}

impl_service_plugin_host!(provider_bindings);
impl_service_plugin_host!(consumer_bindings);
impl_service_plugin_host!(echo_v2_bindings);
impl_service_plugin_host!(optional_consumer_bindings);
impl_service_plugin_host!(minimal_bindings);
impl_service_plugin_host!(nostart_bindings);
impl_service_plugin_host!(sender_bindings);
impl_service_plugin_host!(receiver_bindings);

macro_rules! impl_echo_service_host {
    ($module:ident) => {
        impl $module::test::echo::service::HostService for HostState {
            fn drop(&mut self, this: Resource<HostEchoService>) -> wasmtime::Result<()> {
                let service = self.table.delete(this)?;
                self.host_services_dropped += 1;
                self.pending_provider_service_drops
                    .push(service.provider_service);
                Ok(())
            }
        }

        impl $module::test::echo::service::HostServiceWithStore<HostState> for HostState {
            async fn echo(
                accessor: &Accessor<HostState, HostState>,
                this: Resource<HostEchoService>,
                message: String,
            ) -> wasmtime::Result<String> {
                let (provider_service, provider_service_guest) = accessor.with(
                    |mut access| -> wasmtime::Result<(
                        wasmtime::component::ResourceAny,
                        provider_bindings::exports::test::echo::service::Guest,
                    )> {
                        let service = access.get().table.get(&this)?;
                        Ok((
                            service.provider_service,
                            service.provider_service_guest.clone(),
                        ))
                    },
                )?;
                let result = provider_service_guest
                    .service()
                    .call_echo(accessor, provider_service, message)
                    .await?;
                accessor.with(|mut access| -> wasmtime::Result<()> {
                    let state = access.get();
                    state.service_calls += 1;
                    state.last_echo_result = Some(result.clone());
                    Ok(())
                })?;
                Ok(result)
            }
        }

        impl $module::test::echo::service::Host for HostState {}
    };
}

impl_echo_service_host!(consumer_bindings);
impl_echo_service_host!(optional_consumer_bindings);

macro_rules! impl_echo_v2_service_host {
    ($module:ident) => {
        impl $module::test::echo::service::HostService for HostState {
            fn drop(&mut self, this: Resource<HostEchoV2Service>) -> wasmtime::Result<()> {
                let service = self.table.delete(this)?;
                self.host_services_dropped += 1;
                self.pending_provider_service_drops
                    .push(service.provider_service);
                Ok(())
            }
        }

        impl $module::test::echo::service::HostServiceWithStore<HostState> for HostState {
            async fn echo(
                accessor: &Accessor<HostState, HostState>,
                this: Resource<HostEchoV2Service>,
                message: String,
                suffix: String,
            ) -> wasmtime::Result<String> {
                let (provider_service, provider_service_guest) = accessor.with(
                    |mut access| -> wasmtime::Result<(
                        wasmtime::component::ResourceAny,
                        provider_bindings::exports::test::echo::service::Guest,
                    )> {
                        let service = access.get().table.get(&this)?;
                        Ok((
                            service.provider_service,
                            service.provider_service_guest.clone(),
                        ))
                    },
                )?;
                let adapted_message = format!("{message}:{suffix}");
                let result = provider_service_guest
                    .service()
                    .call_echo(accessor, provider_service, adapted_message)
                    .await?;
                accessor.with(|mut access| -> wasmtime::Result<()> {
                    let state = access.get();
                    state.service_calls += 1;
                    state.last_echo_result = Some(result.clone());
                    Ok(())
                })?;
                Ok(result)
            }
        }

        impl $module::test::echo::service::Host for HostState {}
    };
}

impl_echo_v2_service_host!(echo_v2_bindings);

impl consumer_bindings::test::echo::client::Host for HostState {}
impl echo_v2_bindings::test::echo::client::Host for HostState {}
impl optional_consumer_bindings::test::echo::optional_client::Host for HostState {}

async fn flush_pending_provider_service_drops(
    accessor: &Accessor<HostState, HostState>,
) -> wasmtime::Result<()> {
    let pending = accessor.with(
        |mut access| -> wasmtime::Result<Vec<wasmtime::component::ResourceAny>> {
            Ok(std::mem::take(
                &mut access.get().pending_provider_service_drops,
            ))
        },
    )?;
    for resource in pending {
        resource.resource_drop_concurrent(accessor).await?;
        accessor.with(|mut access| -> wasmtime::Result<()> {
            access.get().provider_services_dropped += 1;
            Ok(())
        })?;
    }
    Ok(())
}

struct HostServiceError {
    kind: String,
    detail: Option<String>,
}

async fn acquire_provider_echo_service(
    accessor: &Accessor<HostState, HostState>,
    conditions: String,
    optional: bool,
) -> wasmtime::Result<
    Result<
        Option<(
            wasmtime::component::ResourceAny,
            provider_bindings::exports::test::echo::service::Guest,
        )>,
        HostServiceError,
    >,
> {
    flush_pending_provider_service_drops(accessor).await?;
    let activation = accessor
        .with(|mut access| -> wasmtime::Result<Option<u64>> {
            Ok(access.get().current_activation)
        })?
        .ok_or_else(|| wasmtime::Error::msg("service requested outside a plugin activation"))?;
    let ops =
        accessor
            .with(
                |mut access| -> wasmtime::Result<
                    Option<crate::exports::crystarium::core::operations::Guest>,
                > { Ok(access.get().core_operations.clone()) },
            )?
            .ok_or_else(|| wasmtime::Error::msg("core operations are unavailable"))?;
    let service_id = echo_service_id();
    let acquisition: Result<Option<(u64, wasmtime::component::ResourceAny)>, HostServiceError> =
        if optional {
            match ops
                .call_acquire_optional_service(accessor, activation, service_id, conditions)
                .await?
            {
                Ok(acquisition) => Ok(acquisition),
                Err(error) => Err(HostServiceError {
                    kind: error.kind,
                    detail: error.detail,
                }),
            }
        } else {
            match ops
                .call_acquire_service(accessor, activation, service_id, conditions)
                .await?
            {
                Ok((provider_activation, core_service_context)) => {
                    Ok(Some((provider_activation, core_service_context)))
                }
                Err(error) => Err(HostServiceError {
                    kind: error.kind,
                    detail: error.detail,
                }),
            }
        };
    let (provider_activation, core_service_context) = match acquisition {
        Ok(Some(acquisition)) => acquisition,
        Ok(None) => return Ok(Ok(None)),
        Err(error) => return Ok(Err(error)),
    };
    let core_plugin_types =
        accessor
            .with(
                |mut access| -> wasmtime::Result<
                    Option<crate::exports::crystarium::plugin::types::Guest>,
                > { Ok(access.get().core_plugin_types.clone()) },
            )?
            .ok_or_else(|| wasmtime::Error::msg("core plugin types are unavailable"))?;
    let (layers,) = core_plugin_types
        .service_context()
        .func_layers()
        .call_concurrent(accessor, (core_service_context,))
        .await?;
    accessor.with(|mut access| -> wasmtime::Result<()> {
        access.get().last_service_layers = layers.clone();
        Ok(())
    })?;
    core_service_context
        .resource_drop_concurrent(accessor)
        .await?;
    let service_context = accessor.with(
        |mut access| -> wasmtime::Result<Resource<HostServiceContext>> {
            let state = access.get();
            let service_context = state.table.push(HostServiceContext { layers })?;
            state.host_service_contexts_created += 1;
            Ok(service_context)
        },
    )?;
    let lifecycle = accessor.with(|mut access| -> wasmtime::Result<Option<PluginLifecycle>> {
        Ok(access
            .get()
            .activations
            .get(&provider_activation)
            .map(|entry| entry.lifecycle.clone()))
    })?;
    let Some(PluginLifecycle::Provider {
        provider, service, ..
    }) = lifecycle
    else {
        return Ok(Err(HostServiceError {
            kind: "provider-unavailable".to_string(),
            detail: Some("the selected provider activation is not active".to_string()),
        }));
    };
    let (provider_result,) = provider
        .func_create()
        .call_concurrent(accessor, (service_context,))
        .await?;
    match provider_result {
        Ok(provider_service) => Ok(Ok(Some((provider_service, service)))),
        Err(error) => Ok(Err(HostServiceError {
            kind: error.kind,
            detail: error.detail,
        })),
    }
}

async fn acquire_echo_service(
    accessor: &Accessor<HostState, HostState>,
    conditions: String,
    optional: bool,
) -> wasmtime::Result<Result<Option<Resource<HostEchoService>>, HostServiceError>> {
    match acquire_provider_echo_service(accessor, conditions, optional).await? {
        Ok(Some((provider_service, provider_service_guest))) => {
            let echo_service = accessor.with(
                |mut access| -> wasmtime::Result<Resource<HostEchoService>> {
                    let state = access.get();
                    state.service_acquisitions += 1;
                    state.diagnostics.record("service-acquired");
                    let echo_service = state.table.push(HostEchoService {
                        provider_service,
                        provider_service_guest,
                    })?;
                    state.host_services_created += 1;
                    Ok(echo_service)
                },
            )?;
            Ok(Ok(Some(echo_service)))
        }
        Ok(None) => Ok(Ok(None)),
        Err(error) => Ok(Err(error)),
    }
}

async fn acquire_echo_v2_service(
    accessor: &Accessor<HostState, HostState>,
    conditions: String,
    optional: bool,
) -> wasmtime::Result<Result<Option<Resource<HostEchoV2Service>>, HostServiceError>> {
    match acquire_provider_echo_service(accessor, conditions, optional).await? {
        Ok(Some((provider_service, provider_service_guest))) => {
            let echo_service = accessor.with(
                |mut access| -> wasmtime::Result<Resource<HostEchoV2Service>> {
                    let state = access.get();
                    state.service_acquisitions += 1;
                    let echo_service = state.table.push(HostEchoV2Service {
                        provider_service,
                        provider_service_guest,
                    })?;
                    state.host_services_created += 1;
                    Ok(echo_service)
                },
            )?;
            Ok(Ok(Some(echo_service)))
        }
        Ok(None) => Ok(Ok(None)),
        Err(error) => Ok(Err(error)),
    }
}

impl consumer_bindings::test::echo::client::HostWithStore<HostState> for HostState {
    async fn get(
        accessor: &Accessor<HostState, HostState>,
        conditions: String,
    ) -> wasmtime::Result<
        Result<Resource<HostEchoService>, consumer_bindings::crystarium::plugin::types::Error>,
    > {
        match acquire_echo_service(accessor, conditions, false).await? {
            Ok(Some(service)) => Ok(Ok(service)),
            Ok(None) => Ok(Err(consumer_bindings::crystarium::plugin::types::Error {
                kind: "provider-unavailable".to_string(),
                detail: Some("the selected provider activation is not active".to_string()),
            })),
            Err(error) => Ok(Err(consumer_bindings::crystarium::plugin::types::Error {
                kind: error.kind,
                detail: error.detail,
            })),
        }
    }
}

impl echo_v2_bindings::test::echo::client::HostWithStore<HostState> for HostState {
    async fn get(
        accessor: &Accessor<HostState, HostState>,
        conditions: String,
    ) -> wasmtime::Result<
        Result<Resource<HostEchoV2Service>, echo_v2_bindings::crystarium::plugin::types::Error>,
    > {
        match acquire_echo_v2_service(accessor, conditions, false).await? {
            Ok(Some(service)) => Ok(Ok(service)),
            Ok(None) => Ok(Err(echo_v2_bindings::crystarium::plugin::types::Error {
                kind: "provider-unavailable".to_string(),
                detail: Some("the selected provider activation is not active".to_string()),
            })),
            Err(error) => Ok(Err(echo_v2_bindings::crystarium::plugin::types::Error {
                kind: error.kind,
                detail: error.detail,
            })),
        }
    }
}

impl optional_consumer_bindings::test::echo::optional_client::HostWithStore<HostState>
    for HostState
{
    async fn get(
        accessor: &Accessor<HostState, HostState>,
        conditions: String,
    ) -> wasmtime::Result<
        Result<
            Option<Resource<HostEchoService>>,
            optional_consumer_bindings::crystarium::plugin::types::Error,
        >,
    > {
        match acquire_echo_service(accessor, conditions, true).await? {
            Ok(service) => Ok(Ok(service)),
            Err(error) => Ok(Err(
                optional_consumer_bindings::crystarium::plugin::types::Error {
                    kind: error.kind,
                    detail: error.detail,
                },
            )),
        }
    }
}

fn tick_event_id() -> crate::crystarium::runtime::types::InterfaceId {
    crate::crystarium::runtime::types::InterfaceId {
        package_name: "test:tick-events".to_string(),
        interface_name: "tick".to_string(),
    }
}

fn tick_bail_event_id() -> crate::crystarium::runtime::types::InterfaceId {
    crate::crystarium::runtime::types::InterfaceId {
        package_name: "test:tick-events".to_string(),
        interface_name: "tick-bail".to_string(),
    }
}

fn tick_serial_event_id() -> crate::crystarium::runtime::types::InterfaceId {
    crate::crystarium::runtime::types::InterfaceId {
        package_name: "test:tick-events".to_string(),
        interface_name: "tick-serial".to_string(),
    }
}

fn tick_parallel_event_id() -> crate::crystarium::runtime::types::InterfaceId {
    crate::crystarium::runtime::types::InterfaceId {
        package_name: "test:tick-events".to_string(),
        interface_name: "tick-parallel".to_string(),
    }
}

fn tick_waterfall_event_id() -> crate::crystarium::runtime::types::InterfaceId {
    crate::crystarium::runtime::types::InterfaceId {
        package_name: "test:tick-events".to_string(),
        interface_name: "tick-waterfall".to_string(),
    }
}

fn echo_service_id() -> crate::crystarium::runtime::types::InterfaceId {
    crate::crystarium::runtime::types::InterfaceId {
        package_name: "test:echo".to_string(),
        interface_name: "service".to_string(),
    }
}

impl sender_bindings::test::tick_events::tick::Host for HostState {}

impl sender_bindings::test::tick_events::tick::HostWithStore<HostState> for HostState {
    async fn emit(
        accessor: &Accessor<HostState, HostState>,
        value: u32,
    ) -> wasmtime::Result<Result<(), sender_bindings::test::tick_events::tick::Error>> {
        let activation = accessor
            .with(|mut access| -> wasmtime::Result<Option<u64>> {
                Ok(access.get().current_activation)
            })?
            .ok_or_else(|| wasmtime::Error::msg("event emitted outside a plugin activation"))?;
        let ops = accessor
            .with(
                |mut access| -> wasmtime::Result<
                    Option<crate::exports::crystarium::core::operations::Guest>,
                > { Ok(access.get().core_operations.clone()) },
            )?
            .ok_or_else(|| wasmtime::Error::msg("core operations are unavailable"))?;
        let token = accessor.with(|mut access| -> wasmtime::Result<u64> {
            let state = access.get();
            let token = state.next_event_token;
            state.next_event_token += 1;
            state.event_invocations.insert(token, value);
            Ok(token)
        })?;
        let pending = accessor.with(|mut access| -> wasmtime::Result<Vec<u64>> {
            Ok(std::mem::take(&mut access.get().pending_event_unsubscribes))
        })?;
        for subscription in pending {
            let _ = ops.call_event_unsubscribe(accessor, subscription).await?;
        }
        let result = ops
            .call_event_dispatch(accessor, activation, tick_event_id(), token)
            .await?;
        accessor.with(|mut access| -> wasmtime::Result<()> {
            access.get().event_invocations.remove(&token);
            Ok(())
        })?;
        match result {
            Ok(()) => Ok(Ok(())),
            Err(error) => Ok(Err(sender_bindings::test::tick_events::tick::Error {
                kind: error.kind,
                detail: error.detail,
            })),
        }
    }
}

impl sender_bindings::test::tick_events::tick_bail::Host for HostState {}

impl sender_bindings::test::tick_events::tick_bail::HostWithStore<HostState> for HostState {
    async fn emit(
        accessor: &Accessor<HostState, HostState>,
        value: u32,
    ) -> wasmtime::Result<
        Result<
            sender_bindings::test::tick_events::tick_bail::Decision,
            sender_bindings::test::tick_events::tick_bail::Error,
        >,
    > {
        let activation = accessor
            .with(|mut access| -> wasmtime::Result<Option<u64>> {
                Ok(access.get().current_activation)
            })?
            .ok_or_else(|| {
                wasmtime::Error::msg("bail event emitted outside a plugin activation")
            })?;
        let ops = accessor
            .with(
                |mut access| -> wasmtime::Result<
                    Option<crate::exports::crystarium::core::operations::Guest>,
                > { Ok(access.get().core_operations.clone()) },
            )?
            .ok_or_else(|| wasmtime::Error::msg("core operations are unavailable"))?;
        let token = accessor.with(|mut access| -> wasmtime::Result<u64> {
            let state = access.get();
            let token = state.next_event_token;
            state.next_event_token += 1;
            state.event_invocations.insert(token, value);
            Ok(token)
        })?;
        let pending = accessor.with(|mut access| -> wasmtime::Result<Vec<u64>> {
            Ok(std::mem::take(&mut access.get().pending_event_unsubscribes))
        })?;
        for subscription in pending {
            let _ = ops.call_event_unsubscribe(accessor, subscription).await?;
        }
        let result = ops
            .call_event_dispatch_decision(accessor, activation, tick_bail_event_id(), token)
            .await?;
        accessor.with(|mut access| -> wasmtime::Result<()> {
            access.get().event_invocations.remove(&token);
            Ok(())
        })?;
        match result {
            Ok(stop) => {
                let decision = match stop {
                    Some(payload) => {
                        let value = payload.parse::<u32>().map_err(|_| {
                            wasmtime::Error::msg("bail stop payload is not an unsigned integer")
                        })?;
                        Some(value)
                    }
                    None => None,
                };
                accessor.with(|mut access| -> wasmtime::Result<()> {
                    access.get().decision_results.push(decision);
                    Ok(())
                })?;
                Ok(Ok(match decision {
                    Some(value) => {
                        sender_bindings::test::tick_events::tick_bail::Decision::Stop(value)
                    }
                    None => sender_bindings::test::tick_events::tick_bail::Decision::Continue,
                }))
            }
            Err(error) => Ok(Err(sender_bindings::test::tick_events::tick_bail::Error {
                kind: error.kind,
                detail: error.detail,
            })),
        }
    }
}

impl sender_bindings::test::tick_events::tick_serial::Host for HostState {}

impl sender_bindings::test::tick_events::tick_serial::HostWithStore<HostState> for HostState {
    async fn emit(
        accessor: &Accessor<HostState, HostState>,
        value: u32,
    ) -> wasmtime::Result<
        Result<
            sender_bindings::test::tick_events::tick_serial::Decision,
            sender_bindings::test::tick_events::tick_serial::Error,
        >,
    > {
        let activation = accessor
            .with(|mut access| -> wasmtime::Result<Option<u64>> {
                Ok(access.get().current_activation)
            })?
            .ok_or_else(|| {
                wasmtime::Error::msg("serial event emitted outside a plugin activation")
            })?;
        let ops = accessor
            .with(
                |mut access| -> wasmtime::Result<
                    Option<crate::exports::crystarium::core::operations::Guest>,
                > { Ok(access.get().core_operations.clone()) },
            )?
            .ok_or_else(|| wasmtime::Error::msg("core operations are unavailable"))?;
        let token = accessor.with(|mut access| -> wasmtime::Result<u64> {
            let state = access.get();
            let token = state.next_event_token;
            state.next_event_token += 1;
            state.event_invocations.insert(token, value);
            Ok(token)
        })?;
        let pending = accessor.with(|mut access| -> wasmtime::Result<Vec<u64>> {
            Ok(std::mem::take(&mut access.get().pending_event_unsubscribes))
        })?;
        for subscription in pending {
            let _ = ops.call_event_unsubscribe(accessor, subscription).await?;
        }
        let result = ops
            .call_event_dispatch_decision(accessor, activation, tick_serial_event_id(), token)
            .await?;
        accessor.with(|mut access| -> wasmtime::Result<()> {
            access.get().event_invocations.remove(&token);
            Ok(())
        })?;
        match result {
            Ok(stop) => {
                let decision = match stop {
                    Some(payload) => {
                        let value = payload.parse::<u32>().map_err(|_| {
                            wasmtime::Error::msg("serial stop payload is not an unsigned integer")
                        })?;
                        Some(value)
                    }
                    None => None,
                };
                accessor.with(|mut access| -> wasmtime::Result<()> {
                    access.get().decision_results.push(decision);
                    Ok(())
                })?;
                Ok(Ok(match decision {
                    Some(value) => {
                        sender_bindings::test::tick_events::tick_serial::Decision::Stop(value)
                    }
                    None => sender_bindings::test::tick_events::tick_serial::Decision::Continue,
                }))
            }
            Err(error) => Ok(Err(
                sender_bindings::test::tick_events::tick_serial::Error {
                    kind: error.kind,
                    detail: error.detail,
                },
            )),
        }
    }
}

impl sender_bindings::test::tick_events::tick_parallel::Host for HostState {}

impl sender_bindings::test::tick_events::tick_parallel::HostWithStore<HostState> for HostState {
    async fn emit(
        accessor: &Accessor<HostState, HostState>,
        value: u32,
    ) -> wasmtime::Result<
        Result<
            Vec<sender_bindings::test::tick_events::tick_parallel::Outcome>,
            sender_bindings::test::tick_events::tick_parallel::Error,
        >,
    > {
        let activation = accessor
            .with(|mut access| -> wasmtime::Result<Option<u64>> {
                Ok(access.get().current_activation)
            })?
            .ok_or_else(|| {
                wasmtime::Error::msg("parallel event emitted outside a plugin activation")
            })?;
        let ops = accessor
            .with(
                |mut access| -> wasmtime::Result<
                    Option<crate::exports::crystarium::core::operations::Guest>,
                > { Ok(access.get().core_operations.clone()) },
            )?
            .ok_or_else(|| wasmtime::Error::msg("core operations are unavailable"))?;
        let token = accessor.with(|mut access| -> wasmtime::Result<u64> {
            let state = access.get();
            let token = state.next_event_token;
            state.next_event_token += 1;
            state.event_invocations.insert(token, value);
            Ok(token)
        })?;
        let pending = accessor.with(|mut access| -> wasmtime::Result<Vec<u64>> {
            Ok(std::mem::take(&mut access.get().pending_event_unsubscribes))
        })?;
        for subscription in pending {
            let _ = ops.call_event_unsubscribe(accessor, subscription).await?;
        }
        let result = ops
            .call_event_dispatch_parallel(accessor, activation, tick_parallel_event_id(), token)
            .await?;
        accessor.with(|mut access| -> wasmtime::Result<()> {
            access.get().event_invocations.remove(&token);
            Ok(())
        })?;
        match result {
            Ok(outcomes) => {
                let outcomes = outcomes
                    .into_iter()
                    .map(|outcome| match outcome {
                        crate::exports::crystarium::core::operations::EventOutcome::Success(
                            payload,
                        ) => {
                            let value = payload.parse::<u32>().map_err(|_| {
                                wasmtime::Error::msg("parallel result is not an unsigned integer")
                            })?;
                            Ok(
                                sender_bindings::test::tick_events::tick_parallel::Outcome::Success(
                                    value,
                                ),
                            )
                        }
                        crate::exports::crystarium::core::operations::EventOutcome::Failed(
                            error,
                        ) => Ok(
                            sender_bindings::test::tick_events::tick_parallel::Outcome::Failed(
                                sender_bindings::test::tick_events::tick_parallel::Error {
                                    kind: error.kind,
                                    detail: error.detail,
                                },
                            ),
                        ),
                        crate::exports::crystarium::core::operations::EventOutcome::Cancelled => Ok(
                            sender_bindings::test::tick_events::tick_parallel::Outcome::Cancelled,
                        ),
                        crate::exports::crystarium::core::operations::EventOutcome::Skipped => {
                            Ok(sender_bindings::test::tick_events::tick_parallel::Outcome::Skipped)
                        }
                    })
                    .collect::<wasmtime::Result<Vec<_>>>()?;
                Ok(Ok(outcomes))
            }
            Err(error) => Ok(Err(
                sender_bindings::test::tick_events::tick_parallel::Error {
                    kind: error.kind,
                    detail: error.detail,
                },
            )),
        }
    }
}

impl sender_bindings::test::tick_events::tick_waterfall::Host for HostState {}

impl sender_bindings::test::tick_events::tick_waterfall::HostWithStore<HostState> for HostState {
    async fn emit(
        accessor: &Accessor<HostState, HostState>,
        value: u32,
        terminal: u32,
    ) -> wasmtime::Result<Result<u32, sender_bindings::test::tick_events::tick_waterfall::Error>>
    {
        let activation = accessor
            .with(|mut access| -> wasmtime::Result<Option<u64>> {
                Ok(access.get().current_activation)
            })?
            .ok_or_else(|| {
                wasmtime::Error::msg("waterfall event emitted outside a plugin activation")
            })?;
        let ops = accessor
            .with(
                |mut access| -> wasmtime::Result<
                    Option<crate::exports::crystarium::core::operations::Guest>,
                > { Ok(access.get().core_operations.clone()) },
            )?
            .ok_or_else(|| wasmtime::Error::msg("core operations are unavailable"))?;
        let pending = accessor.with(|mut access| -> wasmtime::Result<Vec<u64>> {
            Ok(std::mem::take(&mut access.get().pending_event_unsubscribes))
        })?;
        for subscription in pending {
            let _ = ops.call_event_unsubscribe(accessor, subscription).await?;
        }
        let result = ops
            .call_event_dispatch_waterfall(
                accessor,
                activation,
                tick_waterfall_event_id(),
                value.to_string(),
                terminal.to_string(),
            )
            .await?;
        match result {
            Ok(result) => {
                let value = result.parse::<u32>().map_err(|_| {
                    wasmtime::Error::msg("waterfall result is not an unsigned integer")
                })?;
                Ok(Ok(value))
            }
            Err(error) => Ok(Err(
                sender_bindings::test::tick_events::tick_waterfall::Error {
                    kind: error.kind,
                    detail: error.detail,
                },
            )),
        }
    }
}

impl receiver_bindings::test::tick_events::tick_subscribe::HostSubscription for HostState {
    fn drop(
        &mut self,
        subscription: Resource<receiver_bindings::test::tick_events::tick_subscribe::Subscription>,
    ) -> wasmtime::Result<()> {
        let subscription = self.table.delete(subscription)?;
        self.pending_event_unsubscribes.push(subscription.token);
        Ok(())
    }
}

impl receiver_bindings::test::tick_events::tick_subscribe::Host for HostState {}

impl receiver_bindings::test::tick_events::tick_subscribe::HostWithStore<HostState> for HostState {
    async fn subscribe(
        accessor: &Accessor<HostState, HostState>,
        priority: i32,
    ) -> wasmtime::Result<
        Result<
            Resource<receiver_bindings::test::tick_events::tick_subscribe::Subscription>,
            receiver_bindings::test::tick_events::tick_subscribe::Error,
        >,
    > {
        let activation = accessor
            .with(|mut access| -> wasmtime::Result<Option<u64>> {
                Ok(access.get().current_activation)
            })?
            .ok_or_else(|| wasmtime::Error::msg("event subscribed outside a plugin activation"))?;
        let ops = accessor
            .with(
                |mut access| -> wasmtime::Result<
                    Option<crate::exports::crystarium::core::operations::Guest>,
                > { Ok(access.get().core_operations.clone()) },
            )?
            .ok_or_else(|| wasmtime::Error::msg("core operations are unavailable"))?;
        let result = ops
            .call_event_subscribe(accessor, activation, tick_event_id(), priority)
            .await?;
        match result {
            Ok(token) => {
                let subscription = accessor.with(
                    |mut access| -> wasmtime::Result<
                        Resource<
                            receiver_bindings::test::tick_events::tick_subscribe::Subscription,
                        >,
                    > {
                        Ok(access.get().table.push(HostTickSubscription { token })?)
                    },
                )?;
                Ok(Ok(subscription))
            }
            Err(error) => Ok(Err(
                receiver_bindings::test::tick_events::tick_subscribe::Error {
                    kind: error.kind,
                    detail: error.detail,
                },
            )),
        }
    }
}

impl receiver_bindings::test::tick_events::tick_bail_subscribe::HostSubscription for HostState {
    fn drop(
        &mut self,
        subscription: Resource<
            receiver_bindings::test::tick_events::tick_bail_subscribe::Subscription,
        >,
    ) -> wasmtime::Result<()> {
        let subscription = self.table.delete(subscription)?;
        self.pending_event_unsubscribes.push(subscription.token);
        Ok(())
    }
}

impl receiver_bindings::test::tick_events::tick_bail_subscribe::Host for HostState {}

impl receiver_bindings::test::tick_events::tick_bail_subscribe::HostWithStore<HostState>
    for HostState
{
    async fn subscribe(
        accessor: &Accessor<HostState, HostState>,
        priority: i32,
    ) -> wasmtime::Result<
        Result<
            Resource<receiver_bindings::test::tick_events::tick_bail_subscribe::Subscription>,
            receiver_bindings::test::tick_events::tick_bail_subscribe::Error,
        >,
    > {
        let activation = accessor
            .with(|mut access| -> wasmtime::Result<Option<u64>> {
                Ok(access.get().current_activation)
            })?
            .ok_or_else(|| {
                wasmtime::Error::msg("bail event subscribed outside a plugin activation")
            })?;
        let ops = accessor
            .with(
                |mut access| -> wasmtime::Result<
                    Option<crate::exports::crystarium::core::operations::Guest>,
                > { Ok(access.get().core_operations.clone()) },
            )?
            .ok_or_else(|| wasmtime::Error::msg("core operations are unavailable"))?;
        let result = ops
            .call_event_subscribe(accessor, activation, tick_bail_event_id(), priority)
            .await?;
        match result {
            Ok(token) => {
                let subscription = accessor.with(
                    |mut access| -> wasmtime::Result<
                        Resource<
                            receiver_bindings::test::tick_events::tick_bail_subscribe::Subscription,
                        >,
                    > {
                        Ok(access.get().table.push(HostTickSubscription { token })?)
                    },
                )?;
                Ok(Ok(subscription))
            }
            Err(error) => Ok(Err(
                receiver_bindings::test::tick_events::tick_bail_subscribe::Error {
                    kind: error.kind,
                    detail: error.detail,
                },
            )),
        }
    }
}

impl receiver_bindings::test::tick_events::tick_serial_subscribe::HostSubscription for HostState {
    fn drop(
        &mut self,
        subscription: Resource<
            receiver_bindings::test::tick_events::tick_serial_subscribe::Subscription,
        >,
    ) -> wasmtime::Result<()> {
        let subscription = self.table.delete(subscription)?;
        self.pending_event_unsubscribes.push(subscription.token);
        Ok(())
    }
}

impl receiver_bindings::test::tick_events::tick_serial_subscribe::Host for HostState {}

impl receiver_bindings::test::tick_events::tick_serial_subscribe::HostWithStore<HostState>
    for HostState
{
    async fn subscribe(
        accessor: &Accessor<HostState, HostState>,
        priority: i32,
    ) -> wasmtime::Result<
        Result<
            Resource<receiver_bindings::test::tick_events::tick_serial_subscribe::Subscription>,
            receiver_bindings::test::tick_events::tick_serial_subscribe::Error,
        >,
    > {
        let activation = accessor
            .with(|mut access| -> wasmtime::Result<Option<u64>> {
                Ok(access.get().current_activation)
            })?
            .ok_or_else(|| {
                wasmtime::Error::msg("serial event subscribed outside a plugin activation")
            })?;
        let ops = accessor
            .with(
                |mut access| -> wasmtime::Result<
                    Option<crate::exports::crystarium::core::operations::Guest>,
                > { Ok(access.get().core_operations.clone()) },
            )?
            .ok_or_else(|| wasmtime::Error::msg("core operations are unavailable"))?;
        let result = ops
            .call_event_subscribe(accessor, activation, tick_serial_event_id(), priority)
            .await?;
        match result {
            Ok(token) => {
                let subscription = accessor.with(
                    |mut access| -> wasmtime::Result<
                        Resource<
                            receiver_bindings::test::tick_events::tick_serial_subscribe::Subscription,
                        >,
                    > {
                        Ok(access.get().table.push(HostTickSubscription { token })?)
                    },
                )?;
                Ok(Ok(subscription))
            }
            Err(error) => Ok(Err(
                receiver_bindings::test::tick_events::tick_serial_subscribe::Error {
                    kind: error.kind,
                    detail: error.detail,
                },
            )),
        }
    }
}

impl receiver_bindings::test::tick_events::tick_parallel_subscribe::HostSubscription for HostState {
    fn drop(
        &mut self,
        subscription: Resource<
            receiver_bindings::test::tick_events::tick_parallel_subscribe::Subscription,
        >,
    ) -> wasmtime::Result<()> {
        let subscription = self.table.delete(subscription)?;
        self.pending_event_unsubscribes.push(subscription.token);
        Ok(())
    }
}

impl receiver_bindings::test::tick_events::tick_parallel_subscribe::Host for HostState {}

impl receiver_bindings::test::tick_events::tick_parallel_subscribe::HostWithStore<HostState>
    for HostState
{
    async fn subscribe(
        accessor: &Accessor<HostState, HostState>,
        priority: i32,
    ) -> wasmtime::Result<
        Result<
            Resource<receiver_bindings::test::tick_events::tick_parallel_subscribe::Subscription>,
            receiver_bindings::test::tick_events::tick_parallel_subscribe::Error,
        >,
    > {
        let activation = accessor
            .with(|mut access| -> wasmtime::Result<Option<u64>> {
                Ok(access.get().current_activation)
            })?
            .ok_or_else(|| {
                wasmtime::Error::msg("parallel event subscribed outside a plugin activation")
            })?;
        let ops = accessor
            .with(
                |mut access| -> wasmtime::Result<
                    Option<crate::exports::crystarium::core::operations::Guest>,
                > { Ok(access.get().core_operations.clone()) },
            )?
            .ok_or_else(|| wasmtime::Error::msg("core operations are unavailable"))?;
        let result = ops
            .call_event_subscribe(accessor, activation, tick_parallel_event_id(), priority)
            .await?;
        match result {
            Ok(token) => {
                let subscription = accessor.with(
                    |mut access| -> wasmtime::Result<
                        Resource<
                            receiver_bindings::test::tick_events::tick_parallel_subscribe::Subscription,
                        >,
                    > {
                        Ok(access.get().table.push(HostTickSubscription { token })?)
                    },
                )?;
                Ok(Ok(subscription))
            }
            Err(error) => Ok(Err(
                receiver_bindings::test::tick_events::tick_parallel_subscribe::Error {
                    kind: error.kind,
                    detail: error.detail,
                },
            )),
        }
    }
}

impl receiver_bindings::test::tick_events::tick_waterfall_subscribe::HostSubscription
    for HostState
{
    fn drop(
        &mut self,
        subscription: Resource<
            receiver_bindings::test::tick_events::tick_waterfall_subscribe::Subscription,
        >,
    ) -> wasmtime::Result<()> {
        let subscription = self.table.delete(subscription)?;
        self.pending_event_unsubscribes.push(subscription.token);
        Ok(())
    }
}

impl receiver_bindings::test::tick_events::tick_waterfall_subscribe::Host for HostState {}

impl receiver_bindings::test::tick_events::tick_waterfall_subscribe::HostWithStore<HostState>
    for HostState
{
    async fn subscribe(
        accessor: &Accessor<HostState, HostState>,
        priority: i32,
    ) -> wasmtime::Result<
        Result<
            Resource<receiver_bindings::test::tick_events::tick_waterfall_subscribe::Subscription>,
            receiver_bindings::test::tick_events::tick_waterfall_subscribe::Error,
        >,
    > {
        let activation = accessor
            .with(|mut access| -> wasmtime::Result<Option<u64>> {
                Ok(access.get().current_activation)
            })?
            .ok_or_else(|| {
                wasmtime::Error::msg("waterfall event subscribed outside a plugin activation")
            })?;
        let ops = accessor
            .with(
                |mut access| -> wasmtime::Result<
                    Option<crate::exports::crystarium::core::operations::Guest>,
                > { Ok(access.get().core_operations.clone()) },
            )?
            .ok_or_else(|| wasmtime::Error::msg("core operations are unavailable"))?;
        let result = ops
            .call_event_subscribe(accessor, activation, tick_waterfall_event_id(), priority)
            .await?;
        match result {
            Ok(token) => {
                let subscription = accessor.with(
                    |mut access| -> wasmtime::Result<
                        Resource<
                            receiver_bindings::test::tick_events::tick_waterfall_subscribe::Subscription,
                        >,
                    > {
                        Ok(access.get().table.push(HostTickSubscription { token })?)
                    },
                )?;
                Ok(Ok(subscription))
            }
            Err(error) => Ok(Err(
                receiver_bindings::test::tick_events::tick_waterfall_subscribe::Error {
                    kind: error.kind,
                    detail: error.detail,
                },
            )),
        }
    }
}

impl receiver_bindings::test::tick_events::tick_waterfall_next::HostNext for HostState {
    fn drop(
        &mut self,
        this: Resource<receiver_bindings::test::tick_events::tick_waterfall_next::Next>,
    ) -> wasmtime::Result<()> {
        self.table.delete(this)?;
        Ok(())
    }
}

impl receiver_bindings::test::tick_events::tick_waterfall_next::HostNextWithStore<HostState>
    for HostState
{
    async fn call(
        accessor: &Accessor<HostState, HostState>,
        this: Resource<receiver_bindings::test::tick_events::tick_waterfall_next::Next>,
        value: u32,
    ) -> wasmtime::Result<
        Result<u32, receiver_bindings::test::tick_events::tick_waterfall_next::Error>,
    > {
        let continuation = accessor.with(|mut access| -> wasmtime::Result<u64> {
            Ok(access.get().table.get(&this)?.continuation)
        })?;
        let ops = accessor
            .with(
                |mut access| -> wasmtime::Result<
                    Option<crate::exports::crystarium::core::operations::Guest>,
                > { Ok(access.get().core_operations.clone()) },
            )?
            .ok_or_else(|| wasmtime::Error::msg("core operations are unavailable"))?;
        let result = ops
            .call_event_waterfall_continue(accessor, continuation, value.to_string())
            .await?;
        match result {
            Ok(result) => {
                let value = result.parse::<u32>().map_err(|_| {
                    wasmtime::Error::msg("waterfall continuation result is not an unsigned integer")
                })?;
                Ok(Ok(value))
            }
            Err(error) => Ok(Err(
                receiver_bindings::test::tick_events::tick_waterfall_next::Error {
                    kind: error.kind,
                    detail: error.detail,
                },
            )),
        }
    }
}

impl receiver_bindings::test::tick_events::tick_waterfall_next::Host for HostState {}

wasmtime::component::bindgen!({
    path: "../wit",
    world: "core",
    imports: { default: trappable },
    exports: { default: async },
    with: {
        "crystarium:runtime/definition.plugin-definition": HostDefinition,
    },
});

const SUPPORTED_SERVICE_PACKAGE: &str = "test:echo";
const SUPPORTED_SERVICE_VERSIONS: &[&str] = &["0.1.0", "0.2.0"];
const SUPPORTED_EVENT_PACKAGE: &str = "test:tick-events";
const SUPPORTED_EVENT_VERSION: &str = "0.1.0";

fn parse_wit_name(name: &str) -> Option<(String, String, Option<String>)> {
    let (base, version) = match name.split_once('@') {
        Some((base, version)) => (base, Some(version.to_string())),
        None => (name, None),
    };
    let (package, interface) = base.split_once('/')?;
    if !package.contains(':') {
        return None;
    }
    Some((package.to_string(), interface.to_string(), version))
}

fn parse_version(version: &str) -> Option<(u64, u64)> {
    let mut parts = version.split('.');
    let major = parts.next()?.parse().ok()?;
    let minor = parts.next()?.parse().ok()?;
    if let Some(patch) = parts.next() {
        patch.parse::<u64>().ok()?;
    }
    if parts.next().is_some() {
        return None;
    }
    Some((major, minor))
}

fn compatible_version(actual: &str, supported: &str) -> bool {
    match (parse_version(actual), parse_version(supported)) {
        (Some((actual_major, actual_minor)), Some((supported_major, supported_minor))) => {
            actual_major == supported_major
                && (supported_major != 0 || actual_minor == supported_minor)
        }
        _ => false,
    }
}

fn effective_services(config: &HostConfig) -> Vec<config::ContractVersion> {
    if config.allowed_services.is_empty() {
        SUPPORTED_SERVICE_VERSIONS
            .iter()
            .map(|version| {
                config::ContractVersion::service(SUPPORTED_SERVICE_PACKAGE, "service", version)
            })
            .collect()
    } else {
        config.allowed_services.clone()
    }
}

fn effective_events(config: &HostConfig) -> Vec<config::ContractVersion> {
    if config.allowed_events.is_empty() {
        vec![
            config::ContractVersion::event(
                SUPPORTED_EVENT_PACKAGE,
                "tick",
                SUPPORTED_EVENT_VERSION,
                "emit",
            ),
            config::ContractVersion::event(
                SUPPORTED_EVENT_PACKAGE,
                "tick-bail",
                SUPPORTED_EVENT_VERSION,
                "bail",
            ),
            config::ContractVersion::event(
                SUPPORTED_EVENT_PACKAGE,
                "tick-serial",
                SUPPORTED_EVENT_VERSION,
                "serial",
            ),
            config::ContractVersion::event(
                SUPPORTED_EVENT_PACKAGE,
                "tick-parallel",
                SUPPORTED_EVENT_VERSION,
                "parallel",
            ),
            config::ContractVersion::event(
                SUPPORTED_EVENT_PACKAGE,
                "tick-waterfall",
                SUPPORTED_EVENT_VERSION,
                "waterfall",
            ),
        ]
    } else {
        config.allowed_events.clone()
    }
}

fn service_contract_version(
    config: &HostConfig,
    package: &str,
    interface: &str,
    version: Option<&str>,
) -> Result<String> {
    let Some(version) = version else {
        bail!("service contract {package}/{interface} has no version");
    };
    let service_role = matches!(
        interface,
        "service" | "provider" | "client" | "optional-client"
    );
    let allowed = effective_services(config).into_iter().any(|contract| {
        contract.package == package
            && (contract.interface == interface
                || (contract.interface == "service" && service_role))
            && compatible_version(version, &contract.version)
    });
    if !allowed {
        bail!("service contract {package}/{interface}@{version} is not allowed by this host");
    }
    Ok(version.to_string())
}

fn event_contract_version(
    config: &HostConfig,
    package: &str,
    interface: &str,
    version: Option<&str>,
) -> Result<String> {
    let Some(version) = version else {
        bail!("event contract {package}/{interface} has no version");
    };
    let base_interface = interface
        .strip_suffix("-handler")
        .or_else(|| interface.strip_suffix("-subscribe"))
        .unwrap_or(interface);
    let base_interface = base_interface
        .strip_suffix("-next")
        .unwrap_or(base_interface);
    let allowed = effective_events(config).into_iter().any(|contract| {
        contract.package == package
            && contract.interface == base_interface
            && compatible_version(version, &contract.version)
    });
    if !allowed {
        bail!("event contract {package}/{interface}@{version} is not allowed by this host");
    }
    Ok(version.to_string())
}

fn is_allowed_service_package(config: &HostConfig, package: &str) -> bool {
    effective_services(config)
        .iter()
        .any(|contract| contract.package == package)
}

fn is_allowed_event_package(config: &HostConfig, package: &str) -> bool {
    effective_events(config)
        .iter()
        .any(|contract| contract.package == package)
}

fn describe_component(
    engine: &wasmtime::Engine,
    component: &wasmtime::component::Component,
    identity: String,
    config: &HostConfig,
) -> Result<ComponentMetadata> {
    let mut lifecycle = LifecycleFlags {
        start: false,
        stop: false,
        cleanup: false,
        validate: false,
    };
    let mut requires = Vec::new();
    let mut provider_exports: HashMap<String, String> = HashMap::new();
    let mut service_exports: HashMap<String, String> = HashMap::new();
    let mut event_imports = Vec::new();
    let mut event_exports = Vec::new();
    let component_type = component.component_type();

    for (name, _) in component_type.imports(engine) {
        let Some((package, interface, version)) = parse_wit_name(name) else {
            bail!("unsupported component import {name}");
        };
        if package == "crystarium:plugin" {
            if interface != "context" && interface != "types" {
                bail!("unsupported plugin import {name}");
            }
            continue;
        }
        if is_allowed_service_package(config, &package) {
            let version =
                service_contract_version(config, &package, &interface, version.as_deref())?;
            match interface.as_str() {
                "client" | "optional-client" => {
                    let service = crate::crystarium::runtime::types::Service {
                        id: crate::crystarium::runtime::types::InterfaceId {
                            package_name: package.clone(),
                            interface_name: "service".to_string(),
                        },
                        version,
                    };
                    requires.push(crate::crystarium::runtime::types::Requirement {
                        service,
                        required: interface == "client",
                    });
                }
                "service" => (),
                _ => bail!("unsupported service interface import {name}"),
            }
            continue;
        }
        if is_allowed_event_package(config, &package) {
            let version = event_contract_version(config, &package, &interface, version.as_deref())?;
            match interface.as_str() {
                "tick" => {
                    event_imports.push(crate::crystarium::runtime::types::Event {
                        id: crate::crystarium::runtime::types::InterfaceId {
                            package_name: package.clone(),
                            interface_name: "tick".to_string(),
                        },
                        version,
                        mode: crate::crystarium::runtime::types::EventMode::Emit,
                    });
                }
                "tick-bail" => {
                    event_imports.push(crate::crystarium::runtime::types::Event {
                        id: crate::crystarium::runtime::types::InterfaceId {
                            package_name: package.clone(),
                            interface_name: "tick-bail".to_string(),
                        },
                        version,
                        mode: crate::crystarium::runtime::types::EventMode::Bail,
                    });
                }
                "tick-serial" => {
                    event_imports.push(crate::crystarium::runtime::types::Event {
                        id: crate::crystarium::runtime::types::InterfaceId {
                            package_name: package.clone(),
                            interface_name: "tick-serial".to_string(),
                        },
                        version,
                        mode: crate::crystarium::runtime::types::EventMode::Serial,
                    });
                }
                "tick-parallel" => {
                    event_imports.push(crate::crystarium::runtime::types::Event {
                        id: crate::crystarium::runtime::types::InterfaceId {
                            package_name: package.clone(),
                            interface_name: "tick-parallel".to_string(),
                        },
                        version,
                        mode: crate::crystarium::runtime::types::EventMode::Parallel,
                    });
                }
                "tick-waterfall" => {
                    event_imports.push(crate::crystarium::runtime::types::Event {
                        id: crate::crystarium::runtime::types::InterfaceId {
                            package_name: package.clone(),
                            interface_name: "tick-waterfall".to_string(),
                        },
                        version,
                        mode: crate::crystarium::runtime::types::EventMode::Waterfall,
                    });
                }
                "tick-subscribe" => (),
                "tick-bail-subscribe" => (),
                "tick-serial-subscribe" => (),
                "tick-parallel-subscribe" => (),
                "tick-waterfall-subscribe" => (),
                "tick-waterfall-next" => (),
                _ => bail!("unsupported event interface import {name}"),
            }
            continue;
        }
        bail!("unsupported component import {name}");
    }

    for (name, _) in component_type.exports(engine) {
        let Some((package, interface, version)) = parse_wit_name(name) else {
            bail!("unsupported component export {name}");
        };
        if package == "crystarium:plugin" {
            match interface.as_str() {
                "start" => lifecycle.start = true,
                "stop" => lifecycle.stop = true,
                "cleanup" => lifecycle.cleanup = true,
                "validate" => lifecycle.validate = true,
                "effect" => (),
                _ => bail!("unsupported plugin export {name}"),
            }
            continue;
        }
        if is_allowed_service_package(config, &package) {
            let version =
                service_contract_version(config, &package, &interface, version.as_deref())?;
            match interface.as_str() {
                "provider" => {
                    if provider_exports.insert(package.clone(), version).is_some() {
                        bail!("duplicate provider interface export {name}");
                    }
                }
                "service" => {
                    if service_exports.insert(package.clone(), version).is_some() {
                        bail!("duplicate service interface export {name}");
                    }
                }
                _ => bail!("unsupported service interface export {name}"),
            }
            continue;
        }
        if is_allowed_event_package(config, &package) {
            let version = event_contract_version(config, &package, &interface, version.as_deref())?;
            match interface.as_str() {
                "tick-handler" => {
                    event_exports.push(crate::crystarium::runtime::types::Event {
                        id: crate::crystarium::runtime::types::InterfaceId {
                            package_name: package.clone(),
                            interface_name: "tick".to_string(),
                        },
                        version,
                        mode: crate::crystarium::runtime::types::EventMode::Emit,
                    });
                }
                "tick-bail-handler" => {
                    event_exports.push(crate::crystarium::runtime::types::Event {
                        id: crate::crystarium::runtime::types::InterfaceId {
                            package_name: package.clone(),
                            interface_name: "tick-bail".to_string(),
                        },
                        version,
                        mode: crate::crystarium::runtime::types::EventMode::Bail,
                    });
                }
                "tick-serial-handler" => {
                    event_exports.push(crate::crystarium::runtime::types::Event {
                        id: crate::crystarium::runtime::types::InterfaceId {
                            package_name: package.clone(),
                            interface_name: "tick-serial".to_string(),
                        },
                        version,
                        mode: crate::crystarium::runtime::types::EventMode::Serial,
                    });
                }
                "tick-parallel-handler" => {
                    event_exports.push(crate::crystarium::runtime::types::Event {
                        id: crate::crystarium::runtime::types::InterfaceId {
                            package_name: package.clone(),
                            interface_name: "tick-parallel".to_string(),
                        },
                        version,
                        mode: crate::crystarium::runtime::types::EventMode::Parallel,
                    });
                }
                "tick-waterfall-handler" => {
                    event_exports.push(crate::crystarium::runtime::types::Event {
                        id: crate::crystarium::runtime::types::InterfaceId {
                            package_name: package.clone(),
                            interface_name: "tick-waterfall".to_string(),
                        },
                        version,
                        mode: crate::crystarium::runtime::types::EventMode::Waterfall,
                    });
                }
                _ => bail!("unsupported event interface export {name}"),
            }
            continue;
        }
        bail!("unsupported component export {name}");
    }

    let mut provides = Vec::new();
    for (package, provider_version) in &provider_exports {
        let Some(service_version) = service_exports.get(package) else {
            bail!("provider export {package}/provider has no service interface export");
        };
        if !compatible_version(provider_version, service_version) {
            bail!(
                "provider export {package}/provider@{provider_version} does not match service interface version {service_version}"
            );
        }
        provides.push(crate::crystarium::runtime::types::Service {
            id: crate::crystarium::runtime::types::InterfaceId {
                package_name: package.clone(),
                interface_name: "service".to_string(),
            },
            version: provider_version.clone(),
        });
    }
    for package in service_exports.keys() {
        if !provider_exports.contains_key(package) {
            bail!("service interface export {package}/service has no provider interface export");
        }
    }

    Ok(ComponentMetadata {
        identity,
        lifecycle,
        provides,
        requires,
        event_imports,
        event_exports,
    })
}

impl wasmtime::component::HasData for HostState {
    type Data<'a> = &'a mut HostState;
}

impl crate::crystarium::runtime::definition::HostPluginDefinition for HostState {
    fn identity(&mut self, this: Resource<HostDefinition>) -> wasmtime::Result<String> {
        Ok(self.table.get(&this)?.identity.clone())
    }

    fn provides(
        &mut self,
        this: Resource<HostDefinition>,
    ) -> wasmtime::Result<Vec<crate::crystarium::runtime::definition::Service>> {
        Ok(self.table.get(&this)?.provides.clone())
    }

    fn requires(
        &mut self,
        this: Resource<HostDefinition>,
    ) -> wasmtime::Result<Vec<crate::crystarium::runtime::definition::Requirement>> {
        Ok(self.table.get(&this)?.requires.clone())
    }

    fn lifecycle(
        &mut self,
        this: Resource<HostDefinition>,
    ) -> wasmtime::Result<crate::crystarium::runtime::definition::Lifecycle> {
        let definition = self.table.get(&this)?;
        Ok(crate::crystarium::runtime::definition::Lifecycle {
            start: definition.lifecycle.start,
            stop: definition.lifecycle.stop,
            cleanup: definition.lifecycle.cleanup,
            validate: definition.lifecycle.validate,
        })
    }

    fn event_imports(
        &mut self,
        this: Resource<HostDefinition>,
    ) -> wasmtime::Result<Vec<crate::crystarium::runtime::definition::Event>> {
        Ok(self.table.get(&this)?.event_imports.clone())
    }

    fn event_exports(
        &mut self,
        this: Resource<HostDefinition>,
    ) -> wasmtime::Result<Vec<crate::crystarium::runtime::definition::Event>> {
        Ok(self.table.get(&this)?.event_exports.clone())
    }

    fn drop(&mut self, this: Resource<HostDefinition>) -> wasmtime::Result<()> {
        self.table.delete(this)?;
        Ok(())
    }
}

impl crate::crystarium::runtime::definition::Host for HostState {}

fn runtime_error(kind: &str, detail: &str) -> crate::crystarium::runtime::types::Error {
    crate::crystarium::runtime::types::Error {
        kind: kind.to_string(),
        detail: Some(detail.to_string()),
    }
}

fn plugin_error_to_runtime(error: PluginError) -> crate::crystarium::runtime::types::Error {
    crate::crystarium::runtime::types::Error {
        kind: error.kind,
        detail: error.detail,
    }
}

impl crate::crystarium::runtime::host::HostWithStore<HostState> for HostState {
    async fn start_activation(
        accessor: &Accessor<HostState, HostState>,
        definition: String,
        _instance: u64,
        config: String,
        token: u64,
    ) -> wasmtime::Result<Result<u64, crate::crystarium::runtime::host::Error>> {
        let prepared = accessor.with(
            |mut access| -> wasmtime::Result<
                Option<(
                    PluginLifecycle,
                    u64,
                    Option<crate::exports::crystarium::core::host::Guest>,
                )>,
            > {
                let state = access.get();
                let existing = match state.plugin_instances.get(&_instance) {
                    Some(plugin) => {
                        if plugin.identity != definition {
                            return Ok(None);
                        }
                        Some(plugin.lifecycle.clone())
                    }
                    None => None,
                };
                let lifecycle = match existing {
                    Some(lifecycle) => lifecycle,
                    None => {
                        let Some(pool) = state.plugin_pools.get_mut(&definition) else {
                            return Ok(None);
                        };
                        let Some(plugin) = pool.pop() else {
                            return Ok(None);
                        };
                        let lifecycle = plugin.lifecycle.clone();
                        state.plugin_instances.insert(_instance, plugin);
                        lifecycle
                    }
                };
                let activation_id = state.next_activation;
                state.next_activation += 1;
                Ok(Some((lifecycle, activation_id, state.core_host.clone())))
            },
        )?;
        let Some((lifecycle, activation_id, core_host)) = prepared else {
            return Ok(Err(runtime_error(
                "unknown-definition",
                "the requested definition is not loaded in this host",
            )));
        };
        let Some(core_host) = core_host else {
            return Ok(Err(runtime_error(
                "core-context-unavailable",
                "the core host bridge is not available",
            )));
        };

        let core_context = match core_host
            .call_context_for(accessor, token, activation_id)
            .await?
        {
            Ok(context) => context,
            Err(error) => {
                return Ok(Err(runtime_error(
                    "context-for-failed",
                    &format!("{error:?}"),
                )));
            }
        };

        let core_context_guest =
            accessor.with(|mut access| access.get().core_context_guest.clone());
        let Some(core_context_guest) = core_context_guest else {
            core_context.resource_drop_concurrent(accessor).await?;
            return Ok(Err(runtime_error(
                "core-context-unavailable",
                "the core context export is not available",
            )));
        };
        let (activation_from_core,) = core_context_guest
            .context()
            .func_activation_id()
            .call_concurrent(accessor, (core_context,))
            .await?;
        if activation_from_core != activation_id {
            core_context.resource_drop_concurrent(accessor).await?;
            return Ok(Err(runtime_error(
                "context-mismatch",
                "the core context reported a different activation id",
            )));
        }

        let context = accessor.with(|mut access| -> wasmtime::Result<Resource<HostContext>> {
            let state = access.get();
            state.host_contexts_created += 1;
            Ok(state.table.push(HostContext {
                activation_id: activation_from_core,
            })?)
        })?;

        let kind = lifecycle.kind();
        let activation_lifecycle = lifecycle.clone();
        let (previous_activation, previous_lifecycle) = accessor.with(
            |mut access| -> wasmtime::Result<(Option<u64>, Option<(u64, PluginLifecycle)>)> {
                let state = access.get();
                let previous_activation = state.current_activation;
                let previous_lifecycle = state.current_lifecycle.clone();
                state.current_activation = Some(activation_id);
                state.current_lifecycle = Some((activation_id, activation_lifecycle.clone()));
                Ok((previous_activation, previous_lifecycle))
            },
        )?;
        let result = lifecycle.start(accessor, context, config).await;
        accessor.with(|mut access| -> wasmtime::Result<()> {
            let state = access.get();
            state.current_activation = previous_activation;
            state.current_lifecycle = previous_lifecycle;
            Ok(())
        })?;
        flush_pending_provider_service_drops(accessor).await?;
        let result = result?;
        match result {
            Ok(()) => {
                accessor.with(|mut access| -> wasmtime::Result<()> {
                    let state = access.get();
                    state.activations.insert(
                        activation_id,
                        PluginActivation {
                            lifecycle: activation_lifecycle,
                            stopped: false,
                            cleanup_done: false,
                        },
                    );
                    state.core_contexts.insert(activation_id, core_context);
                    state.core_contexts_created += 1;
                    state.plugin_starts += 1;
                    state
                        .diagnostics
                        .record(format!("activation-started activation={activation_id}"));
                    match kind {
                        PluginKind::Basic => (),
                        PluginKind::Provider => state.provider_starts += 1,
                        PluginKind::Consumer | PluginKind::ConsumerV2 => state.consumer_starts += 1,
                        PluginKind::OptionalConsumer => state.optional_consumer_starts += 1,
                        PluginKind::Minimal => (),
                        PluginKind::NoStart => (),
                        PluginKind::Sender => (),
                        PluginKind::Receiver => (),
                    }
                    Ok(())
                })?;
                Ok(Ok(activation_id))
            }
            Err(error) => {
                core_context.resource_drop_concurrent(accessor).await?;
                Ok(Err(plugin_error_to_runtime(error)))
            }
        }
    }

    async fn validate_config(
        accessor: &Accessor<HostState, HostState>,
        definition: String,
        config: String,
    ) -> wasmtime::Result<Result<(), crate::crystarium::runtime::host::Error>> {
        let lifecycle = accessor.with(|mut access| {
            let state = access.get();
            state
                .plugin_instances
                .values()
                .find(|plugin| plugin.identity == definition)
                .map(|plugin| plugin.lifecycle.clone())
                .or_else(|| {
                    state
                        .plugin_pools
                        .get(&definition)
                        .and_then(|pool| pool.first().map(|plugin| plugin.lifecycle.clone()))
                })
        });
        let Some(lifecycle) = lifecycle else {
            return Ok(Err(runtime_error(
                "unknown-definition",
                "the requested definition is not loaded in this host",
            )));
        };
        let result = lifecycle.validate(accessor, config).await?;
        match result {
            Ok(()) => Ok(Ok(())),
            Err(error) => Ok(Err(plugin_error_to_runtime(error))),
        }
    }

    async fn stop_activation(
        accessor: &Accessor<HostState, HostState>,
        activation: u64,
    ) -> wasmtime::Result<Result<(), crate::crystarium::runtime::host::Error>> {
        flush_pending_provider_service_drops(accessor).await?;
        let state = accessor.with(|mut access| {
            access
                .get()
                .activations
                .get(&activation)
                .map(|entry| (entry.lifecycle.clone(), entry.stopped))
        });
        let Some((lifecycle, stopped)) = state else {
            return Ok(Ok(()));
        };
        if stopped {
            return Ok(Ok(()));
        }
        let previous_activation = accessor.with(|mut access| -> wasmtime::Result<Option<u64>> {
            let state = access.get();
            let previous = state.current_activation;
            state.current_activation = Some(activation);
            Ok(previous)
        })?;
        let result = lifecycle.stop(accessor).await;
        accessor.with(|mut access| -> wasmtime::Result<()> {
            access.get().current_activation = previous_activation;
            Ok(())
        })?;
        flush_pending_provider_service_drops(accessor).await?;
        let result = result?;
        match result {
            Ok(()) => {
                let core_context = accessor.with(|mut access| {
                    let state = access.get();
                    let mut release = false;
                    if let Some(entry) = state.activations.get_mut(&activation) {
                        entry.stopped = true;
                        release = entry.cleanup_done;
                    }
                    state.plugin_stops += 1;
                    state
                        .diagnostics
                        .record(format!("activation-stopped activation={activation}"));
                    let core_context = if release {
                        state.core_contexts.remove(&activation)
                    } else {
                        None
                    };
                    if release {
                        state.activations.remove(&activation);
                    }
                    core_context
                });
                if let Some(core_context) = core_context {
                    core_context.resource_drop_concurrent(accessor).await?;
                }
                Ok(Ok(()))
            }
            Err(error) => Ok(Err(plugin_error_to_runtime(error))),
        }
    }

    async fn cleanup_activation(
        accessor: &Accessor<HostState, HostState>,
        activation: u64,
    ) -> wasmtime::Result<Result<(), crate::crystarium::runtime::host::Error>> {
        flush_pending_provider_service_drops(accessor).await?;
        let lifecycle = accessor.with(|mut access| {
            access
                .get()
                .activations
                .get(&activation)
                .map(|entry| entry.lifecycle.clone())
        });
        let Some(lifecycle) = lifecycle else {
            return Ok(Ok(()));
        };
        let previous_activation = accessor.with(|mut access| -> wasmtime::Result<Option<u64>> {
            let state = access.get();
            let previous = state.current_activation;
            state.current_activation = Some(activation);
            Ok(previous)
        })?;
        let effect_result = dispose_effects(accessor, activation).await;
        let effect_result = match effect_result {
            Ok(result) => result,
            Err(error) => {
                accessor.with(|mut access| -> wasmtime::Result<()> {
                    access.get().current_activation = previous_activation;
                    Ok(())
                })?;
                return Err(error);
            }
        };
        if let Err(error) = effect_result {
            accessor.with(|mut access| -> wasmtime::Result<()> {
                access.get().current_activation = previous_activation;
                Ok(())
            })?;
            return Ok(Err(plugin_error_to_runtime(error)));
        }
        let context = accessor.with(|mut access| -> wasmtime::Result<Resource<HostContext>> {
            let state = access.get();
            state.host_contexts_created += 1;
            Ok(state.table.push(HostContext {
                activation_id: activation,
            })?)
        })?;
        let result = lifecycle.cleanup(accessor, context).await;
        accessor.with(|mut access| -> wasmtime::Result<()> {
            access.get().current_activation = previous_activation;
            Ok(())
        })?;
        flush_pending_provider_service_drops(accessor).await?;
        let result = result?;
        match result {
            Ok(()) => {
                let core_context = accessor.with(|mut access| {
                    let state = access.get();
                    let mut release = false;
                    if let Some(entry) = state.activations.get_mut(&activation) {
                        entry.cleanup_done = true;
                        release = entry.stopped;
                    }
                    state.plugin_cleanups += 1;
                    state
                        .diagnostics
                        .record(format!("activation-cleaned activation={activation}"));
                    let core_context = if release {
                        state.core_contexts.remove(&activation)
                    } else {
                        None
                    };
                    if release {
                        state.activations.remove(&activation);
                    }
                    core_context
                });
                if let Some(core_context) = core_context {
                    core_context.resource_drop_concurrent(accessor).await?;
                }
                Ok(Ok(()))
            }
            Err(error) => Ok(Err(plugin_error_to_runtime(error))),
        }
    }

    async fn create_effect(
        accessor: &Accessor<HostState, HostState>,
        activation: u64,
    ) -> wasmtime::Result<Result<(), crate::crystarium::runtime::host::Error>> {
        match create_effect_for_activation(accessor, activation).await? {
            Ok(()) => Ok(Ok(())),
            Err(error) => Ok(Err(plugin_error_to_runtime(error))),
        }
    }

    async fn install_child(
        accessor: &Accessor<HostState, HostState>,
        activation: u64,
        name: String,
        config: String,
    ) -> wasmtime::Result<Result<(), crate::crystarium::runtime::host::Error>> {
        match install_child_for_activation(accessor, activation, name, config).await? {
            Ok(operation) => {
                operation.resource_drop_concurrent(accessor).await?;
                Ok(Ok(()))
            }
            Err(error) => Ok(Err(plugin_error_to_runtime(error))),
        }
    }

    async fn activation_future(
        accessor: &Accessor<HostState, HostState>,
        activation: u64,
    ) -> wasmtime::Result<Result<FutureReader<u64>, crate::crystarium::runtime::host::Error>> {
        Ok(Ok(create_activation_future(accessor, activation).await?))
    }

    async fn activation_stream(
        accessor: &Accessor<HostState, HostState>,
        activation: u64,
    ) -> wasmtime::Result<Result<StreamReader<u64>, crate::crystarium::runtime::host::Error>> {
        Ok(Ok(create_activation_stream(accessor, activation).await?))
    }

    async fn dispatch_handler(
        accessor: &Accessor<HostState, HostState>,
        handler_activation: u64,
        event_id: crate::crystarium::runtime::types::InterfaceId,
        token: u64,
    ) -> wasmtime::Result<Result<(), crate::crystarium::runtime::host::Error>> {
        let value = accessor.with(|mut access| -> wasmtime::Result<Option<u32>> {
            Ok(access.get().event_invocations.get(&token).copied())
        })?;
        let lifecycle =
            accessor.with(|mut access| -> wasmtime::Result<Option<PluginLifecycle>> {
                Ok(access
                    .get()
                    .activations
                    .get(&handler_activation)
                    .map(|entry| entry.lifecycle.clone()))
            })?;
        let Some(value) = value else {
            return Ok(Err(runtime_error(
                "event-token-unavailable",
                "the event token has no payload",
            )));
        };
        let Some(lifecycle) = lifecycle else {
            return Ok(Err(runtime_error(
                "event-handler-unavailable",
                "the handler activation is not active",
            )));
        };
        let PluginLifecycle::Receiver { handler, .. } = lifecycle else {
            return Ok(Err(runtime_error(
                "event-handler-unavailable",
                "the handler activation does not export a tick handler",
            )));
        };
        accessor.with(|mut access| -> wasmtime::Result<()> {
            access.get().event_dispatches.push((
                handler_activation,
                event_id.interface_name.clone(),
                token,
            ));
            Ok(())
        })?;
        let previous_activation = accessor.with(|mut access| -> wasmtime::Result<Option<u64>> {
            let state = access.get();
            let previous = state.current_activation;
            state.current_activation = Some(handler_activation);
            Ok(previous)
        })?;
        let result = handler.call_handle(accessor, value).await;
        accessor.with(|mut access| -> wasmtime::Result<()> {
            access.get().current_activation = previous_activation;
            Ok(())
        })?;
        match result? {
            Ok(()) => Ok(Ok(())),
            Err(error) => Ok(Err(plugin_error_to_runtime(PluginError {
                kind: error.kind,
                detail: error.detail,
            }))),
        }
    }

    async fn dispatch_handler_decision(
        accessor: &Accessor<HostState, HostState>,
        handler_activation: u64,
        event_id: crate::crystarium::runtime::types::InterfaceId,
        token: u64,
    ) -> wasmtime::Result<Result<Option<String>, crate::crystarium::runtime::host::Error>> {
        let value = accessor.with(|mut access| -> wasmtime::Result<Option<u32>> {
            Ok(access.get().event_invocations.get(&token).copied())
        })?;
        let lifecycle =
            accessor.with(|mut access| -> wasmtime::Result<Option<PluginLifecycle>> {
                Ok(access
                    .get()
                    .activations
                    .get(&handler_activation)
                    .map(|entry| entry.lifecycle.clone()))
            })?;
        let Some(value) = value else {
            return Ok(Err(runtime_error(
                "event-token-unavailable",
                "the decision event token has no payload",
            )));
        };
        let Some(lifecycle) = lifecycle else {
            return Ok(Err(runtime_error(
                "event-handler-unavailable",
                "the decision handler activation is not active",
            )));
        };
        let PluginLifecycle::Receiver {
            bail_handler,
            serial_handler,
            ..
        } = lifecycle
        else {
            return Ok(Err(runtime_error(
                "event-handler-unavailable",
                "the handler activation does not export a decision handler",
            )));
        };
        accessor.with(|mut access| -> wasmtime::Result<()> {
            access.get().event_dispatches.push((
                handler_activation,
                event_id.interface_name.clone(),
                token,
            ));
            Ok(())
        })?;
        let previous_activation = accessor.with(|mut access| -> wasmtime::Result<Option<u64>> {
            let state = access.get();
            let previous = state.current_activation;
            state.current_activation = Some(handler_activation);
            Ok(previous)
        })?;
        let outcome = match event_id.interface_name.as_str() {
            "tick-bail" => {
                let result = bail_handler.call_handle(accessor, value).await;
                accessor.with(|mut access| -> wasmtime::Result<()> {
                    access.get().current_activation = previous_activation;
                    Ok(())
                })?;
                match result? {
                    Ok(
                        receiver_bindings::exports::test::tick_events::tick_bail_handler::Decision::Continue,
                    ) => Ok(None),
                    Ok(
                        receiver_bindings::exports::test::tick_events::tick_bail_handler::Decision::Stop(
                            value,
                        ),
                    ) => Ok(Some(value)),
                    Err(error) => Err(plugin_error_to_runtime(PluginError {
                        kind: error.kind,
                        detail: error.detail,
                    })),
                }
            }
            "tick-serial" => {
                let result = serial_handler.call_handle(accessor, value).await;
                accessor.with(|mut access| -> wasmtime::Result<()> {
                    access.get().current_activation = previous_activation;
                    Ok(())
                })?;
                match result? {
                    Ok(
                        receiver_bindings::exports::test::tick_events::tick_serial_handler::Decision::Continue,
                    ) => Ok(None),
                    Ok(
                        receiver_bindings::exports::test::tick_events::tick_serial_handler::Decision::Stop(
                            value,
                        ),
                    ) => Ok(Some(value)),
                    Err(error) => Err(plugin_error_to_runtime(PluginError {
                        kind: error.kind,
                        detail: error.detail,
                    })),
                }
            }
            _ => {
                accessor.with(|mut access| -> wasmtime::Result<()> {
                    access.get().current_activation = previous_activation;
                    Ok(())
                })?;
                Err(runtime_error(
                    "event-mode-unavailable",
                    "the event has no decision handler",
                ))
            }
        };
        Ok(outcome.map(|stop| stop.map(|value| value.to_string())))
    }

    async fn dispatch_handler_parallel(
        accessor: &Accessor<HostState, HostState>,
        handler_activation: u64,
        event_id: crate::crystarium::runtime::types::InterfaceId,
        token: u64,
    ) -> wasmtime::Result<Result<String, crate::crystarium::runtime::host::Error>> {
        let value = accessor.with(|mut access| -> wasmtime::Result<Option<u32>> {
            Ok(access.get().event_invocations.get(&token).copied())
        })?;
        let lifecycle =
            accessor.with(|mut access| -> wasmtime::Result<Option<PluginLifecycle>> {
                Ok(access
                    .get()
                    .activations
                    .get(&handler_activation)
                    .map(|entry| entry.lifecycle.clone()))
            })?;
        let Some(value) = value else {
            return Ok(Err(runtime_error(
                "event-token-unavailable",
                "the parallel event token has no payload",
            )));
        };
        let Some(lifecycle) = lifecycle else {
            return Ok(Err(runtime_error(
                "event-handler-unavailable",
                "the parallel handler activation is not active",
            )));
        };
        let PluginLifecycle::Receiver {
            parallel_handler, ..
        } = lifecycle
        else {
            return Ok(Err(runtime_error(
                "event-handler-unavailable",
                "the handler activation does not export a parallel handler",
            )));
        };
        accessor.with(|mut access| -> wasmtime::Result<()> {
            access.get().event_dispatches.push((
                handler_activation,
                event_id.interface_name.clone(),
                token,
            ));
            Ok(())
        })?;
        let previous_activation = accessor.with(|mut access| -> wasmtime::Result<Option<u64>> {
            let state = access.get();
            let previous = state.current_activation;
            state.current_activation = Some(handler_activation);
            Ok(previous)
        })?;
        let result = parallel_handler.call_handle(accessor, value).await;
        accessor.with(|mut access| -> wasmtime::Result<()> {
            access.get().current_activation = previous_activation;
            Ok(())
        })?;
        match result? {
            Ok(value) => Ok(Ok(value.to_string())),
            Err(error) => Ok(Err(plugin_error_to_runtime(PluginError {
                kind: error.kind,
                detail: error.detail,
            }))),
        }
    }

    async fn dispatch_handler_waterfall(
        accessor: &Accessor<HostState, HostState>,
        handler_activation: u64,
        event_id: crate::crystarium::runtime::types::InterfaceId,
        continuation: u64,
        input: String,
    ) -> wasmtime::Result<Result<String, crate::crystarium::runtime::host::Error>> {
        let value = input
            .parse::<u32>()
            .map_err(|_| wasmtime::Error::msg("waterfall input is not an unsigned integer"))?;
        let lifecycle =
            accessor.with(|mut access| -> wasmtime::Result<Option<PluginLifecycle>> {
                Ok(access
                    .get()
                    .activations
                    .get(&handler_activation)
                    .map(|entry| entry.lifecycle.clone()))
            })?;
        let Some(lifecycle) = lifecycle else {
            return Ok(Err(runtime_error(
                "event-handler-unavailable",
                "the waterfall handler activation is not active",
            )));
        };
        let PluginLifecycle::Receiver {
            waterfall_handler, ..
        } = lifecycle
        else {
            return Ok(Err(runtime_error(
                "event-handler-unavailable",
                "the handler activation does not export a waterfall handler",
            )));
        };
        accessor.with(|mut access| -> wasmtime::Result<()> {
            access.get().event_dispatches.push((
                handler_activation,
                event_id.interface_name.clone(),
                continuation,
            ));
            Ok(())
        })?;
        let next = accessor.with(
            |mut access| -> wasmtime::Result<Resource<HostWaterfallNext>> {
                Ok(access
                    .get()
                    .table
                    .push(HostWaterfallNext { continuation })?)
            },
        )?;
        let previous_activation = accessor.with(|mut access| -> wasmtime::Result<Option<u64>> {
            let state = access.get();
            let previous = state.current_activation;
            state.current_activation = Some(handler_activation);
            Ok(previous)
        })?;
        let result = waterfall_handler.call_handle(accessor, value, next).await;
        accessor.with(|mut access| -> wasmtime::Result<()> {
            access.get().current_activation = previous_activation;
            Ok(())
        })?;
        match result? {
            Ok(value) => Ok(Ok(value.to_string())),
            Err(error) => Ok(Err(plugin_error_to_runtime(PluginError {
                kind: error.kind,
                detail: error.detail,
            }))),
        }
    }
}

impl crate::crystarium::runtime::host::Host for HostState {
    fn supported_services(
        &mut self,
    ) -> wasmtime::Result<Vec<crate::crystarium::runtime::types::Service>> {
        self.supported_services_calls += 1;
        Ok(effective_services(&self.config)
            .into_iter()
            .map(|contract| crate::crystarium::runtime::types::Service {
                id: crate::crystarium::runtime::types::InterfaceId {
                    package_name: contract.package,
                    interface_name: contract.interface,
                },
                version: contract.version,
            })
            .collect())
    }

    fn supported_events(
        &mut self,
    ) -> wasmtime::Result<Vec<crate::crystarium::runtime::types::Event>> {
        self.supported_events_calls += 1;
        Ok(effective_events(&self.config)
            .into_iter()
            .map(|contract| crate::crystarium::runtime::types::Event {
                id: crate::crystarium::runtime::types::InterfaceId {
                    package_name: contract.package,
                    interface_name: contract.interface,
                },
                version: contract.version,
                mode: match contract.mode.as_deref() {
                    Some("bail") => crate::crystarium::runtime::types::EventMode::Bail,
                    Some("serial") => crate::crystarium::runtime::types::EventMode::Serial,
                    Some("parallel") => crate::crystarium::runtime::types::EventMode::Parallel,
                    Some("waterfall") => crate::crystarium::runtime::types::EventMode::Waterfall,
                    _ => crate::crystarium::runtime::types::EventMode::Emit,
                },
            })
            .collect())
    }

    fn definition_unused(&mut self, identity: String) -> wasmtime::Result<()> {
        self.definition_unused.push(identity.clone());
        self.diagnostics
            .record(format!("definition-unused identity={identity}"));
        if let Some(definition) = self.definitions.remove(&identity) {
            self.table.delete(definition)?;
            self.released_definitions += 1;
        }
        if let Some(pool) = self.plugin_pools.remove(&identity) {
            self.released_pool_instances += pool.len() as u64;
        }
        let before = self.plugin_instances.len();
        self.plugin_instances
            .retain(|_, plugin| plugin.identity != identity);
        self.released_plugin_instances += (before - self.plugin_instances.len()) as u64;
        Ok(())
    }
}

fn assert_succeeded(context: &str, result: OperationResult) -> Result<()> {
    match result {
        OperationResult::Succeeded(_) => Ok(()),
        other => bail!("{context} failed: {other:?}"),
    }
}

#[cfg(feature = "test-scenarios")]
pub mod scenario {
    use std::collections::{HashMap, HashSet};

    use anyhow::{Context, Result, bail};
    use sha2::{Digest, Sha256};

    use crate::exports::crystarium::core::operations::{
        LoaderEntry, OperationResult, Phase, State,
    };
    use crate::*;

    pub async fn run(args: Vec<String>) -> Result<()> {
        let mut args = args.into_iter();
        let usage = "usage: crystarium-host-tests <core.wasm> <plugin.wasm> <provider.wasm> <consumer.wasm> <optional-consumer.wasm> <minimal.wasm> <no-start.wasm> <sender.wasm> <receiver.wasm> <echo-v2-consumer.wasm>";
        let component_path = args.next().context(usage)?;
        let plugin_path = args.next().context(usage)?;
        let provider_path = args.next().context(usage)?;
        let consumer_path = args.next().context(usage)?;
        let optional_consumer_path = args.next().context(usage)?;
        let minimal_path = args.next().context(usage)?;
        let no_start_path = args.next().context(usage)?;
        let sender_path = args.next().context(usage)?;
        let receiver_path = args.next().context(usage)?;
        let echo_v2_consumer_path = args.next().context(usage)?;

        let host_config = HostConfig::default();
        let engine = config::build_engine(&host_config)?;
        let component = wasmtime::component::Component::from_file(&engine, &component_path)?;
        let plugin_bytes = std::fs::read(&plugin_path)?;
        let plugin_identity = hex::encode(Sha256::digest(&plugin_bytes));
        let plugin_component = wasmtime::component::Component::new(&engine, &plugin_bytes)?;
        let provider_bytes = std::fs::read(&provider_path)?;
        let provider_identity = hex::encode(Sha256::digest(&provider_bytes));
        let provider_component = wasmtime::component::Component::new(&engine, &provider_bytes)?;
        let consumer_bytes = std::fs::read(&consumer_path)?;
        let consumer_identity = hex::encode(Sha256::digest(&consumer_bytes));
        let consumer_component = wasmtime::component::Component::new(&engine, &consumer_bytes)?;
        let optional_consumer_bytes = std::fs::read(&optional_consumer_path)?;
        let optional_consumer_identity = hex::encode(Sha256::digest(&optional_consumer_bytes));
        let optional_consumer_component =
            wasmtime::component::Component::new(&engine, &optional_consumer_bytes)?;
        let minimal_bytes = std::fs::read(&minimal_path)?;
        let minimal_identity = hex::encode(Sha256::digest(&minimal_bytes));
        let minimal_component = wasmtime::component::Component::new(&engine, &minimal_bytes)?;
        let no_start_bytes = std::fs::read(&no_start_path)?;
        let no_start_identity = hex::encode(Sha256::digest(&no_start_bytes));
        let no_start_component = wasmtime::component::Component::new(&engine, &no_start_bytes)?;
        let sender_bytes = std::fs::read(&sender_path)?;
        let sender_identity = hex::encode(Sha256::digest(&sender_bytes));
        let sender_component = wasmtime::component::Component::new(&engine, &sender_bytes)?;
        let receiver_bytes = std::fs::read(&receiver_path)?;
        let receiver_identity = hex::encode(Sha256::digest(&receiver_bytes));
        let receiver_component = wasmtime::component::Component::new(&engine, &receiver_bytes)?;
        let echo_v2_consumer_bytes = std::fs::read(&echo_v2_consumer_path)?;
        let echo_v2_consumer_identity = hex::encode(Sha256::digest(&echo_v2_consumer_bytes));
        let echo_v2_consumer_component =
            wasmtime::component::Component::new(&engine, &echo_v2_consumer_bytes)?;
        let plugin_metadata = describe_component(
            &engine,
            &plugin_component,
            plugin_identity.clone(),
            &host_config,
        )?;
        let provider_metadata = describe_component(
            &engine,
            &provider_component,
            provider_identity.clone(),
            &host_config,
        )?;
        let consumer_metadata = describe_component(
            &engine,
            &consumer_component,
            consumer_identity.clone(),
            &host_config,
        )?;
        let optional_consumer_metadata = describe_component(
            &engine,
            &optional_consumer_component,
            optional_consumer_identity.clone(),
            &host_config,
        )?;
        let minimal_metadata = describe_component(
            &engine,
            &minimal_component,
            minimal_identity.clone(),
            &host_config,
        )?;
        let no_start_metadata = describe_component(
            &engine,
            &no_start_component,
            no_start_identity.clone(),
            &host_config,
        )?;
        let sender_metadata = describe_component(
            &engine,
            &sender_component,
            sender_identity.clone(),
            &host_config,
        )?;
        let receiver_metadata = describe_component(
            &engine,
            &receiver_component,
            receiver_identity.clone(),
            &host_config,
        )?;
        let echo_v2_consumer_metadata = describe_component(
            &engine,
            &echo_v2_consumer_component,
            echo_v2_consumer_identity.clone(),
            &host_config,
        )?;
        if !plugin_metadata.provides.is_empty() || !plugin_metadata.requires.is_empty() {
            bail!("the basic plugin unexpectedly declares services");
        }
        if provider_metadata.provides.len() != 1
            || !provider_metadata.requires.is_empty()
            || provider_metadata.provides[0].id.package_name != "test:echo"
            || provider_metadata.provides[0].id.interface_name != "service"
            || provider_metadata.provides[0].version != "0.1.0"
        {
            bail!(
                "provider metadata is wrong: {:?}",
                provider_metadata
                    .provides
                    .iter()
                    .map(|service| (
                        &service.id.package_name,
                        &service.id.interface_name,
                        &service.version
                    ))
                    .collect::<Vec<_>>()
            );
        }
        if consumer_metadata.provides.len() != 0
            || consumer_metadata.requires.len() != 1
            || consumer_metadata.requires[0].service.id.package_name != "test:echo"
            || consumer_metadata.requires[0].service.id.interface_name != "service"
            || consumer_metadata.requires[0].service.version != "0.1.0"
            || !consumer_metadata.requires[0].required
        {
            bail!("consumer metadata is wrong");
        }
        if !optional_consumer_metadata.provides.is_empty()
            || optional_consumer_metadata.requires.len() != 1
            || optional_consumer_metadata.requires[0]
                .service
                .id
                .package_name
                != "test:echo"
            || optional_consumer_metadata.requires[0]
                .service
                .id
                .interface_name
                != "service"
            || optional_consumer_metadata.requires[0].service.version != "0.1.0"
            || optional_consumer_metadata.requires[0].required
        {
            bail!("optional consumer metadata is wrong");
        }
        if !optional_consumer_metadata.lifecycle.start
            || !optional_consumer_metadata.lifecycle.stop
            || !optional_consumer_metadata.lifecycle.cleanup
        {
            bail!("optional consumer lifecycle metadata is wrong");
        }
        if !echo_v2_consumer_metadata.provides.is_empty()
            || echo_v2_consumer_metadata.requires.len() != 1
            || echo_v2_consumer_metadata.requires[0]
                .service
                .id
                .package_name
                != "test:echo"
            || echo_v2_consumer_metadata.requires[0]
                .service
                .id
                .interface_name
                != "service"
            || echo_v2_consumer_metadata.requires[0].service.version != "0.2.0"
            || !echo_v2_consumer_metadata.requires[0].required
            || !echo_v2_consumer_metadata.lifecycle.start
            || !echo_v2_consumer_metadata.lifecycle.stop
            || !echo_v2_consumer_metadata.lifecycle.cleanup
        {
            bail!("echo v2 consumer metadata is wrong");
        }
        if !plugin_metadata.lifecycle.start
            || !plugin_metadata.lifecycle.stop
            || !plugin_metadata.lifecycle.cleanup
            || !plugin_metadata.lifecycle.validate
            || provider_metadata.lifecycle.validate
            || consumer_metadata.lifecycle.validate
            || optional_consumer_metadata.lifecycle.validate
            || echo_v2_consumer_metadata.lifecycle.validate
        {
            bail!("plugin lifecycle metadata is wrong");
        }
        if !minimal_metadata.lifecycle.start
            || minimal_metadata.lifecycle.stop
            || minimal_metadata.lifecycle.cleanup
            || minimal_metadata.lifecycle.validate
            || !minimal_metadata.provides.is_empty()
            || !minimal_metadata.requires.is_empty()
        {
            bail!("minimal plugin metadata is wrong");
        }
        if no_start_metadata.lifecycle.start
            || !no_start_metadata.lifecycle.stop
            || !no_start_metadata.lifecycle.cleanup
            || no_start_metadata.lifecycle.validate
            || !no_start_metadata.provides.is_empty()
            || !no_start_metadata.requires.is_empty()
        {
            bail!("no-start plugin metadata is wrong");
        }
        for (label, metadata) in [
            ("basic", &plugin_metadata),
            ("provider", &provider_metadata),
            ("consumer", &consumer_metadata),
            ("echo-v2-consumer", &echo_v2_consumer_metadata),
            ("optional-consumer", &optional_consumer_metadata),
            ("minimal", &minimal_metadata),
            ("no-start", &no_start_metadata),
        ] {
            if !metadata.event_imports.is_empty() || !metadata.event_exports.is_empty() {
                bail!("{label} plugin unexpectedly declares events");
            }
        }
        if !sender_metadata.lifecycle.start
            || !sender_metadata.lifecycle.stop
            || !sender_metadata.lifecycle.cleanup
            || sender_metadata.lifecycle.validate
            || !sender_metadata.provides.is_empty()
            || !sender_metadata.requires.is_empty()
            || sender_metadata.event_imports.len() != 5
            || !sender_metadata.event_exports.is_empty()
        {
            bail!("sender plugin metadata is wrong");
        }
        let sender_tick = sender_metadata.event_imports.iter().find(|event| {
            event.id.interface_name == "tick" && event.id.package_name == "test:tick-events"
        });
        let sender_bail = sender_metadata.event_imports.iter().find(|event| {
            event.id.interface_name == "tick-bail" && event.id.package_name == "test:tick-events"
        });
        let sender_serial = sender_metadata.event_imports.iter().find(|event| {
            event.id.interface_name == "tick-serial" && event.id.package_name == "test:tick-events"
        });
        let sender_parallel = sender_metadata.event_imports.iter().find(|event| {
            event.id.interface_name == "tick-parallel"
                && event.id.package_name == "test:tick-events"
        });
        let sender_waterfall = sender_metadata.event_imports.iter().find(|event| {
            event.id.interface_name == "tick-waterfall"
                && event.id.package_name == "test:tick-events"
        });
        if !matches!(
            sender_tick.map(|event| event.mode.clone()),
            Some(crate::crystarium::runtime::types::EventMode::Emit)
        ) || !matches!(
            sender_bail.map(|event| event.mode.clone()),
            Some(crate::crystarium::runtime::types::EventMode::Bail)
        ) || !matches!(
            sender_serial.map(|event| event.mode.clone()),
            Some(crate::crystarium::runtime::types::EventMode::Serial)
        ) || !matches!(
            sender_parallel.map(|event| event.mode.clone()),
            Some(crate::crystarium::runtime::types::EventMode::Parallel)
        ) || !matches!(
            sender_waterfall.map(|event| event.mode.clone()),
            Some(crate::crystarium::runtime::types::EventMode::Waterfall)
        ) {
            bail!("sender event metadata is wrong");
        }
        if !receiver_metadata.lifecycle.start
            || !receiver_metadata.lifecycle.stop
            || !receiver_metadata.lifecycle.cleanup
            || receiver_metadata.lifecycle.validate
            || !receiver_metadata.provides.is_empty()
            || !receiver_metadata.requires.is_empty()
            || !receiver_metadata.event_imports.is_empty()
            || receiver_metadata.event_exports.len() != 5
        {
            bail!("receiver plugin metadata is wrong");
        }
        let receiver_tick = receiver_metadata.event_exports.iter().find(|event| {
            event.id.interface_name == "tick" && event.id.package_name == "test:tick-events"
        });
        let receiver_bail = receiver_metadata.event_exports.iter().find(|event| {
            event.id.interface_name == "tick-bail" && event.id.package_name == "test:tick-events"
        });
        let receiver_serial = receiver_metadata.event_exports.iter().find(|event| {
            event.id.interface_name == "tick-serial" && event.id.package_name == "test:tick-events"
        });
        let receiver_parallel = receiver_metadata.event_exports.iter().find(|event| {
            event.id.interface_name == "tick-parallel"
                && event.id.package_name == "test:tick-events"
        });
        let receiver_waterfall = receiver_metadata.event_exports.iter().find(|event| {
            event.id.interface_name == "tick-waterfall"
                && event.id.package_name == "test:tick-events"
        });
        if !matches!(
            receiver_tick.map(|event| event.mode.clone()),
            Some(crate::crystarium::runtime::types::EventMode::Emit)
        ) || !matches!(
            receiver_bail.map(|event| event.mode.clone()),
            Some(crate::crystarium::runtime::types::EventMode::Bail)
        ) || !matches!(
            receiver_serial.map(|event| event.mode.clone()),
            Some(crate::crystarium::runtime::types::EventMode::Serial)
        ) || !matches!(
            receiver_parallel.map(|event| event.mode.clone()),
            Some(crate::crystarium::runtime::types::EventMode::Parallel)
        ) || !matches!(
            receiver_waterfall.map(|event| event.mode.clone()),
            Some(crate::crystarium::runtime::types::EventMode::Waterfall)
        ) {
            bail!("receiver event metadata is wrong");
        }
        let mut linker = wasmtime::component::Linker::<HostState>::new(&engine);
        wasmtime_wasi::p2::add_to_linker_async(&mut linker)?;
        crate::crystarium::runtime::definition::add_to_linker::<HostState, HostState>(
            &mut linker,
            |state| state,
        )?;
        crate::crystarium::runtime::host::add_to_linker::<HostState, HostState>(
            &mut linker,
            |state| state,
        )?;

        let mut store = wasmtime::Store::new(&engine, HostState::new(host_config.clone())?);
        configure_store(&mut store, &host_config)?;
        if let Some(task) = spawn_epoch_ticker(&engine, &host_config) {
            store.data_mut().epoch_task = Some(task);
        }
        let instance = Core::instantiate_async(&mut store, &component, &linker).await?;
        store.data_mut().core_host = Some(instance.crystarium_core_host().clone());
        store.data_mut().core_context_guest = Some(instance.crystarium_plugin_context().clone());
        store.data_mut().core_plugin_types = Some(instance.crystarium_plugin_types().clone());

        let mut plugin_factories = HashMap::new();
        let mut plugin_linker = wasmtime::component::Linker::<HostState>::new(&engine);
        wasmtime_wasi::p2::add_to_linker_async(&mut plugin_linker)?;
        plugin_bindings::Plugin::add_to_linker::<HostState, HostState>(
            &mut plugin_linker,
            |state| state,
        )?;
        plugin_factories.insert(
            plugin_identity.clone(),
            PluginFactory {
                kind: PluginKind::Basic,
                component: plugin_component.clone(),
                linker: plugin_linker,
                pool_size: 6,
            },
        );

        let mut provider_linker = wasmtime::component::Linker::<HostState>::new(&engine);
        wasmtime_wasi::p2::add_to_linker_async(&mut provider_linker)?;
        provider_bindings::ProviderPlugin::add_to_linker::<HostState, HostState>(
            &mut provider_linker,
            |state| state,
        )?;
        plugin_factories.insert(
            provider_identity.clone(),
            PluginFactory {
                kind: PluginKind::Provider,
                component: provider_component.clone(),
                linker: provider_linker,
                pool_size: 3,
            },
        );

        let mut consumer_linker = wasmtime::component::Linker::<HostState>::new(&engine);
        wasmtime_wasi::p2::add_to_linker_async(&mut consumer_linker)?;
        consumer_bindings::ConsumerPlugin::add_to_linker::<HostState, HostState>(
            &mut consumer_linker,
            |state| state,
        )?;
        plugin_factories.insert(
            consumer_identity.clone(),
            PluginFactory {
                kind: PluginKind::Consumer,
                component: consumer_component.clone(),
                linker: consumer_linker,
                pool_size: 2,
            },
        );

        let mut echo_v2_consumer_linker = wasmtime::component::Linker::<HostState>::new(&engine);
        wasmtime_wasi::p2::add_to_linker_async(&mut echo_v2_consumer_linker)?;
        echo_v2_bindings::ConsumerPlugin::add_to_linker::<HostState, HostState>(
            &mut echo_v2_consumer_linker,
            |state| state,
        )?;
        plugin_factories.insert(
            echo_v2_consumer_identity.clone(),
            PluginFactory {
                kind: PluginKind::ConsumerV2,
                component: echo_v2_consumer_component.clone(),
                linker: echo_v2_consumer_linker,
                pool_size: 2,
            },
        );

        let mut optional_consumer_linker = wasmtime::component::Linker::<HostState>::new(&engine);
        wasmtime_wasi::p2::add_to_linker_async(&mut optional_consumer_linker)?;
        optional_consumer_bindings::OptionalConsumerPlugin::add_to_linker::<HostState, HostState>(
            &mut optional_consumer_linker,
            |state| state,
        )?;
        plugin_factories.insert(
            optional_consumer_identity.clone(),
            PluginFactory {
                kind: PluginKind::OptionalConsumer,
                component: optional_consumer_component.clone(),
                linker: optional_consumer_linker,
                pool_size: 1,
            },
        );

        let mut minimal_linker = wasmtime::component::Linker::<HostState>::new(&engine);
        wasmtime_wasi::p2::add_to_linker_async(&mut minimal_linker)?;
        minimal_bindings::PluginMinimal::add_to_linker::<HostState, HostState>(
            &mut minimal_linker,
            |state| state,
        )?;
        plugin_factories.insert(
            minimal_identity.clone(),
            PluginFactory {
                kind: PluginKind::Minimal,
                component: minimal_component.clone(),
                linker: minimal_linker,
                pool_size: 1,
            },
        );

        let mut no_start_linker = wasmtime::component::Linker::<HostState>::new(&engine);
        wasmtime_wasi::p2::add_to_linker_async(&mut no_start_linker)?;
        nostart_bindings::PluginNoStart::add_to_linker::<HostState, HostState>(
            &mut no_start_linker,
            |state| state,
        )?;
        plugin_factories.insert(
            no_start_identity.clone(),
            PluginFactory {
                kind: PluginKind::NoStart,
                component: no_start_component.clone(),
                linker: no_start_linker,
                pool_size: 1,
            },
        );

        let mut sender_linker = wasmtime::component::Linker::<HostState>::new(&engine);
        wasmtime_wasi::p2::add_to_linker_async(&mut sender_linker)?;
        sender_bindings::SenderPlugin::add_to_linker::<HostState, HostState>(
            &mut sender_linker,
            |state| state,
        )?;
        plugin_factories.insert(
            sender_identity.clone(),
            PluginFactory {
                kind: PluginKind::Sender,
                component: sender_component.clone(),
                linker: sender_linker,
                pool_size: 7,
            },
        );

        let mut receiver_linker = wasmtime::component::Linker::<HostState>::new(&engine);
        wasmtime_wasi::p2::add_to_linker_async(&mut receiver_linker)?;
        receiver_bindings::ReceiverPlugin::add_to_linker::<HostState, HostState>(
            &mut receiver_linker,
            |state| state,
        )?;
        plugin_factories.insert(
            receiver_identity.clone(),
            PluginFactory {
                kind: PluginKind::Receiver,
                component: receiver_component.clone(),
                linker: receiver_linker,
                pool_size: 13,
            },
        );

        let ops = instance.crystarium_core_operations();
        store.data_mut().core_operations = Some(ops.clone());

        let runtime = store
            .run_concurrent(async |accessor| ops.call_create_runtime(accessor).await)
            .await??;
        let runtime_id = ops.runtime().call_id(&mut store, runtime).await?;
        let root = ops.runtime().call_root(&mut store, runtime).await?;
        let root_id = ops.scope().call_id(&mut store, root).await?;
        let child = ops
            .scope()
            .call_child(&mut store, root)
            .await?
            .map_err(|error| anyhow::anyhow!("scope child failed: {error:?}"))?;
        let child_id = ops.scope().call_id(&mut store, child).await?;

        let child_close = store
            .run_concurrent(async |accessor| ops.scope().call_close(accessor, child).await)
            .await??;
        let child_close =
            child_close.map_err(|error| anyhow::anyhow!("scope close failed: {error:?}"))?;
        let child_result = store
            .run_concurrent(async |accessor| ops.operation().call_wait(accessor, child_close).await)
            .await??;
        let child_result =
            child_result.map_err(|error| anyhow::anyhow!("wait failed: {error:?}"))?;
        assert_succeeded("scope close", child_result)?;

        let invalid_definition_rep =
            ensure_definition(&mut store, &plugin_factories, &plugin_metadata).await?;
        let invalid_definition = Resource::<HostDefinition>::new_borrow(invalid_definition_rep);
        let invalid_install = store
            .run_concurrent(async |accessor| {
                ops.scope()
                    .call_install(accessor, root, invalid_definition, "bad".to_string())
                    .await
            })
            .await??;
        match invalid_install {
            Ok(_) => bail!("plugin validation accepted an invalid configuration"),
            Err(error) => {
                if error.kind != "invalid-config" {
                    bail!("plugin validation returned the wrong error: {error:?}");
                }
            }
        }
        if store.data().plugin_starts != 0
            || !store.data().plugin_instances.is_empty()
            || !store.data().core_contexts.is_empty()
        {
            bail!(
                "invalid configuration started a plugin: starts={}, instances={}, live-contexts={}",
                store.data().plugin_starts,
                store.data().plugin_instances.len(),
                store.data().core_contexts.len()
            );
        }

        let definition_rep =
            ensure_definition(&mut store, &plugin_factories, &plugin_metadata).await?;
        let definition = Resource::<HostDefinition>::new_borrow(definition_rep);
        let install_result = store
            .run_concurrent(async |accessor| {
                ops.scope()
                    .call_install(accessor, root, definition, "{}".to_string())
                    .await
            })
            .await??;
        let (registration, start_operation) =
            install_result.map_err(|error| anyhow::anyhow!("install failed: {error:?}"))?;
        let registration_id = ops.registration().call_id(&mut store, registration).await?;
        let start_result = store
            .run_concurrent(async |accessor| {
                ops.operation().call_wait(accessor, start_operation).await
            })
            .await??;
        let start_result =
            start_result.map_err(|error| anyhow::anyhow!("plugin start wait failed: {error:?}"))?;
        assert_succeeded("plugin start", start_result)?;
        if store.data().plugin_starts != 1 {
            bail!(
                "plugin start was expected once, observed {}",
                store.data().plugin_starts
            );
        }

        let second_definition_rep =
            ensure_definition(&mut store, &plugin_factories, &plugin_metadata).await?;
        let second_definition = Resource::<HostDefinition>::new_borrow(second_definition_rep);
        let second_install = store
            .run_concurrent(async |accessor| {
                ops.scope()
                    .call_install(accessor, root, second_definition, "{\"b\":1}".to_string())
                    .await
            })
            .await??;
        let (second_registration, second_start_operation) =
            second_install.map_err(|error| anyhow::anyhow!("second install failed: {error:?}"))?;
        let second_registration_id = ops
            .registration()
            .call_id(&mut store, second_registration)
            .await?;
        let second_start_result = store
            .run_concurrent(async |accessor| {
                ops.operation()
                    .call_wait(accessor, second_start_operation)
                    .await
            })
            .await??;
        let second_start_result = second_start_result
            .map_err(|error| anyhow::anyhow!("second plugin start wait failed: {error:?}"))?;
        assert_succeeded("second plugin start", second_start_result)?;
        let serials: HashSet<u64> = store
            .data()
            .plugin_instances
            .values()
            .map(|plugin| plugin.serial)
            .collect();
        if store.data().plugin_starts != 2
            || store.data().plugin_instances.len() != 2
            || serials.len() != 2
            || store.data().core_contexts.len() != 2
        {
            bail!(
                "two registrations did not use separate plugin instances: starts={}, instances={}, serials={:?}, live-contexts={}",
                store.data().plugin_starts,
                store.data().plugin_instances.len(),
                serials,
                store.data().core_contexts.len()
            );
        }

        let update_definition_rep =
            ensure_definition(&mut store, &plugin_factories, &plugin_metadata).await?;
        let update_definition = Resource::<HostDefinition>::new_borrow(update_definition_rep);
        let update_result = store
            .run_concurrent(async |accessor| {
                ops.registration()
                    .call_update(
                        accessor,
                        registration,
                        update_definition,
                        "{\"n\":2}".to_string(),
                    )
                    .await
            })
            .await??;
        let update_operation =
            update_result.map_err(|error| anyhow::anyhow!("update failed: {error:?}"))?;
        let update_wait = store
            .run_concurrent(async |accessor| {
                ops.operation().call_wait(accessor, update_operation).await
            })
            .await??;
        let update_wait =
            update_wait.map_err(|error| anyhow::anyhow!("update wait failed: {error:?}"))?;
        assert_succeeded("registration update", update_wait)?;
        if store.data().plugin_starts != 3
            || store.data().plugin_stops != 1
            || store.data().plugin_cleanups != 1
            || store.data().core_contexts_created != 3
            || store.data().core_contexts.len() != 2
        {
            bail!(
                "update did not restart the plugin cleanly: starts={}, stops={}, cleanups={}, contexts={}, live={}",
                store.data().plugin_starts,
                store.data().plugin_stops,
                store.data().plugin_cleanups,
                store.data().core_contexts_created,
                store.data().core_contexts.len()
            );
        }

        let remove_result = store
            .run_concurrent(async |accessor| {
                ops.registration().call_remove(accessor, registration).await
            })
            .await??;
        let remove_operation =
            remove_result.map_err(|error| anyhow::anyhow!("remove failed: {error:?}"))?;
        let remove_wait = store
            .run_concurrent(async |accessor| {
                ops.operation().call_wait(accessor, remove_operation).await
            })
            .await??;
        let remove_wait =
            remove_wait.map_err(|error| anyhow::anyhow!("remove wait failed: {error:?}"))?;
        assert_succeeded("registration remove", remove_wait)?;
        if store.data().plugin_starts != 3
            || store.data().plugin_stops != 2
            || store.data().plugin_cleanups != 2
            || store.data().core_contexts.len() != 1
        {
            bail!(
                "remove did not stop and clean up the plugin: starts={}, stops={}, cleanups={}, live={}",
                store.data().plugin_starts,
                store.data().plugin_stops,
                store.data().plugin_cleanups,
                store.data().core_contexts.len()
            );
        }

        let close_operation = store
            .run_concurrent(async |accessor| ops.runtime().call_close(accessor, runtime).await)
            .await??;
        let close_operation =
            close_operation.map_err(|error| anyhow::anyhow!("runtime close failed: {error:?}"))?;
        let close_id = ops.operation().call_id(&mut store, close_operation).await?;
        let result = store
            .run_concurrent(async |accessor| {
                ops.operation().call_wait(accessor, close_operation).await
            })
            .await??;
        let result = result.map_err(|error| anyhow::anyhow!("wait failed: {error:?}"))?;
        assert_succeeded("runtime close", result.clone())?;
        if store.data().plugin_starts != 3
            || store.data().plugin_stops != 3
            || store.data().plugin_cleanups != 3
            || store.data().core_contexts_created != 3
            || !store.data().core_contexts.is_empty()
            || !store.data().plugin_instances.is_empty()
        {
            bail!(
                "final state is wrong: starts={}, stops={}, cleanups={}, contexts-created={}, live-contexts={}, instances={}",
                store.data().plugin_starts,
                store.data().plugin_stops,
                store.data().plugin_cleanups,
                store.data().core_contexts_created,
                store.data().core_contexts.len(),
                store.data().plugin_instances.len()
            );
        }
        let outcome = ops
            .operation()
            .call_outcome(&mut store, close_operation)
            .await?;
        match outcome {
            Some(OperationResult::Succeeded(_)) => {}
            other => bail!("runtime close outcome is not succeeded: {other:?}"),
        }
        let basic_starts = store.data().plugin_starts;
        let basic_stops = store.data().plugin_stops;
        let basic_cleanups = store.data().plugin_cleanups;
        let basic_contexts = store.data().core_contexts_created;
        let basic_instances = store.data().plugin_instances.len();

        for (name, id) in [
            ("runtime", runtime_id),
            ("root", root_id),
            ("child", child_id),
            ("operation", close_id),
        ] {
            if id == 0 {
                bail!("{name} id is zero");
            }
        }

        let service_runtime = store
            .run_concurrent(async |accessor| ops.call_create_runtime(accessor).await)
            .await??;
        let service_root = ops.runtime().call_root(&mut store, service_runtime).await?;
        let provider_definition_rep =
            ensure_definition(&mut store, &plugin_factories, &provider_metadata).await?;
        let provider_definition = Resource::<HostDefinition>::new_borrow(provider_definition_rep);
        let consumer_definition_rep =
            ensure_definition(&mut store, &plugin_factories, &consumer_metadata).await?;
        let consumer_definition = Resource::<HostDefinition>::new_borrow(consumer_definition_rep);

        let consumer_install = store
            .run_concurrent(async |accessor| {
                ops.scope()
                    .call_install(
                        accessor,
                        service_root,
                        consumer_definition,
                        "{}".to_string(),
                    )
                    .await
            })
            .await??;
        let (consumer_registration, consumer_start_operation) = consumer_install
            .map_err(|error| anyhow::anyhow!("consumer install failed: {error:?}"))?;
        let consumer_start_result = store
            .run_concurrent(async |accessor| {
                ops.operation()
                    .call_wait(accessor, consumer_start_operation)
                    .await
            })
            .await??;
        let consumer_start_result = consumer_start_result
            .map_err(|error| anyhow::anyhow!("consumer install wait failed: {error:?}"))?;
        assert_succeeded("consumer install", consumer_start_result)?;
        let consumer_waiting = ops
            .registration()
            .call_snapshot(&mut store, consumer_registration)
            .await?;
        if !matches!(consumer_waiting.state, State::Waiting)
            || store.data().provider_starts != 0
            || store.data().consumer_starts != 0
        {
            bail!(
                "consumer did not wait for the missing provider: state={:?}, provider-starts={}, consumer-starts={}",
                consumer_waiting.state,
                store.data().provider_starts,
                store.data().consumer_starts
            );
        }

        let provider_install = store
            .run_concurrent(async |accessor| {
                ops.scope()
                    .call_install(
                        accessor,
                        service_root,
                        provider_definition,
                        "{}".to_string(),
                    )
                    .await
            })
            .await??;
        let (provider_registration, provider_start_operation) = provider_install
            .map_err(|error| anyhow::anyhow!("provider install failed: {error:?}"))?;
        let provider_start_result = store
            .run_concurrent(async |accessor| {
                ops.operation()
                    .call_wait(accessor, provider_start_operation)
                    .await
            })
            .await??;
        let provider_start_result = provider_start_result
            .map_err(|error| anyhow::anyhow!("provider start wait failed: {error:?}"))?;
        assert_succeeded("provider start", provider_start_result)?;
        let provider_snapshot = ops
            .registration()
            .call_snapshot(&mut store, provider_registration)
            .await?;
        let consumer_snapshot = ops
            .registration()
            .call_snapshot(&mut store, consumer_registration)
            .await?;
        if store.data().provider_starts != 1
            || store.data().consumer_starts != 1
            || !matches!(provider_snapshot.state, State::Active)
            || !matches!(consumer_snapshot.state, State::Active)
            || store.data().service_acquisitions != 1
            || store.data().service_calls != 1
            || store.data().host_service_contexts_created != 1
            || store.data().host_service_contexts_dropped != 1
            || store.data().host_services_created != 1
            || store.data().host_services_dropped != 1
            || store.data().provider_services_dropped != 1
            || store.data().last_echo_result.as_deref() != Some("{\"from\":\"consumer\"}:hello")
        {
            bail!(
                "consumer did not start after the provider: provider-starts={}, consumer-starts={}, provider-state={:?}, consumer-state={:?}, service-acquisitions={}, service-calls={}, service-contexts={}/{}, services={}/{}, provider-services-dropped={}, last-echo={:?}",
                store.data().provider_starts,
                store.data().consumer_starts,
                provider_snapshot.state,
                consumer_snapshot.state,
                store.data().service_acquisitions,
                store.data().service_calls,
                store.data().host_service_contexts_created,
                store.data().host_service_contexts_dropped,
                store.data().host_services_created,
                store.data().host_services_dropped,
                store.data().provider_services_dropped,
                store.data().last_echo_result
            );
        }

        let provider_update_definition_rep =
            ensure_definition(&mut store, &plugin_factories, &provider_metadata).await?;
        let provider_update_definition =
            Resource::<HostDefinition>::new_borrow(provider_update_definition_rep);
        let provider_update = store
            .run_concurrent(async |accessor| {
                ops.registration()
                    .call_update(
                        accessor,
                        provider_registration,
                        provider_update_definition,
                        "{\"v\":2}".to_string(),
                    )
                    .await
            })
            .await??;
        let provider_update = provider_update
            .map_err(|error| anyhow::anyhow!("provider update failed: {error:?}"))?;
        let provider_update_result = store
            .run_concurrent(async |accessor| {
                ops.operation().call_wait(accessor, provider_update).await
            })
            .await??;
        let provider_update_result = provider_update_result
            .map_err(|error| anyhow::anyhow!("provider update wait failed: {error:?}"))?;
        assert_succeeded("provider update", provider_update_result)?;
        let provider_after = ops
            .registration()
            .call_snapshot(&mut store, provider_registration)
            .await?;
        let consumer_after = ops
            .registration()
            .call_snapshot(&mut store, consumer_registration)
            .await?;
        if store.data().provider_starts != 2
            || store.data().consumer_starts != 2
            || !matches!(provider_after.state, State::Active)
            || !matches!(consumer_after.state, State::Active)
            || store.data().plugin_starts != 7
            || store.data().plugin_stops != 5
            || store.data().plugin_cleanups != 5
            || store.data().core_contexts_created != 7
            || store.data().core_contexts.len() != 2
        {
            bail!(
                "provider update did not restart the consumer: provider-starts={}, consumer-starts={}, provider-state={:?}, consumer-state={:?}, starts={}, stops={}, cleanups={}, contexts={}, live={}",
                store.data().provider_starts,
                store.data().consumer_starts,
                provider_after.state,
                consumer_after.state,
                store.data().plugin_starts,
                store.data().plugin_stops,
                store.data().plugin_cleanups,
                store.data().core_contexts_created,
                store.data().core_contexts.len()
            );
        }

        let service_close = store
            .run_concurrent(async |accessor| {
                ops.runtime().call_close(accessor, service_runtime).await
            })
            .await??;
        let service_close = service_close
            .map_err(|error| anyhow::anyhow!("service runtime close failed: {error:?}"))?;
        let service_close_result = store
            .run_concurrent(async |accessor| {
                ops.operation().call_wait(accessor, service_close).await
            })
            .await??;
        let service_close_result = service_close_result
            .map_err(|error| anyhow::anyhow!("service runtime close wait failed: {error:?}"))?;
        assert_succeeded("service runtime close", service_close_result)?;
        if store.data().provider_starts != 2
            || store.data().consumer_starts != 2
            || store.data().plugin_starts != 7
            || store.data().plugin_stops != 7
            || store.data().plugin_cleanups != 7
            || store.data().core_contexts_created != 7
            || !store.data().core_contexts.is_empty()
        {
            bail!(
                "service lifecycle is incomplete: starts={}, stops={}, cleanups={}, contexts={}, live={}, provider-starts={}, consumer-starts={}",
                store.data().plugin_starts,
                store.data().plugin_stops,
                store.data().plugin_cleanups,
                store.data().core_contexts_created,
                store.data().core_contexts.len(),
                store.data().provider_starts,
                store.data().consumer_starts
            );
        }

        let service_starts = store.data().plugin_starts;
        let service_stops = store.data().plugin_stops;
        let service_cleanups = store.data().plugin_cleanups;
        let service_contexts = store.data().core_contexts_created;
        let service_instances = store.data().plugin_instances.len();
        let service_provider_starts = store.data().provider_starts;
        let service_consumer_starts = store.data().consumer_starts;
        let service_acquisitions = store.data().service_acquisitions;
        let service_calls = store.data().service_calls;
        let service_host_contexts_created = store.data().host_service_contexts_created;
        let service_host_contexts_dropped = store.data().host_service_contexts_dropped;
        let service_host_services_created = store.data().host_services_created;
        let service_host_services_dropped = store.data().host_services_dropped;
        let service_provider_services_dropped = store.data().provider_services_dropped;

        let failure_runtime = store
            .run_concurrent(async |accessor| ops.call_create_runtime(accessor).await)
            .await??;
        let failure_root = ops.runtime().call_root(&mut store, failure_runtime).await?;
        let failure_definition_rep =
            ensure_definition(&mut store, &plugin_factories, &plugin_metadata).await?;
        let failure_definition = Resource::<HostDefinition>::new_borrow(failure_definition_rep);
        let failure_install = store
            .run_concurrent(async |accessor| {
                ops.scope()
                    .call_install(
                        accessor,
                        failure_root,
                        failure_definition,
                        "fail-stop".to_string(),
                    )
                    .await
            })
            .await??;
        let (failure_registration, failure_start) = failure_install
            .map_err(|error| anyhow::anyhow!("failure install failed: {error:?}"))?;
        let failure_start_result = store
            .run_concurrent(async |accessor| {
                ops.operation().call_wait(accessor, failure_start).await
            })
            .await??;
        let failure_start_result = failure_start_result
            .map_err(|error| anyhow::anyhow!("failure install wait failed: {error:?}"))?;
        assert_succeeded("failure registration start", failure_start_result)?;
        if store.data().plugin_starts != 8 || store.data().core_contexts.len() != 1 {
            bail!(
                "failure registration did not start: starts={}, live-contexts={}",
                store.data().plugin_starts,
                store.data().core_contexts.len()
            );
        }

        let remove_failure = store
            .run_concurrent(async |accessor| {
                ops.registration()
                    .call_remove(accessor, failure_registration)
                    .await
            })
            .await??;
        let remove_failure =
            remove_failure.map_err(|error| anyhow::anyhow!("failure remove failed: {error:?}"))?;
        let remove_failure_result = store
            .run_concurrent(async |accessor| {
                ops.operation().call_wait(accessor, remove_failure).await
            })
            .await??;
        let remove_failure_result = remove_failure_result
            .map_err(|error| anyhow::anyhow!("failure remove wait failed: {error:?}"))?;
        let failures = match remove_failure_result {
            OperationResult::Failed((_, failures)) => failures,
            other => bail!("a stop failure was not reported: {other:?}"),
        };
        if failures.is_empty()
            || !failures
                .iter()
                .any(|failure| matches!(failure.phase, Phase::Stop))
        {
            bail!("the failed operation did not report a stop failure: {failures:?}");
        }
        let failed_snapshot = ops
            .registration()
            .call_snapshot(&mut store, failure_registration)
            .await?;
        if !matches!(failed_snapshot.state, State::Failed)
            || store.data().plugin_starts != 8
            || store.data().plugin_stops != 7
            || store.data().plugin_cleanups != 7
            || store.data().core_contexts.len() != 1
        {
            bail!(
                "failed stop changed the wrong state: state={:?}, starts={}, stops={}, cleanups={}, live-contexts={}",
                failed_snapshot.state,
                store.data().plugin_starts,
                store.data().plugin_stops,
                store.data().plugin_cleanups,
                store.data().core_contexts.len()
            );
        }

        let retry_result = store
            .run_concurrent(async |accessor| {
                ops.registration()
                    .call_retry_stop(accessor, failure_registration)
                    .await
            })
            .await??;
        let retry_operation =
            retry_result.map_err(|error| anyhow::anyhow!("retry_stop failed: {error:?}"))?;
        let retry_result = store
            .run_concurrent(async |accessor| {
                ops.operation().call_wait(accessor, retry_operation).await
            })
            .await??;
        let retry_result =
            retry_result.map_err(|error| anyhow::anyhow!("retry_stop wait failed: {error:?}"))?;
        assert_succeeded("retry stop", retry_result)?;
        let retried_snapshot = ops
            .registration()
            .call_snapshot(&mut store, failure_registration)
            .await?;
        if !matches!(retried_snapshot.state, State::Removed)
            || store.data().plugin_starts != 8
            || store.data().plugin_stops != 8
            || store.data().plugin_cleanups != 8
            || !store.data().core_contexts.is_empty()
        {
            bail!(
                "retry_stop did not resume the stop: state={:?}, starts={}, stops={}, cleanups={}, live-contexts={}",
                retried_snapshot.state,
                store.data().plugin_starts,
                store.data().plugin_stops,
                store.data().plugin_cleanups,
                store.data().core_contexts.len()
            );
        }

        let failure_close = store
            .run_concurrent(async |accessor| {
                ops.runtime().call_close(accessor, failure_runtime).await
            })
            .await??;
        let failure_close = failure_close
            .map_err(|error| anyhow::anyhow!("failure runtime close failed: {error:?}"))?;
        let failure_close_result = store
            .run_concurrent(async |accessor| {
                ops.operation().call_wait(accessor, failure_close).await
            })
            .await??;
        let failure_close_result = failure_close_result
            .map_err(|error| anyhow::anyhow!("failure runtime close wait failed: {error:?}"))?;
        assert_succeeded("failure runtime close", failure_close_result)?;
        let failure_starts = store.data().plugin_starts;
        let failure_stops = store.data().plugin_stops;
        let failure_cleanups = store.data().plugin_cleanups;
        let failure_contexts = store.data().core_contexts_created;
        let failure_instances = store.data().plugin_instances.len();

        let cleanup_runtime = store
            .run_concurrent(async |accessor| ops.call_create_runtime(accessor).await)
            .await??;
        let cleanup_root = ops.runtime().call_root(&mut store, cleanup_runtime).await?;
        let cleanup_definition_rep =
            ensure_definition(&mut store, &plugin_factories, &plugin_metadata).await?;
        let cleanup_definition = Resource::<HostDefinition>::new_borrow(cleanup_definition_rep);
        let cleanup_install = store
            .run_concurrent(async |accessor| {
                ops.scope()
                    .call_install(
                        accessor,
                        cleanup_root,
                        cleanup_definition,
                        "cleanup-fail".to_string(),
                    )
                    .await
            })
            .await??;
        let (cleanup_registration, cleanup_start) = cleanup_install
            .map_err(|error| anyhow::anyhow!("cleanup install failed: {error:?}"))?;
        let cleanup_start_result = store
            .run_concurrent(async |accessor| {
                ops.operation().call_wait(accessor, cleanup_start).await
            })
            .await??;
        let cleanup_start_result = cleanup_start_result
            .map_err(|error| anyhow::anyhow!("cleanup install wait failed: {error:?}"))?;
        assert_succeeded("cleanup registration start", cleanup_start_result)?;
        if store.data().plugin_starts != 9 || store.data().core_contexts.len() != 1 {
            bail!(
                "cleanup failure registration did not start: starts={}, live-contexts={}",
                store.data().plugin_starts,
                store.data().core_contexts.len()
            );
        }

        let cleanup_remove = store
            .run_concurrent(async |accessor| {
                ops.registration()
                    .call_remove(accessor, cleanup_registration)
                    .await
            })
            .await??;
        let cleanup_remove =
            cleanup_remove.map_err(|error| anyhow::anyhow!("cleanup remove failed: {error:?}"))?;
        let cleanup_remove_result = store
            .run_concurrent(async |accessor| {
                ops.operation().call_wait(accessor, cleanup_remove).await
            })
            .await??;
        let cleanup_remove_result = cleanup_remove_result
            .map_err(|error| anyhow::anyhow!("cleanup remove wait failed: {error:?}"))?;
        let failures = match cleanup_remove_result {
            OperationResult::Failed((_, failures)) => failures,
            other => bail!("a cleanup failure was not reported: {other:?}"),
        };
        if failures.is_empty()
            || !failures
                .iter()
                .any(|failure| matches!(failure.phase, Phase::Stop))
        {
            bail!("the failed operation did not report a stop failure: {failures:?}");
        }
        let cleanup_failed_snapshot = ops
            .registration()
            .call_snapshot(&mut store, cleanup_registration)
            .await?;
        if !matches!(cleanup_failed_snapshot.state, State::Failed)
            || store.data().plugin_stops != 9
            || store.data().plugin_cleanups != 8
            || store.data().core_contexts.len() != 1
        {
            bail!(
                "failed cleanup changed the wrong state: state={:?}, stops={}, cleanups={}, live-contexts={}",
                cleanup_failed_snapshot.state,
                store.data().plugin_stops,
                store.data().plugin_cleanups,
                store.data().core_contexts.len()
            );
        }

        let cleanup_retry = store
            .run_concurrent(async |accessor| {
                ops.registration()
                    .call_retry_stop(accessor, cleanup_registration)
                    .await
            })
            .await??;
        let cleanup_retry =
            cleanup_retry.map_err(|error| anyhow::anyhow!("cleanup retry failed: {error:?}"))?;
        let cleanup_retry_result = store
            .run_concurrent(async |accessor| {
                ops.operation().call_wait(accessor, cleanup_retry).await
            })
            .await??;
        let cleanup_retry_result = cleanup_retry_result
            .map_err(|error| anyhow::anyhow!("cleanup retry wait failed: {error:?}"))?;
        assert_succeeded("cleanup retry", cleanup_retry_result)?;
        let cleanup_retried_snapshot = ops
            .registration()
            .call_snapshot(&mut store, cleanup_registration)
            .await?;
        if !matches!(cleanup_retried_snapshot.state, State::Removed)
            || store.data().plugin_starts != 9
            || store.data().plugin_stops != 9
            || store.data().plugin_cleanups != 9
            || !store.data().core_contexts.is_empty()
        {
            bail!(
                "cleanup retry did not resume only cleanup: state={:?}, starts={}, stops={}, cleanups={}, live-contexts={}",
                cleanup_retried_snapshot.state,
                store.data().plugin_starts,
                store.data().plugin_stops,
                store.data().plugin_cleanups,
                store.data().core_contexts.len()
            );
        }
        let cleanup_close = store
            .run_concurrent(async |accessor| {
                ops.runtime().call_close(accessor, cleanup_runtime).await
            })
            .await??;
        let cleanup_close = cleanup_close
            .map_err(|error| anyhow::anyhow!("cleanup runtime close failed: {error:?}"))?;
        let cleanup_close_result = store
            .run_concurrent(async |accessor| {
                ops.operation().call_wait(accessor, cleanup_close).await
            })
            .await??;
        let cleanup_close_result = cleanup_close_result
            .map_err(|error| anyhow::anyhow!("cleanup runtime close wait failed: {error:?}"))?;
        assert_succeeded("cleanup runtime close", cleanup_close_result)?;
        let cleanup_starts = store.data().plugin_starts;
        let cleanup_stops = store.data().plugin_stops;
        let cleanup_cleanups = store.data().plugin_cleanups;
        let cleanup_contexts = store.data().core_contexts_created;
        let cleanup_instances = store.data().plugin_instances.len();

        if store.data().definitions.contains_key(&plugin_identity)
            || store.data().plugin_pools.contains_key(&plugin_identity)
            || store
                .data()
                .plugin_instances
                .values()
                .any(|plugin| plugin.identity == plugin_identity)
            || store.data().released_definitions == 0
        {
            bail!(
                "the basic definition was not released before reuse: definitions={}, pools={}, instances={}, released-definitions={}",
                store.data().definitions.len(),
                store.data().plugin_pools.len(),
                store.data().plugin_instances.len(),
                store.data().released_definitions
            );
        }

        let loader_runtime = store
            .run_concurrent(async |accessor| ops.call_create_runtime(accessor).await)
            .await??;
        let loader_root = ops.runtime().call_root(&mut store, loader_runtime).await?;
        let loader = ops
            .call_create_loader(&mut store, loader_root)
            .await?
            .map_err(|error| anyhow::anyhow!("create loader failed: {error:?}"))?;
        let loader_definition_rep =
            ensure_definition(&mut store, &plugin_factories, &plugin_metadata).await?;
        let borrow_loader_definition =
            || Resource::<HostDefinition>::new_borrow(loader_definition_rep);
        let loader_entries = || {
            vec![
                LoaderEntry {
                    id: "first".to_string(),
                    definition: borrow_loader_definition(),
                    config: "{}".to_string(),
                    enabled: true,
                },
                LoaderEntry {
                    id: "second".to_string(),
                    definition: borrow_loader_definition(),
                    config: "{\"b\":1}".to_string(),
                    enabled: true,
                },
            ]
        };
        let loader_result = store
            .run_concurrent(async |accessor| {
                ops.loader()
                    .call_reconcile(accessor, loader, loader_entries())
                    .await
            })
            .await??;
        loader_result.map_err(|error| anyhow::anyhow!("loader reconcile failed: {error:?}"))?;
        if store.data().plugin_starts != 11
            || store.data().plugin_stops != 9
            || store.data().plugin_cleanups != 9
            || store.data().core_contexts_created != 11
            || store.data().plugin_instances.len() != 2
        {
            bail!(
                "loader did not start two registrations: starts={}, stops={}, cleanups={}, contexts-created={}, instances={}",
                store.data().plugin_starts,
                store.data().plugin_stops,
                store.data().plugin_cleanups,
                store.data().core_contexts_created,
                store.data().plugin_instances.len()
            );
        }
        let first_snapshots = ops.loader().call_snapshots(&mut store, loader).await?;
        if first_snapshots.len() != 2
            || first_snapshots[0].id != "first"
            || first_snapshots[1].id != "second"
            || !first_snapshots[0].enabled
            || !first_snapshots[1].enabled
            || !matches!(
                first_snapshots[0]
                    .instance
                    .as_ref()
                    .map(|snapshot| &snapshot.state),
                Some(State::Active)
            )
            || !matches!(
                first_snapshots[1]
                    .instance
                    .as_ref()
                    .map(|snapshot| &snapshot.state),
                Some(State::Active)
            )
        {
            bail!("loader snapshots after first apply are wrong: {first_snapshots:?}");
        }

        let updated_entries = vec![
            LoaderEntry {
                id: "first".to_string(),
                definition: borrow_loader_definition(),
                config: "{\"n\":2}".to_string(),
                enabled: true,
            },
            LoaderEntry {
                id: "second".to_string(),
                definition: borrow_loader_definition(),
                config: "{\"b\":1}".to_string(),
                enabled: true,
            },
        ];
        let updated_result = store
            .run_concurrent(async |accessor| {
                ops.loader()
                    .call_reconcile(accessor, loader, updated_entries)
                    .await
            })
            .await??;
        updated_result
            .map_err(|error| anyhow::anyhow!("loader update reconcile failed: {error:?}"))?;
        if store.data().plugin_starts != 12
            || store.data().plugin_stops != 10
            || store.data().plugin_cleanups != 10
            || store.data().core_contexts_created != 12
            || store.data().plugin_instances.len() != 2
        {
            bail!(
                "loader config change did not replace one registration: starts={}, stops={}, cleanups={}, contexts-created={}, instances={}",
                store.data().plugin_starts,
                store.data().plugin_stops,
                store.data().plugin_cleanups,
                store.data().core_contexts_created,
                store.data().plugin_instances.len()
            );
        }

        let duplicate_entries = vec![
            LoaderEntry {
                id: "duplicate".to_string(),
                definition: borrow_loader_definition(),
                config: "{}".to_string(),
                enabled: true,
            },
            LoaderEntry {
                id: "duplicate".to_string(),
                definition: borrow_loader_definition(),
                config: "{}".to_string(),
                enabled: true,
            },
        ];
        let duplicate_result = store
            .run_concurrent(async |accessor| {
                ops.loader()
                    .call_reconcile(accessor, loader, duplicate_entries)
                    .await
            })
            .await??;
        match duplicate_result {
            Ok(()) => bail!("loader accepted duplicate declaration ids"),
            Err(error) if error.kind == "invalid-entry" => {}
            Err(error) => bail!("loader returned the wrong duplicate-id error: {error:?}"),
        }

        let invalid_entries = vec![LoaderEntry {
            id: "first".to_string(),
            definition: borrow_loader_definition(),
            config: "bad".to_string(),
            enabled: true,
        }];
        let invalid_result = store
            .run_concurrent(async |accessor| {
                ops.loader()
                    .call_reconcile(accessor, loader, invalid_entries)
                    .await
            })
            .await??;
        match invalid_result {
            Ok(()) => bail!("loader accepted an invalid configuration"),
            Err(error) if error.kind == "invalid-config" => {}
            Err(error) => bail!("loader returned the wrong validation error: {error:?}"),
        }
        let unchanged_snapshots = ops.loader().call_snapshots(&mut store, loader).await?;
        if unchanged_snapshots.len() != 2
            || store.data().plugin_starts != 12
            || store.data().plugin_stops != 10
            || store.data().plugin_cleanups != 10
        {
            bail!(
                "loader validation failure changed the declaration: starts={}, stops={}, cleanups={}, snapshots={unchanged_snapshots:?}",
                store.data().plugin_starts,
                store.data().plugin_stops,
                store.data().plugin_cleanups
            );
        }

        let loader_close = store
            .run_concurrent(async |accessor| ops.loader().call_close(accessor, loader).await)
            .await??;
        loader_close.map_err(|error| anyhow::anyhow!("loader close failed: {error:?}"))?;
        if store.data().plugin_starts != 12
            || store.data().plugin_stops != 12
            || store.data().plugin_cleanups != 12
            || store.data().core_contexts_created != 12
            || !store.data().plugin_instances.is_empty()
        {
            bail!(
                "loader close did not remove both registrations: starts={}, stops={}, cleanups={}, contexts-created={}, instances={}",
                store.data().plugin_starts,
                store.data().plugin_stops,
                store.data().plugin_cleanups,
                store.data().core_contexts_created,
                store.data().plugin_instances.len()
            );
        }
        let closed_snapshots = ops.loader().call_snapshots(&mut store, loader).await?;
        if !closed_snapshots.is_empty() {
            bail!("loader kept snapshots after close: {closed_snapshots:?}");
        }
        let loader_runtime_close = store
            .run_concurrent(async |accessor| {
                ops.runtime().call_close(accessor, loader_runtime).await
            })
            .await??;
        let loader_runtime_close = loader_runtime_close
            .map_err(|error| anyhow::anyhow!("loader runtime close failed: {error:?}"))?;
        let loader_runtime_result = store
            .run_concurrent(async |accessor| {
                ops.operation()
                    .call_wait(accessor, loader_runtime_close)
                    .await
            })
            .await??;
        let loader_runtime_result = loader_runtime_result
            .map_err(|error| anyhow::anyhow!("loader runtime close wait failed: {error:?}"))?;
        assert_succeeded("loader runtime close", loader_runtime_result)?;
        let loader_starts = store.data().plugin_starts;
        let loader_stops = store.data().plugin_stops;
        let loader_cleanups = store.data().plugin_cleanups;
        let loader_contexts = store.data().core_contexts_created;
        let loader_instances = store.data().plugin_instances.len();

        let minimal_runtime = store
            .run_concurrent(async |accessor| ops.call_create_runtime(accessor).await)
            .await??;
        let minimal_root = ops.runtime().call_root(&mut store, minimal_runtime).await?;
        let minimal_definition_rep =
            ensure_definition(&mut store, &plugin_factories, &minimal_metadata).await?;
        let minimal_definition = Resource::<HostDefinition>::new_borrow(minimal_definition_rep);
        let minimal_install_result = store
            .run_concurrent(async |accessor| {
                ops.scope()
                    .call_install(accessor, minimal_root, minimal_definition, "{}".to_string())
                    .await
            })
            .await??;
        let (minimal_registration, minimal_install_operation) = minimal_install_result
            .map_err(|error| anyhow::anyhow!("minimal plugin install failed: {error:?}"))?;
        let minimal_install_result = store
            .run_concurrent(async |accessor| {
                ops.operation()
                    .call_wait(accessor, minimal_install_operation)
                    .await
            })
            .await??;
        let minimal_install_result = minimal_install_result
            .map_err(|error| anyhow::anyhow!("minimal plugin start wait failed: {error:?}"))?;
        assert_succeeded("minimal plugin start", minimal_install_result)?;
        let minimal_snapshot = ops
            .registration()
            .call_snapshot(&mut store, minimal_registration)
            .await?;
        if !matches!(minimal_snapshot.state, State::Active) {
            bail!("minimal plugin did not become active: {minimal_snapshot:?}");
        }
        let minimal_remove_result = store
            .run_concurrent(async |accessor| {
                ops.registration()
                    .call_remove(accessor, minimal_registration)
                    .await
            })
            .await??;
        let minimal_remove_operation = minimal_remove_result
            .map_err(|error| anyhow::anyhow!("minimal plugin remove failed: {error:?}"))?;
        let minimal_remove_result = store
            .run_concurrent(async |accessor| {
                ops.operation()
                    .call_wait(accessor, minimal_remove_operation)
                    .await
            })
            .await??;
        let minimal_remove_result = minimal_remove_result
            .map_err(|error| anyhow::anyhow!("minimal plugin stop wait failed: {error:?}"))?;
        assert_succeeded("minimal plugin stop", minimal_remove_result)?;
        let minimal_removed_snapshot = ops
            .registration()
            .call_snapshot(&mut store, minimal_registration)
            .await?;
        if !matches!(minimal_removed_snapshot.state, State::Removed)
            || store.data().plugin_starts != 13
            || store.data().plugin_stops != 13
            || store.data().plugin_cleanups != 13
            || store.data().core_contexts_created != 13
            || !store.data().core_contexts.is_empty()
            || !store.data().plugin_instances.is_empty()
        {
            bail!(
                "minimal plugin lifecycle is wrong: state={:?}, starts={}, stops={}, cleanups={}, contexts-created={}, live-contexts={}, instances={}",
                minimal_removed_snapshot.state,
                store.data().plugin_starts,
                store.data().plugin_stops,
                store.data().plugin_cleanups,
                store.data().core_contexts_created,
                store.data().core_contexts.len(),
                store.data().plugin_instances.len()
            );
        }
        let minimal_runtime_close = store
            .run_concurrent(async |accessor| {
                ops.runtime().call_close(accessor, minimal_runtime).await
            })
            .await??;
        let minimal_runtime_close = minimal_runtime_close
            .map_err(|error| anyhow::anyhow!("minimal runtime close failed: {error:?}"))?;
        let minimal_runtime_result = store
            .run_concurrent(async |accessor| {
                ops.operation()
                    .call_wait(accessor, minimal_runtime_close)
                    .await
            })
            .await??;
        let minimal_runtime_result = minimal_runtime_result
            .map_err(|error| anyhow::anyhow!("minimal runtime close wait failed: {error:?}"))?;
        assert_succeeded("minimal runtime close", minimal_runtime_result)?;
        let minimal_starts = store.data().plugin_starts;
        let minimal_stops = store.data().plugin_stops;
        let minimal_cleanups = store.data().plugin_cleanups;
        let minimal_contexts = store.data().core_contexts_created;
        let minimal_instances = store.data().plugin_instances.len();

        let no_start_runtime = store
            .run_concurrent(async |accessor| ops.call_create_runtime(accessor).await)
            .await??;
        let no_start_root = ops
            .runtime()
            .call_root(&mut store, no_start_runtime)
            .await?;
        let no_start_definition_rep =
            ensure_definition(&mut store, &plugin_factories, &no_start_metadata).await?;
        let no_start_definition = Resource::<HostDefinition>::new_borrow(no_start_definition_rep);
        let no_start_install_result = store
            .run_concurrent(async |accessor| {
                ops.scope()
                    .call_install(
                        accessor,
                        no_start_root,
                        no_start_definition,
                        "{}".to_string(),
                    )
                    .await
            })
            .await??;
        let (no_start_registration, no_start_install_operation) = no_start_install_result
            .map_err(|error| anyhow::anyhow!("no-start plugin install failed: {error:?}"))?;
        let no_start_install_result = store
            .run_concurrent(async |accessor| {
                ops.operation()
                    .call_wait(accessor, no_start_install_operation)
                    .await
            })
            .await??;
        let no_start_install_result = no_start_install_result
            .map_err(|error| anyhow::anyhow!("no-start plugin start wait failed: {error:?}"))?;
        assert_succeeded("no-start plugin start", no_start_install_result)?;
        let no_start_snapshot = ops
            .registration()
            .call_snapshot(&mut store, no_start_registration)
            .await?;
        if !matches!(no_start_snapshot.state, State::Active) {
            bail!("no-start plugin did not become active: {no_start_snapshot:?}");
        }
        let no_start_remove_result = store
            .run_concurrent(async |accessor| {
                ops.registration()
                    .call_remove(accessor, no_start_registration)
                    .await
            })
            .await??;
        let no_start_remove_operation = no_start_remove_result
            .map_err(|error| anyhow::anyhow!("no-start plugin remove failed: {error:?}"))?;
        let no_start_remove_result = store
            .run_concurrent(async |accessor| {
                ops.operation()
                    .call_wait(accessor, no_start_remove_operation)
                    .await
            })
            .await??;
        let no_start_remove_result = no_start_remove_result
            .map_err(|error| anyhow::anyhow!("no-start plugin stop wait failed: {error:?}"))?;
        assert_succeeded("no-start plugin stop", no_start_remove_result)?;
        let no_start_removed_snapshot = ops
            .registration()
            .call_snapshot(&mut store, no_start_registration)
            .await?;
        if !matches!(no_start_removed_snapshot.state, State::Removed)
            || store.data().plugin_starts != 14
            || store.data().plugin_stops != 14
            || store.data().plugin_cleanups != 14
            || store.data().core_contexts_created != 14
            || !store.data().core_contexts.is_empty()
            || !store.data().plugin_instances.is_empty()
        {
            bail!(
                "no-start plugin lifecycle is wrong: state={:?}, starts={}, stops={}, cleanups={}, contexts-created={}, live-contexts={}, instances={}",
                no_start_removed_snapshot.state,
                store.data().plugin_starts,
                store.data().plugin_stops,
                store.data().plugin_cleanups,
                store.data().core_contexts_created,
                store.data().core_contexts.len(),
                store.data().plugin_instances.len()
            );
        }
        let no_start_runtime_close = store
            .run_concurrent(async |accessor| {
                ops.runtime().call_close(accessor, no_start_runtime).await
            })
            .await??;
        let no_start_runtime_close = no_start_runtime_close
            .map_err(|error| anyhow::anyhow!("no-start runtime close failed: {error:?}"))?;
        let no_start_runtime_result = store
            .run_concurrent(async |accessor| {
                ops.operation()
                    .call_wait(accessor, no_start_runtime_close)
                    .await
            })
            .await??;
        let no_start_runtime_result = no_start_runtime_result
            .map_err(|error| anyhow::anyhow!("no-start runtime close wait failed: {error:?}"))?;
        assert_succeeded("no-start runtime close", no_start_runtime_result)?;
        let no_start_starts = store.data().plugin_starts;
        let no_start_stops = store.data().plugin_stops;
        let no_start_cleanups = store.data().plugin_cleanups;
        let no_start_contexts = store.data().core_contexts_created;
        let no_start_instances = store.data().plugin_instances.len();

        let event_runtime = store
            .run_concurrent(async |accessor| ops.call_create_runtime(accessor).await)
            .await??;
        let event_root = ops.runtime().call_root(&mut store, event_runtime).await?;
        let receiver_definition_rep =
            ensure_definition(&mut store, &plugin_factories, &receiver_metadata).await?;
        let sender_definition_rep =
            ensure_definition(&mut store, &plugin_factories, &sender_metadata).await?;
        let mut receiver_registrations = Vec::new();
        let mut receiver_activations = Vec::new();
        for config in ["low", "high", "low"] {
            let install_result = store
                .run_concurrent(async |accessor| {
                    ops.scope()
                        .call_install(
                            accessor,
                            event_root,
                            Resource::<HostDefinition>::new_borrow(receiver_definition_rep),
                            config.to_string(),
                        )
                        .await
                })
                .await??;
            let (registration, install_operation) = install_result
                .map_err(|error| anyhow::anyhow!("event receiver install failed: {error:?}"))?;
            let install_result = store
                .run_concurrent(async |accessor| {
                    ops.operation().call_wait(accessor, install_operation).await
                })
                .await??;
            let install_result = install_result
                .map_err(|error| anyhow::anyhow!("event receiver start wait failed: {error:?}"))?;
            assert_succeeded("event receiver start", install_result)?;
            let snapshot = ops
                .registration()
                .call_snapshot(&mut store, registration)
                .await?;
            let activation = snapshot
                .activation
                .ok_or_else(|| anyhow::anyhow!("event receiver has no activation: {snapshot:?}"))?;
            receiver_registrations.push(registration);
            receiver_activations.push(activation);
        }
        store.data_mut().event_dispatches.clear();
        let sender_install_result = store
            .run_concurrent(async |accessor| {
                ops.scope()
                    .call_install(
                        accessor,
                        event_root,
                        Resource::<HostDefinition>::new_borrow(sender_definition_rep),
                        "{}".to_string(),
                    )
                    .await
            })
            .await??;
        let (sender_registration, sender_install_operation) = sender_install_result
            .map_err(|error| anyhow::anyhow!("event sender install failed: {error:?}"))?;
        let sender_install_result = store
            .run_concurrent(async |accessor| {
                ops.operation()
                    .call_wait(accessor, sender_install_operation)
                    .await
            })
            .await??;
        let sender_install_result = sender_install_result
            .map_err(|error| anyhow::anyhow!("event sender start wait failed: {error:?}"))?;
        assert_succeeded("event sender start", sender_install_result)?;
        let event_dispatches = store.data().event_dispatches.clone();
        let expected_activations = vec![
            receiver_activations[1],
            receiver_activations[0],
            receiver_activations[2],
        ];
        if event_dispatches.len() != 3
            || event_dispatches
                .iter()
                .map(|entry| entry.0)
                .collect::<Vec<_>>()
                != expected_activations
            || event_dispatches.iter().any(|entry| entry.1 != "tick")
            || event_dispatches
                .iter()
                .any(|entry| Some(entry.2) != event_dispatches.first().map(|entry| entry.2))
        {
            bail!(
                "event dispatch is wrong: dispatches={event_dispatches:?}, receiver-activations={receiver_activations:?}"
            );
        }
        let keep_install_result = store
            .run_concurrent(async |accessor| {
                ops.scope()
                    .call_install(
                        accessor,
                        event_root,
                        Resource::<HostDefinition>::new_borrow(receiver_definition_rep),
                        "leave".to_string(),
                    )
                    .await
            })
            .await??;
        let (keep_registration, keep_install_operation) = keep_install_result
            .map_err(|error| anyhow::anyhow!("event keep receiver install failed: {error:?}"))?;
        let keep_install_result = store
            .run_concurrent(async |accessor| {
                ops.operation()
                    .call_wait(accessor, keep_install_operation)
                    .await
            })
            .await??;
        let keep_install_result = keep_install_result
            .map_err(|error| anyhow::anyhow!("event keep receiver start wait failed: {error:?}"))?;
        assert_succeeded("event keep receiver start", keep_install_result)?;
        let keep_remove_result = store
            .run_concurrent(async |accessor| {
                ops.registration()
                    .call_remove(accessor, keep_registration)
                    .await
            })
            .await??;
        let keep_remove_operation = keep_remove_result
            .map_err(|error| anyhow::anyhow!("event keep receiver remove failed: {error:?}"))?;
        let keep_remove_result = store
            .run_concurrent(async |accessor| {
                ops.operation()
                    .call_wait(accessor, keep_remove_operation)
                    .await
            })
            .await??;
        let keep_remove_result = keep_remove_result
            .map_err(|error| anyhow::anyhow!("event keep receiver stop wait failed: {error:?}"))?;
        assert_succeeded("event keep receiver stop", keep_remove_result)?;
        receiver_registrations.push(keep_registration);
        let isolated_scope = ops
            .scope()
            .call_isolate_events(&mut store, event_root)
            .await?
            .map_err(|error| anyhow::anyhow!("event scope isolation failed: {error:?}"))?;
        let isolated_receiver_install_result = store
            .run_concurrent(async |accessor| {
                ops.scope()
                    .call_install(
                        accessor,
                        isolated_scope,
                        Resource::<HostDefinition>::new_borrow(receiver_definition_rep),
                        "leave".to_string(),
                    )
                    .await
            })
            .await??;
        let (isolated_receiver_registration, isolated_receiver_start_operation) =
            isolated_receiver_install_result
                .map_err(|error| anyhow::anyhow!("isolated receiver install failed: {error:?}"))?;
        let isolated_receiver_install_result = store
            .run_concurrent(async |accessor| {
                ops.operation()
                    .call_wait(accessor, isolated_receiver_start_operation)
                    .await
            })
            .await??;
        let isolated_receiver_install_result = isolated_receiver_install_result
            .map_err(|error| anyhow::anyhow!("isolated receiver start wait failed: {error:?}"))?;
        assert_succeeded("isolated receiver start", isolated_receiver_install_result)?;
        let isolated_receiver_snapshot = ops
            .registration()
            .call_snapshot(&mut store, isolated_receiver_registration)
            .await?;
        let isolated_receiver_activation = isolated_receiver_snapshot
            .activation
            .ok_or_else(|| anyhow::anyhow!("isolated receiver has no activation"))?;
        let second_sender_install_result = store
            .run_concurrent(async |accessor| {
                ops.scope()
                    .call_install(
                        accessor,
                        event_root,
                        Resource::<HostDefinition>::new_borrow(sender_definition_rep),
                        "{}".to_string(),
                    )
                    .await
            })
            .await??;
        let (second_sender_registration, second_sender_install_operation) =
            second_sender_install_result.map_err(|error| {
                anyhow::anyhow!("second event sender install failed: {error:?}")
            })?;
        let second_sender_install_result = store
            .run_concurrent(async |accessor| {
                ops.operation()
                    .call_wait(accessor, second_sender_install_operation)
                    .await
            })
            .await??;
        let second_sender_install_result = second_sender_install_result
            .map_err(|error| anyhow::anyhow!("second event sender start wait failed: {error:?}"))?;
        assert_succeeded("second event sender start", second_sender_install_result)?;
        if store.data().event_dispatches.len() != 3 {
            bail!(
                "stopped event subscription was still dispatched: {:?}",
                store.data().event_dispatches
            );
        }
        store.data_mut().event_dispatches.clear();
        let isolated_sender_install_result = store
            .run_concurrent(async |accessor| {
                ops.scope()
                    .call_install(
                        accessor,
                        isolated_scope,
                        Resource::<HostDefinition>::new_borrow(sender_definition_rep),
                        "{}".to_string(),
                    )
                    .await
            })
            .await??;
        let (isolated_sender_registration, isolated_sender_install_operation) =
            isolated_sender_install_result
                .map_err(|error| anyhow::anyhow!("isolated sender install failed: {error:?}"))?;
        let isolated_sender_install_result = store
            .run_concurrent(async |accessor| {
                ops.operation()
                    .call_wait(accessor, isolated_sender_install_operation)
                    .await
            })
            .await??;
        let isolated_sender_install_result = isolated_sender_install_result
            .map_err(|error| anyhow::anyhow!("isolated sender start wait failed: {error:?}"))?;
        assert_succeeded("isolated sender start", isolated_sender_install_result)?;
        let isolated_event_dispatches = store.data().event_dispatches.clone();
        if isolated_event_dispatches.len() != 2
            || isolated_event_dispatches
                .iter()
                .any(|entry| entry.0 != isolated_receiver_activation || entry.1 != "tick")
            || isolated_event_dispatches[0].2 == isolated_event_dispatches[1].2
        {
            bail!(
                "isolated event scope dispatch is wrong: dispatches={isolated_event_dispatches:?}, receiver={isolated_receiver_activation}"
            );
        }
        store.data_mut().event_dispatches.clear();
        store.data_mut().decision_results.clear();
        let mut bail_receiver_registrations = Vec::new();
        let mut bail_receiver_activations = Vec::new();
        for config in ["bail-low", "bail-high"] {
            let install_result = store
                .run_concurrent(async |accessor| {
                    ops.scope()
                        .call_install(
                            accessor,
                            event_root,
                            Resource::<HostDefinition>::new_borrow(receiver_definition_rep),
                            config.to_string(),
                        )
                        .await
                })
                .await??;
            let (registration, install_operation) = install_result
                .map_err(|error| anyhow::anyhow!("bail receiver install failed: {error:?}"))?;
            let install_result = store
                .run_concurrent(async |accessor| {
                    ops.operation().call_wait(accessor, install_operation).await
                })
                .await??;
            let install_result = install_result
                .map_err(|error| anyhow::anyhow!("bail receiver start wait failed: {error:?}"))?;
            assert_succeeded("bail receiver start", install_result)?;
            let snapshot = ops
                .registration()
                .call_snapshot(&mut store, registration)
                .await?;
            let activation = snapshot
                .activation
                .ok_or_else(|| anyhow::anyhow!("bail receiver has no activation: {snapshot:?}"))?;
            bail_receiver_registrations.push(registration);
            bail_receiver_activations.push(activation);
        }
        let bail_sender_install_result = store
            .run_concurrent(async |accessor| {
                ops.scope()
                    .call_install(
                        accessor,
                        event_root,
                        Resource::<HostDefinition>::new_borrow(sender_definition_rep),
                        "bail".to_string(),
                    )
                    .await
            })
            .await??;
        let (bail_sender_registration, bail_sender_install_operation) = bail_sender_install_result
            .map_err(|error| anyhow::anyhow!("bail sender install failed: {error:?}"))?;
        let bail_sender_install_result = store
            .run_concurrent(async |accessor| {
                ops.operation()
                    .call_wait(accessor, bail_sender_install_operation)
                    .await
            })
            .await??;
        let bail_sender_install_result = bail_sender_install_result
            .map_err(|error| anyhow::anyhow!("bail sender start wait failed: {error:?}"))?;
        assert_succeeded("bail sender start", bail_sender_install_result)?;
        let bail_dispatches = store.data().event_dispatches.clone();
        let decision_results = store.data().decision_results.clone();
        if decision_results != vec![Some(42), Some(7)] {
            bail!("bail decisions are wrong: {decision_results:?}");
        }
        if bail_dispatches.len() != 3
            || bail_dispatches[0].0 != bail_receiver_activations[0]
            || bail_dispatches[1].0 != bail_receiver_activations[0]
            || bail_dispatches[2].0 != bail_receiver_activations[1]
            || bail_dispatches.iter().any(|entry| entry.1 != "tick-bail")
            || bail_dispatches[0].2 == bail_dispatches[1].2
            || bail_dispatches[1].2 != bail_dispatches[2].2
        {
            bail!(
                "bail dispatch is wrong: dispatches={bail_dispatches:?}, receivers={bail_receiver_activations:?}"
            );
        }
        store.data_mut().event_dispatches.clear();
        store.data_mut().decision_results.clear();
        let serial_receiver_install_result = store
            .run_concurrent(async |accessor| {
                ops.scope()
                    .call_install(
                        accessor,
                        event_root,
                        Resource::<HostDefinition>::new_borrow(receiver_definition_rep),
                        "serial".to_string(),
                    )
                    .await
            })
            .await??;
        let (serial_receiver_registration, serial_receiver_install_operation) =
            serial_receiver_install_result
                .map_err(|error| anyhow::anyhow!("serial receiver install failed: {error:?}"))?;
        let serial_receiver_install_result = store
            .run_concurrent(async |accessor| {
                ops.operation()
                    .call_wait(accessor, serial_receiver_install_operation)
                    .await
            })
            .await??;
        let serial_receiver_install_result = serial_receiver_install_result
            .map_err(|error| anyhow::anyhow!("serial receiver start wait failed: {error:?}"))?;
        assert_succeeded("serial receiver start", serial_receiver_install_result)?;
        let serial_sender_install_result = store
            .run_concurrent(async |accessor| {
                ops.scope()
                    .call_install(
                        accessor,
                        event_root,
                        Resource::<HostDefinition>::new_borrow(sender_definition_rep),
                        "serial".to_string(),
                    )
                    .await
            })
            .await??;
        let (serial_sender_registration, serial_sender_install_operation) =
            serial_sender_install_result
                .map_err(|error| anyhow::anyhow!("serial sender install failed: {error:?}"))?;
        let serial_sender_install_result = store
            .run_concurrent(async |accessor| {
                ops.operation()
                    .call_wait(accessor, serial_sender_install_operation)
                    .await
            })
            .await??;
        let serial_sender_install_result = serial_sender_install_result
            .map_err(|error| anyhow::anyhow!("serial sender start wait failed: {error:?}"))?;
        assert_succeeded("serial sender start", serial_sender_install_result)?;
        let serial_dispatches = store.data().event_dispatches.clone();
        let serial_decision_results = store.data().decision_results.clone();
        if serial_decision_results != vec![Some(9)] {
            bail!("serial decisions are wrong: {serial_decision_results:?}");
        }
        if serial_dispatches.len() != 1 || serial_dispatches[0].1 != "tick-serial" {
            bail!("serial dispatch is wrong: {serial_dispatches:?}");
        }
        store.data_mut().event_dispatches.clear();
        let mut parallel_receiver_registrations = Vec::new();
        let mut parallel_receiver_activations = Vec::new();
        for config in ["parallel-fail", "parallel-ok"] {
            let install_result = store
                .run_concurrent(async |accessor| {
                    ops.scope()
                        .call_install(
                            accessor,
                            event_root,
                            Resource::<HostDefinition>::new_borrow(receiver_definition_rep),
                            config.to_string(),
                        )
                        .await
                })
                .await??;
            let (registration, install_operation) = install_result
                .map_err(|error| anyhow::anyhow!("parallel receiver install failed: {error:?}"))?;
            let install_result = store
                .run_concurrent(async |accessor| {
                    ops.operation().call_wait(accessor, install_operation).await
                })
                .await??;
            let install_result = install_result.map_err(|error| {
                anyhow::anyhow!("parallel receiver start wait failed: {error:?}")
            })?;
            assert_succeeded("parallel receiver start", install_result)?;
            let snapshot = ops
                .registration()
                .call_snapshot(&mut store, registration)
                .await?;
            let activation = snapshot.activation.ok_or_else(|| {
                anyhow::anyhow!("parallel receiver has no activation: {snapshot:?}")
            })?;
            parallel_receiver_registrations.push(registration);
            parallel_receiver_activations.push(activation);
        }
        let parallel_sender_install_result = store
            .run_concurrent(async |accessor| {
                ops.scope()
                    .call_install(
                        accessor,
                        event_root,
                        Resource::<HostDefinition>::new_borrow(sender_definition_rep),
                        "parallel".to_string(),
                    )
                    .await
            })
            .await??;
        let (parallel_sender_registration, parallel_sender_install_operation) =
            parallel_sender_install_result
                .map_err(|error| anyhow::anyhow!("parallel sender install failed: {error:?}"))?;
        let parallel_sender_install_result = store
            .run_concurrent(async |accessor| {
                ops.operation()
                    .call_wait(accessor, parallel_sender_install_operation)
                    .await
            })
            .await??;
        let parallel_sender_install_result = parallel_sender_install_result
            .map_err(|error| anyhow::anyhow!("parallel sender start wait failed: {error:?}"))?;
        assert_succeeded("parallel sender start", parallel_sender_install_result)?;
        let parallel_dispatches = store.data().event_dispatches.clone();
        if parallel_dispatches.len() != 2
            || parallel_dispatches
                .iter()
                .any(|entry| entry.1 != "tick-parallel")
            || parallel_dispatches[0].2 != parallel_dispatches[1].2
            || parallel_receiver_activations.iter().any(|activation| {
                !parallel_dispatches
                    .iter()
                    .any(|entry| entry.0 == *activation)
            })
        {
            bail!(
                "parallel dispatch is wrong: dispatches={parallel_dispatches:?}, receivers={parallel_receiver_activations:?}"
            );
        }
        store.data_mut().event_dispatches.clear();
        let mut waterfall_receiver_registrations = Vec::new();
        let mut waterfall_receiver_activations = Vec::new();
        for config in ["waterfall-alpha", "waterfall-beta"] {
            let install_result = store
                .run_concurrent(async |accessor| {
                    ops.scope()
                        .call_install(
                            accessor,
                            event_root,
                            Resource::<HostDefinition>::new_borrow(receiver_definition_rep),
                            config.to_string(),
                        )
                        .await
                })
                .await??;
            let (registration, install_operation) = install_result
                .map_err(|error| anyhow::anyhow!("waterfall receiver install failed: {error:?}"))?;
            let install_result = store
                .run_concurrent(async |accessor| {
                    ops.operation().call_wait(accessor, install_operation).await
                })
                .await??;
            let install_result = install_result.map_err(|error| {
                anyhow::anyhow!("waterfall receiver start wait failed: {error:?}")
            })?;
            assert_succeeded("waterfall receiver start", install_result)?;
            let snapshot = ops
                .registration()
                .call_snapshot(&mut store, registration)
                .await?;
            let activation = snapshot.activation.ok_or_else(|| {
                anyhow::anyhow!("waterfall receiver has no activation: {snapshot:?}")
            })?;
            waterfall_receiver_registrations.push(registration);
            waterfall_receiver_activations.push(activation);
        }
        let waterfall_sender_install_result = store
            .run_concurrent(async |accessor| {
                ops.scope()
                    .call_install(
                        accessor,
                        event_root,
                        Resource::<HostDefinition>::new_borrow(sender_definition_rep),
                        "waterfall".to_string(),
                    )
                    .await
            })
            .await??;
        let (waterfall_sender_registration, waterfall_sender_install_operation) =
            waterfall_sender_install_result
                .map_err(|error| anyhow::anyhow!("waterfall sender install failed: {error:?}"))?;
        let waterfall_sender_install_result = store
            .run_concurrent(async |accessor| {
                ops.operation()
                    .call_wait(accessor, waterfall_sender_install_operation)
                    .await
            })
            .await??;
        let waterfall_sender_install_result = waterfall_sender_install_result
            .map_err(|error| anyhow::anyhow!("waterfall sender start wait failed: {error:?}"))?;
        assert_succeeded("waterfall sender start", waterfall_sender_install_result)?;
        let waterfall_dispatches = store.data().event_dispatches.clone();
        if waterfall_dispatches.len() != 3
            || waterfall_dispatches
                .iter()
                .any(|entry| entry.1 != "tick-waterfall")
            || waterfall_dispatches[0].0 != waterfall_receiver_activations[0]
            || waterfall_dispatches[1].0 != waterfall_receiver_activations[1]
            || waterfall_dispatches[2].0 != waterfall_receiver_activations[0]
        {
            bail!(
                "waterfall dispatch is wrong: dispatches={waterfall_dispatches:?}, receivers={waterfall_receiver_activations:?}"
            );
        }
        let event_runtime_close = store
            .run_concurrent(async |accessor| {
                ops.runtime().call_close(accessor, event_runtime).await
            })
            .await??;
        let event_runtime_close = event_runtime_close
            .map_err(|error| anyhow::anyhow!("event runtime close failed: {error:?}"))?;
        let event_runtime_result = store
            .run_concurrent(async |accessor| {
                ops.operation()
                    .call_wait(accessor, event_runtime_close)
                    .await
            })
            .await??;
        let event_runtime_result = event_runtime_result
            .map_err(|error| anyhow::anyhow!("event runtime close wait failed: {error:?}"))?;
        assert_succeeded("event runtime close", event_runtime_result)?;
        let _ = (
            sender_registration,
            second_sender_registration,
            isolated_sender_registration,
            isolated_receiver_registration,
            receiver_registrations,
            bail_receiver_registrations,
            bail_sender_registration,
            serial_receiver_registration,
            serial_sender_registration,
            parallel_receiver_registrations,
            parallel_sender_registration,
            waterfall_receiver_registrations,
            waterfall_sender_registration,
        );

        let optional_base_provider_starts = store.data().provider_starts;
        let optional_base_optional_consumer_starts = store.data().optional_consumer_starts;
        let optional_base_service_acquisitions = store.data().service_acquisitions;
        let optional_base_service_calls = store.data().service_calls;
        store.data_mut().last_echo_result = None;
        store.data_mut().last_service_layers.clear();

        let optional_runtime = store
            .run_concurrent(async |accessor| ops.call_create_runtime(accessor).await)
            .await??;
        let optional_root = ops
            .runtime()
            .call_root(&mut store, optional_runtime)
            .await?;
        let optional_scope_outer = ops
            .scope()
            .call_intercept(&mut store, optional_root, &echo_service_id(), "scope-outer")
            .await?
            .map_err(|error| anyhow::anyhow!("scope intercept failed: {error:?}"))?;
        let optional_consumer_scope = ops
            .scope()
            .call_intercept(
                &mut store,
                optional_scope_outer,
                &echo_service_id(),
                "scope-inner",
            )
            .await?
            .map_err(|error| anyhow::anyhow!("nested scope intercept failed: {error:?}"))?;
        let optional_consumer_definition_rep =
            ensure_definition(&mut store, &plugin_factories, &optional_consumer_metadata).await?;
        let optional_consumer_definition =
            Resource::<HostDefinition>::new_borrow(optional_consumer_definition_rep);
        let optional_consumer_install = store
            .run_concurrent(async |accessor| {
                ops.scope()
                    .call_install(
                        accessor,
                        optional_consumer_scope,
                        optional_consumer_definition,
                        "{}".to_string(),
                    )
                    .await
            })
            .await??;
        let (optional_consumer_registration, optional_consumer_start_operation) =
            optional_consumer_install
                .map_err(|error| anyhow::anyhow!("optional consumer install failed: {error:?}"))?;
        let optional_consumer_start_result = store
            .run_concurrent(async |accessor| {
                ops.operation()
                    .call_wait(accessor, optional_consumer_start_operation)
                    .await
            })
            .await??;
        let optional_consumer_start_result = optional_consumer_start_result
            .map_err(|error| anyhow::anyhow!("optional consumer start wait failed: {error:?}"))?;
        assert_succeeded(
            "optional consumer start without provider",
            optional_consumer_start_result,
        )?;
        let optional_consumer_waiting = ops
            .registration()
            .call_snapshot(&mut store, optional_consumer_registration)
            .await?;
        if !matches!(optional_consumer_waiting.state, State::Active)
            || store.data().optional_consumer_starts != optional_base_optional_consumer_starts + 1
            || store.data().service_acquisitions != optional_base_service_acquisitions
            || store.data().last_echo_result.is_some()
            || !store.data().last_service_layers.is_empty()
        {
            bail!(
                "optional consumer did not start without a provider: state={:?}, starts={}, acquisitions={}, last-echo={:?}",
                optional_consumer_waiting.state,
                store.data().optional_consumer_starts,
                store.data().service_acquisitions,
                store.data().last_echo_result
            );
        }

        let optional_provider_definition_rep =
            ensure_definition(&mut store, &plugin_factories, &provider_metadata).await?;
        let optional_provider_definition =
            Resource::<HostDefinition>::new_borrow(optional_provider_definition_rep);
        let optional_provider_install = store
            .run_concurrent(async |accessor| {
                ops.scope()
                    .call_install(
                        accessor,
                        optional_root,
                        optional_provider_definition,
                        "{}".to_string(),
                    )
                    .await
            })
            .await??;
        let (optional_provider_registration, optional_provider_start_operation) =
            optional_provider_install
                .map_err(|error| anyhow::anyhow!("optional provider install failed: {error:?}"))?;
        let optional_provider_start_result = store
            .run_concurrent(async |accessor| {
                ops.operation()
                    .call_wait(accessor, optional_provider_start_operation)
                    .await
            })
            .await??;
        let optional_provider_start_result = optional_provider_start_result
            .map_err(|error| anyhow::anyhow!("optional provider start wait failed: {error:?}"))?;
        assert_succeeded("optional provider start", optional_provider_start_result)?;
        let optional_consumer_after = ops
            .registration()
            .call_snapshot(&mut store, optional_consumer_registration)
            .await?;
        let optional_provider_after = ops
            .registration()
            .call_snapshot(&mut store, optional_provider_registration)
            .await?;
        let expected_optional_layers = vec![
            "{\"from\":\"optional\"}".to_string(),
            "scope-outer".to_string(),
            "scope-inner".to_string(),
        ];
        if !matches!(optional_consumer_after.state, State::Active)
            || !matches!(optional_provider_after.state, State::Active)
            || store.data().provider_starts != optional_base_provider_starts + 1
            || store.data().optional_consumer_starts != optional_base_optional_consumer_starts + 2
            || store.data().service_acquisitions != optional_base_service_acquisitions + 1
            || store.data().service_calls != optional_base_service_calls + 1
            || store.data().last_echo_result.as_deref() != Some("{\"from\":\"optional\"}:optional")
            || store.data().last_service_layers != expected_optional_layers
        {
            bail!(
                "optional consumer did not restart after the provider: consumer-state={:?}, provider-state={:?}, provider-starts={}, consumer-starts={}, acquisitions={}, calls={}, last-echo={:?}, layers={:?}",
                optional_consumer_after.state,
                optional_provider_after.state,
                store.data().provider_starts,
                store.data().optional_consumer_starts,
                store.data().service_acquisitions,
                store.data().service_calls,
                store.data().last_echo_result,
                store.data().last_service_layers
            );
        }

        let failure_contexts_created = store.data().host_service_contexts_created;
        let failure_contexts_dropped = store.data().host_service_contexts_dropped;
        let failure_services_created = store.data().host_services_created;
        let failure_services_dropped = store.data().host_services_dropped;
        let failure_provider_services_dropped = store.data().provider_services_dropped;
        let failure_service_acquisitions = store.data().service_acquisitions;
        let failure_service_calls = store.data().service_calls;
        let failure_consumer_starts = store.data().optional_consumer_starts;
        let failure_provider_starts = store.data().provider_starts;
        let optional_failure_definition_rep =
            ensure_definition(&mut store, &plugin_factories, &provider_metadata).await?;
        let optional_failure_definition =
            Resource::<HostDefinition>::new_borrow(optional_failure_definition_rep);
        let optional_failure_update = store
            .run_concurrent(async |accessor| {
                ops.registration()
                    .call_update(
                        accessor,
                        optional_provider_registration,
                        optional_failure_definition,
                        "fail-create".to_string(),
                    )
                    .await
            })
            .await??;
        let optional_failure_update = optional_failure_update
            .map_err(|error| anyhow::anyhow!("provider create failure update failed: {error:?}"))?;
        let optional_failure_result = store
            .run_concurrent(async |accessor| {
                ops.operation()
                    .call_wait(accessor, optional_failure_update)
                    .await
            })
            .await??;
        let optional_failure_result = optional_failure_result
            .map_err(|error| anyhow::anyhow!("provider create failure wait failed: {error:?}"))?;
        if !matches!(optional_failure_result, OperationResult::Failed(..)) {
            bail!("provider create failure did not fail the update: {optional_failure_result:?}");
        }
        let optional_consumer_failed = ops
            .registration()
            .call_snapshot(&mut store, optional_consumer_registration)
            .await?;
        let optional_provider_failed = ops
            .registration()
            .call_snapshot(&mut store, optional_provider_registration)
            .await?;
        if !matches!(optional_consumer_failed.state, State::Failed)
            || !matches!(optional_provider_failed.state, State::Active)
            || store.data().host_service_contexts_created != failure_contexts_created + 1
            || store.data().host_service_contexts_dropped != failure_contexts_dropped + 1
            || store.data().host_services_created != failure_services_created
            || store.data().host_services_dropped != failure_services_dropped
            || store.data().provider_services_dropped != failure_provider_services_dropped
            || store.data().service_acquisitions != failure_service_acquisitions
            || store.data().service_calls != failure_service_calls
            || store.data().optional_consumer_starts != failure_consumer_starts
            || store.data().provider_starts != failure_provider_starts + 1
        {
            bail!(
                "provider create failure leaked a resource: consumer-state={:?}, provider-state={:?}, service-contexts={}/{}, services={}/{}, provider-services-dropped={}, acquisitions={}, calls={}, consumer-starts={}, provider-starts={}",
                optional_consumer_failed.state,
                optional_provider_failed.state,
                store.data().host_service_contexts_created,
                store.data().host_service_contexts_dropped,
                store.data().host_services_created,
                store.data().host_services_dropped,
                store.data().provider_services_dropped,
                store.data().service_acquisitions,
                store.data().service_calls,
                store.data().optional_consumer_starts,
                store.data().provider_starts
            );
        }

        let optional_runtime_close = store
            .run_concurrent(async |accessor| {
                ops.runtime().call_close(accessor, optional_runtime).await
            })
            .await??;
        let optional_runtime_close = optional_runtime_close
            .map_err(|error| anyhow::anyhow!("optional runtime close failed: {error:?}"))?;
        let optional_runtime_result = store
            .run_concurrent(async |accessor| {
                ops.operation()
                    .call_wait(accessor, optional_runtime_close)
                    .await
            })
            .await??;
        let optional_runtime_result = optional_runtime_result
            .map_err(|error| anyhow::anyhow!("optional runtime close wait failed: {error:?}"))?;
        assert_succeeded("optional runtime close", optional_runtime_result)?;
        let optional_consumer_final = ops
            .registration()
            .call_snapshot(&mut store, optional_consumer_registration)
            .await?;
        let optional_provider_final = ops
            .registration()
            .call_snapshot(&mut store, optional_provider_registration)
            .await?;
        if !matches!(optional_consumer_final.state, State::Removed)
            || !matches!(optional_provider_final.state, State::Removed)
        {
            bail!(
                "optional registrations were not removed: consumer={:?}, provider={:?}",
                optional_consumer_final.state,
                optional_provider_final.state
            );
        }

        let optional_consumer_starts_result =
            store.data().optional_consumer_starts - optional_base_optional_consumer_starts;
        let optional_acquisitions_result =
            store.data().service_acquisitions - optional_base_service_acquisitions;
        let optional_calls_result = store.data().service_calls - optional_base_service_calls;
        let optional_provider_starts_result =
            store.data().provider_starts - optional_base_provider_starts;
        let optional_last_echo_result = store.data().last_echo_result.clone();

        let cleanup_base_provider_starts = store.data().provider_starts;
        let cleanup_base_consumer_starts = store.data().consumer_starts;
        store.data_mut().last_echo_result = None;
        let cleanup_runtime = store
            .run_concurrent(async |accessor| ops.call_create_runtime(accessor).await)
            .await??;
        let cleanup_root = ops.runtime().call_root(&mut store, cleanup_runtime).await?;
        let cleanup_provider_definition_rep =
            ensure_definition(&mut store, &plugin_factories, &provider_metadata).await?;
        let cleanup_provider_definition =
            Resource::<HostDefinition>::new_borrow(cleanup_provider_definition_rep);
        let cleanup_consumer_definition_rep =
            ensure_definition(&mut store, &plugin_factories, &consumer_metadata).await?;
        let cleanup_consumer_definition =
            Resource::<HostDefinition>::new_borrow(cleanup_consumer_definition_rep);
        let cleanup_provider_install = store
            .run_concurrent(async |accessor| {
                ops.scope()
                    .call_install(
                        accessor,
                        cleanup_root,
                        cleanup_provider_definition,
                        "{}".to_string(),
                    )
                    .await
            })
            .await??;
        let (cleanup_provider_registration, cleanup_provider_start_operation) =
            cleanup_provider_install
                .map_err(|error| anyhow::anyhow!("cleanup provider install failed: {error:?}"))?;
        let cleanup_provider_start_result = store
            .run_concurrent(async |accessor| {
                ops.operation()
                    .call_wait(accessor, cleanup_provider_start_operation)
                    .await
            })
            .await??;
        let cleanup_provider_start_result = cleanup_provider_start_result
            .map_err(|error| anyhow::anyhow!("cleanup provider start wait failed: {error:?}"))?;
        assert_succeeded("cleanup provider start", cleanup_provider_start_result)?;
        let cleanup_consumer_install = store
            .run_concurrent(async |accessor| {
                ops.scope()
                    .call_install(
                        accessor,
                        cleanup_root,
                        cleanup_consumer_definition,
                        "cleanup-service".to_string(),
                    )
                    .await
            })
            .await??;
        let (cleanup_consumer_registration, cleanup_consumer_start_operation) =
            cleanup_consumer_install
                .map_err(|error| anyhow::anyhow!("cleanup consumer install failed: {error:?}"))?;
        let cleanup_consumer_start_result = store
            .run_concurrent(async |accessor| {
                ops.operation()
                    .call_wait(accessor, cleanup_consumer_start_operation)
                    .await
            })
            .await??;
        let cleanup_consumer_start_result = cleanup_consumer_start_result
            .map_err(|error| anyhow::anyhow!("cleanup consumer start wait failed: {error:?}"))?;
        assert_succeeded("cleanup consumer start", cleanup_consumer_start_result)?;
        let cleanup_consumer_started = ops
            .registration()
            .call_snapshot(&mut store, cleanup_consumer_registration)
            .await?;
        let cleanup_provider_started = ops
            .registration()
            .call_snapshot(&mut store, cleanup_provider_registration)
            .await?;
        if !matches!(cleanup_consumer_started.state, State::Active)
            || !matches!(cleanup_provider_started.state, State::Active)
            || store.data().provider_starts != cleanup_base_provider_starts + 1
            || store.data().consumer_starts != cleanup_base_consumer_starts + 1
            || store.data().last_echo_result.as_deref() != Some("{\"from\":\"consumer\"}:hello")
        {
            bail!(
                "cleanup consumer did not start with its provider: consumer-state={:?}, provider-state={:?}, provider-starts={}, consumer-starts={}, last-echo={:?}",
                cleanup_consumer_started.state,
                cleanup_provider_started.state,
                store.data().provider_starts,
                store.data().consumer_starts,
                store.data().last_echo_result
            );
        }
        let cleanup_before_acquisitions = store.data().service_acquisitions;
        let cleanup_before_calls = store.data().service_calls;
        let cleanup_before_contexts_created = store.data().host_service_contexts_created;
        let cleanup_before_contexts_dropped = store.data().host_service_contexts_dropped;
        let cleanup_before_services_created = store.data().host_services_created;
        let cleanup_before_services_dropped = store.data().host_services_dropped;
        let cleanup_before_provider_services_dropped = store.data().provider_services_dropped;
        let cleanup_consumer_remove = store
            .run_concurrent(async |accessor| {
                ops.registration()
                    .call_remove(accessor, cleanup_consumer_registration)
                    .await
            })
            .await??;
        let cleanup_consumer_remove = cleanup_consumer_remove
            .map_err(|error| anyhow::anyhow!("cleanup consumer remove failed: {error:?}"))?;
        let cleanup_consumer_remove_result = store
            .run_concurrent(async |accessor| {
                ops.operation()
                    .call_wait(accessor, cleanup_consumer_remove)
                    .await
            })
            .await??;
        let cleanup_consumer_remove_result = cleanup_consumer_remove_result
            .map_err(|error| anyhow::anyhow!("cleanup consumer remove wait failed: {error:?}"))?;
        assert_succeeded("cleanup consumer remove", cleanup_consumer_remove_result)?;
        let cleanup_consumer_after = ops
            .registration()
            .call_snapshot(&mut store, cleanup_consumer_registration)
            .await?;
        let cleanup_provider_after = ops
            .registration()
            .call_snapshot(&mut store, cleanup_provider_registration)
            .await?;
        if !matches!(cleanup_consumer_after.state, State::Removed)
            || !matches!(cleanup_provider_after.state, State::Active)
            || store.data().service_acquisitions != cleanup_before_acquisitions + 1
            || store.data().service_calls != cleanup_before_calls + 1
            || store.data().host_service_contexts_created != cleanup_before_contexts_created + 1
            || store.data().host_service_contexts_dropped != cleanup_before_contexts_dropped + 1
            || store.data().host_services_created != cleanup_before_services_created + 1
            || store.data().host_services_dropped != cleanup_before_services_dropped + 1
            || store.data().provider_services_dropped
                != cleanup_before_provider_services_dropped + 1
            || store.data().last_echo_result.as_deref() != Some("{\"from\":\"cleanup\"}:cleanup")
        {
            bail!(
                "cleanup service acquisition failed: consumer-state={:?}, provider-state={:?}, acquisitions={}, calls={}, service-contexts={}/{}, services={}/{}, provider-services-dropped={}, last-echo={:?}",
                cleanup_consumer_after.state,
                cleanup_provider_after.state,
                store.data().service_acquisitions,
                store.data().service_calls,
                store.data().host_service_contexts_created,
                store.data().host_service_contexts_dropped,
                store.data().host_services_created,
                store.data().host_services_dropped,
                store.data().provider_services_dropped,
                store.data().last_echo_result
            );
        }
        let cleanup_acquisition_delta =
            store.data().service_acquisitions - cleanup_before_acquisitions;
        let cleanup_calls_delta = store.data().service_calls - cleanup_before_calls;
        let cleanup_last_echo_result = store.data().last_echo_result.clone();
        let cleanup_runtime_close = store
            .run_concurrent(async |accessor| {
                ops.runtime().call_close(accessor, cleanup_runtime).await
            })
            .await??;
        let cleanup_runtime_close = cleanup_runtime_close
            .map_err(|error| anyhow::anyhow!("cleanup runtime close failed: {error:?}"))?;
        let cleanup_runtime_result = store
            .run_concurrent(async |accessor| {
                ops.operation()
                    .call_wait(accessor, cleanup_runtime_close)
                    .await
            })
            .await??;
        let cleanup_runtime_result = cleanup_runtime_result
            .map_err(|error| anyhow::anyhow!("cleanup runtime close wait failed: {error:?}"))?;
        assert_succeeded("cleanup runtime close", cleanup_runtime_result)?;
        let cleanup_consumer_final = ops
            .registration()
            .call_snapshot(&mut store, cleanup_consumer_registration)
            .await?;
        let cleanup_provider_final = ops
            .registration()
            .call_snapshot(&mut store, cleanup_provider_registration)
            .await?;
        if !matches!(cleanup_consumer_final.state, State::Removed)
            || !matches!(cleanup_provider_final.state, State::Removed)
        {
            bail!(
                "cleanup registrations were not removed: consumer={:?}, provider={:?}",
                cleanup_consumer_final.state,
                cleanup_provider_final.state
            );
        }

        let effect_before_created = store.data().effects_created;
        let effect_before_disposed = store.data().effects_disposed;
        let effect_runtime = store
            .run_concurrent(async |accessor| ops.call_create_runtime(accessor).await)
            .await??;
        let effect_root = ops.runtime().call_root(&mut store, effect_runtime).await?;
        let effect_definition_rep =
            ensure_definition(&mut store, &plugin_factories, &plugin_metadata).await?;
        let effect_install = store
            .run_concurrent(async |accessor| {
                ops.scope()
                    .call_install(
                        accessor,
                        effect_root,
                        Resource::<HostDefinition>::new_borrow(effect_definition_rep),
                        "effect-call".to_string(),
                    )
                    .await
            })
            .await??;
        let (effect_registration, effect_start_operation) = effect_install
            .map_err(|error| anyhow::anyhow!("effect plugin install failed: {error:?}"))?;
        let effect_start_result = store
            .run_concurrent(async |accessor| {
                ops.operation()
                    .call_wait(accessor, effect_start_operation)
                    .await
            })
            .await??;
        let effect_start_result = effect_start_result
            .map_err(|error| anyhow::anyhow!("effect plugin start wait failed: {error:?}"))?;
        assert_succeeded("effect plugin start", effect_start_result)?;
        if store.data().effects_created != effect_before_created + 1
            || store.data().effects_disposed != effect_before_disposed
        {
            bail!(
                "effect creation is wrong: created={}, before={}, disposed={}, before={}",
                store.data().effects_created,
                effect_before_created,
                store.data().effects_disposed,
                effect_before_disposed
            );
        }
        let effect_remove = store
            .run_concurrent(async |accessor| {
                ops.registration()
                    .call_remove(accessor, effect_registration)
                    .await
            })
            .await??;
        let effect_remove = effect_remove
            .map_err(|error| anyhow::anyhow!("effect plugin remove failed: {error:?}"))?;
        let effect_remove_result = store
            .run_concurrent(async |accessor| {
                ops.operation().call_wait(accessor, effect_remove).await
            })
            .await??;
        let effect_remove_result = effect_remove_result
            .map_err(|error| anyhow::anyhow!("effect plugin remove wait failed: {error:?}"))?;
        assert_succeeded("effect plugin remove", effect_remove_result)?;
        let effect_snapshot = ops
            .registration()
            .call_snapshot(&mut store, effect_registration)
            .await?;
        if !matches!(effect_snapshot.state, State::Removed)
            || store.data().effects_disposed != effect_before_disposed + 1
            || !store.data().effects.is_empty()
        {
            bail!(
                "effect disposal is wrong: state={:?}, disposed={}, before={}, live-effects={}",
                effect_snapshot.state,
                store.data().effects_disposed,
                effect_before_disposed,
                store.data().effects.len()
            );
        }
        let effect_runtime_close = store
            .run_concurrent(async |accessor| {
                ops.runtime().call_close(accessor, effect_runtime).await
            })
            .await??;
        let effect_runtime_close = effect_runtime_close
            .map_err(|error| anyhow::anyhow!("effect runtime close failed: {error:?}"))?;
        let effect_runtime_result = store
            .run_concurrent(async |accessor| {
                ops.operation()
                    .call_wait(accessor, effect_runtime_close)
                    .await
            })
            .await??;
        let effect_runtime_result = effect_runtime_result
            .map_err(|error| anyhow::anyhow!("effect runtime close wait failed: {error:?}"))?;
        assert_succeeded("effect runtime close", effect_runtime_result)?;
        let effect_created_delta = store.data().effects_created - effect_before_created;
        let effect_disposed_delta = store.data().effects_disposed - effect_before_disposed;

        let child_before_starts = store.data().plugin_starts;
        let child_before_stops = store.data().plugin_stops;
        let child_before_cleanups = store.data().plugin_cleanups;
        let child_before_contexts = store.data().core_contexts_created;
        store
            .data_mut()
            .child_definitions
            .insert("child".to_string(), plugin_metadata.identity.clone());
        let child_runtime = store
            .run_concurrent(async |accessor| ops.call_create_runtime(accessor).await)
            .await??;
        let child_root = ops.runtime().call_root(&mut store, child_runtime).await?;
        let child_definition_rep =
            ensure_definition(&mut store, &plugin_factories, &plugin_metadata).await?;
        let child_install = store
            .run_concurrent(async |accessor| {
                ops.scope()
                    .call_install(
                        accessor,
                        child_root,
                        Resource::<HostDefinition>::new_borrow(child_definition_rep),
                        "child".to_string(),
                    )
                    .await
            })
            .await??;
        let (child_parent_registration, child_parent_start_operation) = child_install
            .map_err(|error| anyhow::anyhow!("child parent install failed: {error:?}"))?;
        let child_parent_start_result = store
            .run_concurrent(async |accessor| {
                ops.operation()
                    .call_wait(accessor, child_parent_start_operation)
                    .await
            })
            .await??;
        let child_parent_start_result = child_parent_start_result
            .map_err(|error| anyhow::anyhow!("child parent start wait failed: {error:?}"))?;
        assert_succeeded("child parent start", child_parent_start_result)?;
        let child_install_operation = store
            .data_mut()
            .child_install_operations
            .pop()
            .ok_or_else(|| anyhow::anyhow!("child install operation was not recorded"))?;
        let child_start_result = store
            .run_concurrent(async |accessor| {
                ops.operation()
                    .call_wait(accessor, child_install_operation)
                    .await
            })
            .await??;
        let child_start_result = child_start_result
            .map_err(|error| anyhow::anyhow!("child plugin start wait failed: {error:?}"))?;
        assert_succeeded("child plugin start", child_start_result)?;
        if store.data().plugin_starts != child_before_starts + 2 {
            bail!(
                "child plugin start is wrong: starts={}, before={}",
                store.data().plugin_starts,
                child_before_starts
            );
        }
        store
            .run_concurrent(async |accessor| {
                child_install_operation
                    .resource_drop_concurrent(accessor)
                    .await
            })
            .await??;
        let child_parent_remove = store
            .run_concurrent(async |accessor| {
                ops.registration()
                    .call_remove(accessor, child_parent_registration)
                    .await
            })
            .await??;
        let child_parent_remove = child_parent_remove
            .map_err(|error| anyhow::anyhow!("child parent remove failed: {error:?}"))?;
        let child_parent_remove_result = store
            .run_concurrent(async |accessor| {
                ops.operation()
                    .call_wait(accessor, child_parent_remove)
                    .await
            })
            .await??;
        let child_parent_remove_result = child_parent_remove_result
            .map_err(|error| anyhow::anyhow!("child parent remove wait failed: {error:?}"))?;
        assert_succeeded("child parent remove", child_parent_remove_result)?;
        let child_parent_snapshot = ops
            .registration()
            .call_snapshot(&mut store, child_parent_registration)
            .await?;
        if !matches!(child_parent_snapshot.state, State::Removed)
            || store.data().plugin_starts != child_before_starts + 2
            || store.data().plugin_stops != child_before_stops + 2
            || store.data().plugin_cleanups != child_before_cleanups + 2
            || store.data().core_contexts_created != child_before_contexts + 2
        {
            bail!(
                "child plugin lifecycle is wrong: state={:?}, starts={}/{}, stops={}/{}, cleanups={}/{}, contexts={}/{}",
                child_parent_snapshot.state,
                store.data().plugin_starts,
                child_before_starts,
                store.data().plugin_stops,
                child_before_stops,
                store.data().plugin_cleanups,
                child_before_cleanups,
                store.data().core_contexts_created,
                child_before_contexts
            );
        }
        let child_runtime_close = store
            .run_concurrent(async |accessor| {
                ops.runtime().call_close(accessor, child_runtime).await
            })
            .await??;
        let child_runtime_close = child_runtime_close
            .map_err(|error| anyhow::anyhow!("child runtime close failed: {error:?}"))?;
        let child_runtime_result = store
            .run_concurrent(async |accessor| {
                ops.operation()
                    .call_wait(accessor, child_runtime_close)
                    .await
            })
            .await??;
        let child_runtime_result = child_runtime_result
            .map_err(|error| anyhow::anyhow!("child runtime close wait failed: {error:?}"))?;
        assert_succeeded("child runtime close", child_runtime_result)?;
        let child_starts_delta = store.data().plugin_starts - child_before_starts;
        let child_stops_delta = store.data().plugin_stops - child_before_stops;
        let child_cleanups_delta = store.data().plugin_cleanups - child_before_cleanups;

        let async_before_starts = store.data().plugin_starts;
        let async_before_stops = store.data().plugin_stops;
        let async_before_cleanups = store.data().plugin_cleanups;
        let async_before_contexts = store.data().core_contexts_created;
        let async_runtime = store
            .run_concurrent(async |accessor| ops.call_create_runtime(accessor).await)
            .await??;
        let async_root = ops.runtime().call_root(&mut store, async_runtime).await?;
        for config in ["future", "streams", "dropstream"] {
            let async_definition_rep =
                ensure_definition(&mut store, &plugin_factories, &plugin_metadata).await?;
            let async_install = store
                .run_concurrent(async |accessor| {
                    ops.scope()
                        .call_install(
                            accessor,
                            async_root,
                            Resource::<HostDefinition>::new_borrow(async_definition_rep),
                            config.to_string(),
                        )
                        .await
                })
                .await??;
            let (async_registration, async_start_operation) = async_install
                .map_err(|error| anyhow::anyhow!("async plugin install failed: {error:?}"))?;
            let async_start_result = store
                .run_concurrent(async |accessor| {
                    ops.operation()
                        .call_wait(accessor, async_start_operation)
                        .await
                })
                .await??;
            let async_start_result = async_start_result
                .map_err(|error| anyhow::anyhow!("async plugin start wait failed: {error:?}"))?;
            assert_succeeded("async plugin start", async_start_result)?;
            let async_remove = store
                .run_concurrent(async |accessor| {
                    ops.registration()
                        .call_remove(accessor, async_registration)
                        .await
                })
                .await??;
            let async_remove = async_remove
                .map_err(|error| anyhow::anyhow!("async plugin remove failed: {error:?}"))?;
            let async_remove_result = store
                .run_concurrent(async |accessor| {
                    ops.operation().call_wait(accessor, async_remove).await
                })
                .await??;
            let async_remove_result = async_remove_result
                .map_err(|error| anyhow::anyhow!("async plugin remove wait failed: {error:?}"))?;
            assert_succeeded("async plugin remove", async_remove_result)?;
        }
        let async_runtime_close = store
            .run_concurrent(async |accessor| {
                ops.runtime().call_close(accessor, async_runtime).await
            })
            .await??;
        let async_runtime_close = async_runtime_close
            .map_err(|error| anyhow::anyhow!("async runtime close failed: {error:?}"))?;
        let async_runtime_result = store
            .run_concurrent(async |accessor| {
                ops.operation()
                    .call_wait(accessor, async_runtime_close)
                    .await
            })
            .await??;
        let async_runtime_result = async_runtime_result
            .map_err(|error| anyhow::anyhow!("async runtime close wait failed: {error:?}"))?;
        assert_succeeded("async runtime close", async_runtime_result)?;
        if store.data().plugin_starts != async_before_starts + 3
            || store.data().plugin_stops != async_before_stops + 3
            || store.data().plugin_cleanups != async_before_cleanups + 3
            || store.data().core_contexts_created != async_before_contexts + 3
        {
            bail!(
                "future/stream lifecycle is wrong: starts={}/{}, stops={}/{}, cleanups={}/{}, contexts={}/{}",
                store.data().plugin_starts,
                async_before_starts,
                store.data().plugin_stops,
                async_before_stops,
                store.data().plugin_cleanups,
                async_before_cleanups,
                store.data().core_contexts_created,
                async_before_contexts
            );
        }
        let async_starts_delta = store.data().plugin_starts - async_before_starts;
        let async_cleanups_delta = store.data().plugin_cleanups - async_before_cleanups;

        let bridge_before_provider_starts = store.data().provider_starts;
        let bridge_before_consumer_starts = store.data().consumer_starts;
        let bridge_before_acquisitions = store.data().service_acquisitions;
        let bridge_before_calls = store.data().service_calls;
        let bridge_before_services_created = store.data().host_services_created;
        let bridge_before_services_dropped = store.data().host_services_dropped;
        let bridge_before_provider_services_dropped = store.data().provider_services_dropped;
        store.data_mut().last_echo_result = None;
        let bridge_runtime = store
            .run_concurrent(async |accessor| ops.call_create_runtime(accessor).await)
            .await??;
        let bridge_root = ops.runtime().call_root(&mut store, bridge_runtime).await?;
        let bridge_provider_definition_rep =
            ensure_definition(&mut store, &plugin_factories, &provider_metadata).await?;
        let bridge_provider_install = store
            .run_concurrent(async |accessor| {
                ops.scope()
                    .call_install(
                        accessor,
                        bridge_root,
                        Resource::<HostDefinition>::new_borrow(bridge_provider_definition_rep),
                        "{}".to_string(),
                    )
                    .await
            })
            .await??;
        let (bridge_provider_registration, bridge_provider_start_operation) =
            bridge_provider_install
                .map_err(|error| anyhow::anyhow!("bridge provider install failed: {error:?}"))?;
        let bridge_provider_start_result = store
            .run_concurrent(async |accessor| {
                ops.operation()
                    .call_wait(accessor, bridge_provider_start_operation)
                    .await
            })
            .await??;
        let bridge_provider_start_result = bridge_provider_start_result
            .map_err(|error| anyhow::anyhow!("bridge provider start wait failed: {error:?}"))?;
        assert_succeeded("bridge provider start", bridge_provider_start_result)?;
        let bridge_consumer_definition_rep =
            ensure_definition(&mut store, &plugin_factories, &echo_v2_consumer_metadata).await?;
        let bridge_consumer_install = store
            .run_concurrent(async |accessor| {
                ops.scope()
                    .call_install(
                        accessor,
                        bridge_root,
                        Resource::<HostDefinition>::new_borrow(bridge_consumer_definition_rep),
                        "{}".to_string(),
                    )
                    .await
            })
            .await??;
        let (bridge_consumer_registration, bridge_consumer_start_operation) =
            bridge_consumer_install
                .map_err(|error| anyhow::anyhow!("bridge consumer install failed: {error:?}"))?;
        let bridge_consumer_start_result = store
            .run_concurrent(async |accessor| {
                ops.operation()
                    .call_wait(accessor, bridge_consumer_start_operation)
                    .await
            })
            .await??;
        let bridge_consumer_start_result = bridge_consumer_start_result
            .map_err(|error| anyhow::anyhow!("bridge consumer start wait failed: {error:?}"))?;
        assert_succeeded("bridge consumer start", bridge_consumer_start_result)?;
        if store.data().service_acquisitions != bridge_before_acquisitions + 1
            || store.data().service_calls != bridge_before_calls + 1
            || store.data().last_echo_result.as_deref() != Some("{\"from\":\"v2\"}:hello:v2")
        {
            bail!(
                "version bridge result is wrong: acquisitions={}/{}, calls={}/{}, last-echo={:?}",
                store.data().service_acquisitions,
                bridge_before_acquisitions,
                store.data().service_calls,
                bridge_before_calls,
                store.data().last_echo_result
            );
        }
        let bridge_consumer_remove = store
            .run_concurrent(async |accessor| {
                ops.registration()
                    .call_remove(accessor, bridge_consumer_registration)
                    .await
            })
            .await??;
        let bridge_consumer_remove = bridge_consumer_remove
            .map_err(|error| anyhow::anyhow!("bridge consumer remove failed: {error:?}"))?;
        let bridge_consumer_remove_result = store
            .run_concurrent(async |accessor| {
                ops.operation()
                    .call_wait(accessor, bridge_consumer_remove)
                    .await
            })
            .await??;
        let bridge_consumer_remove_result = bridge_consumer_remove_result
            .map_err(|error| anyhow::anyhow!("bridge consumer remove wait failed: {error:?}"))?;
        assert_succeeded("bridge consumer remove", bridge_consumer_remove_result)?;
        let bridge_provider_remove = store
            .run_concurrent(async |accessor| {
                ops.registration()
                    .call_remove(accessor, bridge_provider_registration)
                    .await
            })
            .await??;
        let bridge_provider_remove = bridge_provider_remove
            .map_err(|error| anyhow::anyhow!("bridge provider remove failed: {error:?}"))?;
        let bridge_provider_remove_result = store
            .run_concurrent(async |accessor| {
                ops.operation()
                    .call_wait(accessor, bridge_provider_remove)
                    .await
            })
            .await??;
        let bridge_provider_remove_result = bridge_provider_remove_result
            .map_err(|error| anyhow::anyhow!("bridge provider remove wait failed: {error:?}"))?;
        assert_succeeded("bridge provider remove", bridge_provider_remove_result)?;
        let bridge_runtime_close = store
            .run_concurrent(async |accessor| {
                ops.runtime().call_close(accessor, bridge_runtime).await
            })
            .await??;
        let bridge_runtime_close = bridge_runtime_close
            .map_err(|error| anyhow::anyhow!("bridge runtime close failed: {error:?}"))?;
        let bridge_runtime_result = store
            .run_concurrent(async |accessor| {
                ops.operation()
                    .call_wait(accessor, bridge_runtime_close)
                    .await
            })
            .await??;
        let bridge_runtime_result = bridge_runtime_result
            .map_err(|error| anyhow::anyhow!("bridge runtime close wait failed: {error:?}"))?;
        assert_succeeded("bridge runtime close", bridge_runtime_result)?;
        if store.data().provider_starts != bridge_before_provider_starts + 1
            || store.data().consumer_starts != bridge_before_consumer_starts + 1
            || store.data().host_services_created != bridge_before_services_created + 1
            || store.data().host_services_dropped != bridge_before_services_dropped + 1
            || store.data().provider_services_dropped != bridge_before_provider_services_dropped + 1
        {
            bail!(
                "version bridge lifecycle is wrong: provider-starts={}/{}, consumer-starts={}/{}, services-created={}/{}, services-dropped={}/{}, provider-services-dropped={}/{}",
                store.data().provider_starts,
                bridge_before_provider_starts,
                store.data().consumer_starts,
                bridge_before_consumer_starts,
                store.data().host_services_created,
                bridge_before_services_created,
                store.data().host_services_dropped,
                bridge_before_services_dropped,
                store.data().provider_services_dropped,
                bridge_before_provider_services_dropped
            );
        }
        let bridge_consumer_starts_delta =
            store.data().consumer_starts - bridge_before_consumer_starts;
        let bridge_service_calls_delta = store.data().service_calls - bridge_before_calls;
        let bridge_last_echo = store.data().last_echo_result.clone();

        // Exercise the public reference-host API end to end.
        let mut api_host = crate::api::ReferenceHost::from_file(
            &component_path,
            crate::config::HostConfig::default(),
        )
        .await?;
        let api_definition = api_host
            .load_plugin(&std::fs::read(&plugin_path)?, 2)
            .await?;
        let api_runtime = api_host.create_runtime().await?;
        let api_root = api_host.root(api_runtime).await?;
        let (api_registration, api_start) =
            api_host.install(api_root, api_definition, "{}").await?;
        assert_succeeded("api plugin start", api_start)?;
        let api_remove = api_host.remove(api_registration).await?;
        assert_succeeded("api plugin remove", api_remove)?;
        let api_close = api_host.close_runtime(api_runtime).await?;
        assert_succeeded("api runtime close", api_close)?;
        if !api_host
            .diagnostics()
            .iter()
            .any(|event| event.starts_with("activation-started"))
        {
            bail!("the reference host API did not record activation diagnostics");
        }

        let limited_config = crate::config::HostConfig {
            fuel: Some(1_000_000_000),
            epoch_tick: Some(std::time::Duration::from_millis(100)),
            timeout: Some(std::time::Duration::from_secs(10)),
            limits: crate::config::ResourceLimits {
                memory_size: Some(256 * 1024 * 1024),
                instances: Some(16),
                tables: Some(16),
                memories: Some(16),
                ..Default::default()
            },
            ..Default::default()
        };
        let mut limited_host =
            crate::api::ReferenceHost::from_file(&component_path, limited_config).await?;
        let limited_definition = limited_host
            .load_plugin(&std::fs::read(&plugin_path)?, 1)
            .await?;
        let limited_runtime = limited_host.create_runtime().await?;
        let limited_root = limited_host.root(limited_runtime).await?;
        let (limited_registration, limited_start) = limited_host
            .install(limited_root, limited_definition, "{}")
            .await?;
        assert_succeeded("limited plugin start", limited_start)?;
        let limited_remove = limited_host.remove(limited_registration).await?;
        assert_succeeded("limited plugin remove", limited_remove)?;
        let limited_close = limited_host.close_runtime(limited_runtime).await?;
        assert_succeeded("limited runtime close", limited_close)?;

        if store.data().host_service_contexts_created != store.data().host_service_contexts_dropped
            || store.data().host_services_created != store.data().host_services_dropped
            || store.data().provider_services_dropped != store.data().host_services_dropped
            || store.data().host_contexts_created == 0
            || store.data().host_contexts_created != store.data().host_contexts_dropped
            || store.data().effects_created == 0
            || store.data().effects_created != store.data().effects_disposed
            || !store.data().effects.is_empty()
            || !store.data().child_install_operations.is_empty()
            || !store.data().pending_provider_service_drops.is_empty()
        {
            bail!(
                "resources were not released: service-contexts={}/{}, services={}/{}, provider-services-dropped={}, host-contexts={}/{}, pending={}",
                store.data().host_service_contexts_created,
                store.data().host_service_contexts_dropped,
                store.data().host_services_created,
                store.data().host_services_dropped,
                store.data().provider_services_dropped,
                store.data().host_contexts_created,
                store.data().host_contexts_dropped,
                store.data().pending_provider_service_drops.len()
            );
        }

        let mut unused_definition_reports = store.data().definition_unused.clone();
        unused_definition_reports.sort();
        unused_definition_reports.dedup();
        for (label, metadata) in [
            ("basic", &plugin_metadata),
            ("provider", &provider_metadata),
            ("consumer", &consumer_metadata),
            ("echo-v2-consumer", &echo_v2_consumer_metadata),
            ("optional-consumer", &optional_consumer_metadata),
            ("minimal", &minimal_metadata),
            ("no-start", &no_start_metadata),
            ("sender", &sender_metadata),
            ("receiver", &receiver_metadata),
        ] {
            if !unused_definition_reports
                .iter()
                .any(|identity| identity == &metadata.identity)
            {
                bail!(
                    "the core did not report the unused definition for {label}: reports={unused_definition_reports:?}"
                );
            }
        }

        if !store.data().definitions.is_empty()
            || !store.data().plugin_pools.is_empty()
            || !store.data().plugin_instances.is_empty()
            || !store.data().activations.is_empty()
            || store.data().released_definitions < 8
            || store.data().released_plugin_instances == 0
            || store.data().released_pool_instances == 0
            || store.data().supported_services_calls == 0
            || store.data().supported_events_calls == 0
        {
            bail!(
                "the host did not release definitions and instances: definitions={}, pools={}, instances={}, activations={}, released-definitions={}, released-instances={}, released-pool-instances={}, supported-services-calls={}, supported-events-calls={}",
                store.data().definitions.len(),
                store.data().plugin_pools.len(),
                store.data().plugin_instances.len(),
                store.data().activations.len(),
                store.data().released_definitions,
                store.data().released_plugin_instances,
                store.data().released_pool_instances,
                store.data().supported_services_calls,
                store.data().supported_events_calls
            );
        }

        println!(
            "runtime={runtime_id} root={root_id} child={child_id} registrations={registration_id},{second_registration_id} operation={close_id} starts={basic_starts} stops={basic_stops} cleanups={basic_cleanups} contexts={basic_contexts} instances={basic_instances} close={result:?}"
        );
        println!(
            "service provider-starts={} consumer-starts={} starts={service_starts} stops={service_stops} cleanups={service_cleanups} contexts={service_contexts} instances={service_instances} acquisitions={} calls={} service-contexts={}/{} services={}/{} provider-services-dropped={}",
            service_provider_starts,
            service_consumer_starts,
            service_acquisitions,
            service_calls,
            service_host_contexts_created,
            service_host_contexts_dropped,
            service_host_services_created,
            service_host_services_dropped,
            service_provider_services_dropped,
        );
        println!(
            "stop-retry starts={failure_starts} stops={failure_stops} cleanups={failure_cleanups} contexts={failure_contexts} instances={failure_instances}"
        );
        println!(
            "cleanup-retry starts={cleanup_starts} stops={cleanup_stops} cleanups={cleanup_cleanups} contexts={cleanup_contexts} instances={cleanup_instances}"
        );
        println!(
            "loader starts={loader_starts} stops={loader_stops} cleanups={loader_cleanups} contexts={loader_contexts} instances={loader_instances}"
        );
        println!(
            "minimal-lifecycle starts={minimal_starts} stops={minimal_stops} cleanups={minimal_cleanups} contexts={minimal_contexts} instances={minimal_instances}"
        );
        println!(
            "no-start starts={no_start_starts} stops={no_start_stops} cleanups={no_start_cleanups} contexts={no_start_contexts} instances={no_start_instances}"
        );
        println!(
            "event handlers={} order=priority,registration",
            event_dispatches.len()
        );
        println!(
            "event-scope-isolated handlers={}",
            isolated_event_dispatches.len()
        );
        println!(
            "bail handlers={} decisions={:?}",
            bail_dispatches.len(),
            decision_results
        );
        println!(
            "serial handlers={} decisions={:?}",
            serial_dispatches.len(),
            serial_decision_results
        );
        println!("parallel handlers={}", parallel_dispatches.len());
        println!("waterfall handlers={}", waterfall_dispatches.len());
        println!(
            "optional-consumer starts={} acquisitions={} calls={} provider-starts={} last-echo={:?}",
            optional_consumer_starts_result,
            optional_acquisitions_result,
            optional_calls_result,
            optional_provider_starts_result,
            optional_last_echo_result
        );
        println!(
            "cleanup-acquisition acquisitions={} calls={} last-echo={:?}",
            cleanup_acquisition_delta, cleanup_calls_delta, cleanup_last_echo_result
        );
        println!(
            "effects created={} disposed={}",
            effect_created_delta, effect_disposed_delta
        );
        println!(
            "children starts={} stops={} cleanups={}",
            child_starts_delta, child_stops_delta, child_cleanups_delta
        );
        println!(
            "future-stream starts={} cleanups={}",
            async_starts_delta, async_cleanups_delta
        );
        println!(
            "version-bridge consumer-starts={} calls={} last-echo={:?}",
            bridge_consumer_starts_delta, bridge_service_calls_delta, bridge_last_echo
        );
        println!(
            "definition-unused-notices={} released-definitions={} released-instances={} released-pool-instances={}",
            unused_definition_reports.len(),
            store.data().released_definitions,
            store.data().released_plugin_instances,
            store.data().released_pool_instances
        );
        println!(
            "supported-contracts services={} events={}",
            store.data().supported_services_calls,
            store.data().supported_events_calls
        );
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_wit_interface_names() {
        assert_eq!(
            parse_wit_name("test:echo/client@0.1.0"),
            Some((
                "test:echo".to_string(),
                "client".to_string(),
                Some("0.1.0".to_string())
            ))
        );
        assert_eq!(parse_wit_name("start"), None);
    }

    #[test]
    fn compares_compatible_service_versions() {
        assert!(compatible_version("0.1.0", "0.1.0"));
        assert!(compatible_version("0.1.9", "0.1.0"));
        assert!(!compatible_version("0.2.0", "0.1.0"));
        assert!(compatible_version("1.4.0", "1.2.0"));
        assert!(!compatible_version("2.0.0", "1.2.0"));
        assert!(!compatible_version("invalid", "1.2.0"));
    }

    #[test]
    fn rejects_unsupported_service_versions() {
        let config = HostConfig::default();
        assert!(service_contract_version(&config, "test:echo", "service", Some("0.1.0")).is_ok());
        assert!(service_contract_version(&config, "test:echo", "service", Some("0.2.0")).is_ok());
        assert!(service_contract_version(&config, "test:echo", "service", Some("0.3.0")).is_err());
        assert!(service_contract_version(&config, "test:echo", "service", Some("1.0.0")).is_err());
        assert!(service_contract_version(&config, "test:echo", "service", None).is_err());
    }

    #[test]
    fn respects_configured_contract_allowlist() {
        let config = HostConfig {
            allowed_services: vec![config::ContractVersion::service(
                "test:echo",
                "service",
                "0.1.0",
            )],
            allowed_events: vec![config::ContractVersion::event(
                "test:tick-events",
                "tick",
                "0.1.0",
                "emit",
            )],
            ..HostConfig::default()
        };
        assert!(service_contract_version(&config, "test:echo", "provider", Some("0.1.0")).is_ok());
        assert!(service_contract_version(&config, "test:echo", "client", Some("0.1.0")).is_ok());
        assert!(service_contract_version(&config, "test:echo", "service", Some("0.2.0")).is_err());
        assert!(event_contract_version(&config, "test:tick-events", "tick", Some("0.1.0")).is_ok());
        assert!(
            event_contract_version(&config, "test:tick-events", "tick-handler", Some("0.1.0"))
                .is_ok()
        );
        assert!(
            event_contract_version(&config, "test:tick-events", "tick-bail", Some("0.1.0"))
                .is_err()
        );
    }

    #[test]
    fn builds_resource_limits_from_config() {
        let limits = config::ResourceLimits {
            memory_size: Some(1 << 20),
            instances: Some(2),
            ..Default::default()
        };
        let _ = limits.store_limits();
    }
}
