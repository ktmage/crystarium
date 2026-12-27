use std::path::Path;

use anyhow::Result;
use sha2::Digest;
use wasmtime::component::{Component, Resource, ResourceAny};
use wasmtime::{Engine, Store};

use crate::config::{self, HostConfig};
use crate::{
    Core, HostDefinition, HostState, PluginFactory, PluginKind, configure_store,
    describe_component, ensure_definition, spawn_epoch_ticker,
};

/// A reference host that owns the core component and its store.
pub struct ReferenceHost {
    pub store: Store<HostState>,
    pub instance: Core,
    pub ops: crate::exports::crystarium::core::operations::Guest,
    pub engine: Engine,
    pub config: HostConfig,
    factories: std::collections::HashMap<String, PluginFactory>,
}

impl ReferenceHost {
    /// Creates a host from an already compiled core component.
    pub async fn new(core_component: Component, config: HostConfig) -> Result<Self> {
        let engine = config::build_engine(&config)?;
        Self::with_engine(engine, core_component, config).await
    }

    /// Creates a host using an existing engine and compiled core component.
    pub async fn with_engine(
        engine: Engine,
        core_component: Component,
        config: HostConfig,
    ) -> Result<Self> {
        let mut store = Store::new(&engine, HostState::new(config.clone())?);
        configure_store(&mut store, &config)?;
        if let Some(task) = spawn_epoch_ticker(&engine, &config) {
            store.data_mut().epoch_task = Some(task);
        }
        let mut linker = wasmtime::component::Linker::<HostState>::new(&engine);
        crate::crystarium::runtime::definition::add_to_linker::<HostState, HostState>(
            &mut linker,
            |state| state,
        )?;
        crate::crystarium::runtime::host::add_to_linker::<HostState, HostState>(
            &mut linker,
            |state| state,
        )?;
        wasmtime_wasi::p2::add_to_linker_async(&mut linker)?;
        let instance = Core::instantiate_async(&mut store, &core_component, &linker).await?;
        let ops = instance.crystarium_core_operations().clone();
        store.data_mut().core_host = Some(instance.crystarium_core_host().clone());
        store.data_mut().core_context_guest = Some(instance.crystarium_plugin_context().clone());
        store.data_mut().core_plugin_types = Some(instance.crystarium_plugin_types().clone());
        store.data_mut().core_operations = Some(ops.clone());
        Ok(Self {
            store,
            instance,
            ops,
            engine,
            config,
            factories: std::collections::HashMap::new(),
        })
    }

    /// Creates a host by loading the core component from a file.
    pub async fn from_file(core_path: impl AsRef<Path>, config: HostConfig) -> Result<Self> {
        let engine = config::build_engine(&config)?;
        let core_component = Component::from_file(&engine, core_path)?;
        Self::with_engine(engine, core_component, config).await
    }

    /// Loads a plugin component and creates its definition resource.
    pub async fn load_plugin(
        &mut self,
        bytes: &[u8],
        pool_size: usize,
    ) -> Result<Resource<HostDefinition>> {
        let identity = hex::encode(sha2::Sha256::digest(bytes));
        let component = Component::new(&self.engine, bytes)?;
        let metadata =
            describe_component(&self.engine, &component, identity.clone(), &self.config)?;
        let kind = detect_plugin_kind(&metadata);
        let linker = build_plugin_linker(&self.engine, kind)?;
        self.factories.insert(
            identity.clone(),
            PluginFactory {
                kind,
                component,
                linker,
                pool_size,
            },
        );
        let rep = ensure_definition(&mut self.store, &self.factories, &metadata).await?;
        Ok(Resource::<HostDefinition>::new_borrow(rep))
    }

    /// Creates a new runtime and returns its resource.
    pub async fn create_runtime(&mut self) -> Result<ResourceAny> {
        let ops = self.ops.clone();
        let runtime = self
            .store
            .run_concurrent(async |accessor| ops.call_create_runtime(accessor).await)
            .await??;
        Ok(runtime)
    }

    /// Returns the root scope of a runtime.
    pub async fn root(&mut self, runtime: ResourceAny) -> Result<ResourceAny> {
        let ops = self.ops.clone();
        ops.runtime()
            .call_root(&mut self.store, runtime)
            .await
            .map_err(|error| anyhow::anyhow!("runtime root failed: {error:?}"))
    }

    /// Closes a runtime and waits for the close operation.
    pub async fn close_runtime(
        &mut self,
        runtime: ResourceAny,
    ) -> Result<crate::exports::crystarium::core::operations::OperationResult> {
        let ops = self.ops.clone();
        let close = self
            .store
            .run_concurrent(async |accessor| ops.runtime().call_close(accessor, runtime).await)
            .await??;
        let close = close.map_err(|error| anyhow::anyhow!("runtime close failed: {error:?}"))?;
        let result = self.wait(close).await;
        self.store
            .run_concurrent(async |accessor| close.resource_drop_concurrent(accessor).await)
            .await??;
        result
    }

    /// Installs a plugin and waits for the start operation.
    pub async fn install(
        &mut self,
        scope: ResourceAny,
        definition: Resource<HostDefinition>,
        config: &str,
    ) -> Result<(
        ResourceAny,
        crate::exports::crystarium::core::operations::OperationResult,
    )> {
        let ops = self.ops.clone();
        let config = config.to_string();
        let result = self
            .store
            .run_concurrent(async |accessor| {
                ops.scope()
                    .call_install(accessor, scope, definition, config)
                    .await
            })
            .await??;
        let (registration, operation) =
            result.map_err(|error| anyhow::anyhow!("install failed: {error:?}"))?;
        let outcome = self.wait(operation).await?;
        Ok((registration, outcome))
    }

    /// Updates a registration and waits for the operation.
    pub async fn update(
        &mut self,
        registration: ResourceAny,
        definition: Resource<HostDefinition>,
        config: &str,
    ) -> Result<crate::exports::crystarium::core::operations::OperationResult> {
        let ops = self.ops.clone();
        let config = config.to_string();
        let result = self
            .store
            .run_concurrent(async |accessor| {
                ops.registration()
                    .call_update(accessor, registration, definition, config)
                    .await
            })
            .await??;
        let operation = result.map_err(|error| anyhow::anyhow!("update failed: {error:?}"))?;
        self.wait(operation).await
    }

    /// Removes a registration and waits for the operation.
    pub async fn remove(
        &mut self,
        registration: ResourceAny,
    ) -> Result<crate::exports::crystarium::core::operations::OperationResult> {
        let ops = self.ops.clone();
        let result = self
            .store
            .run_concurrent(async |accessor| {
                ops.registration().call_remove(accessor, registration).await
            })
            .await??;
        let operation = result.map_err(|error| anyhow::anyhow!("remove failed: {error:?}"))?;
        self.wait(operation).await
    }

    /// Retries a failed registration and waits for the operation.
    pub async fn retry(
        &mut self,
        registration: ResourceAny,
    ) -> Result<crate::exports::crystarium::core::operations::OperationResult> {
        let ops = self.ops.clone();
        let result = self
            .store
            .run_concurrent(async |accessor| {
                ops.registration().call_retry(accessor, registration).await
            })
            .await??;
        let operation = result.map_err(|error| anyhow::anyhow!("retry failed: {error:?}"))?;
        self.wait(operation).await
    }

    /// Retries a failed stop and waits for the operation.
    pub async fn retry_stop(
        &mut self,
        registration: ResourceAny,
    ) -> Result<crate::exports::crystarium::core::operations::OperationResult> {
        let ops = self.ops.clone();
        let result = self
            .store
            .run_concurrent(async |accessor| {
                ops.registration()
                    .call_retry_stop(accessor, registration)
                    .await
            })
            .await??;
        let operation = result.map_err(|error| anyhow::anyhow!("retry_stop failed: {error:?}"))?;
        self.wait(operation).await
    }

    /// Reads the current snapshot of a registration.
    pub async fn snapshot(
        &mut self,
        registration: ResourceAny,
    ) -> Result<crate::exports::crystarium::core::operations::Snapshot> {
        let ops = self.ops.clone();
        ops.registration()
            .call_snapshot(&mut self.store, registration)
            .await
            .map_err(|error| anyhow::anyhow!("snapshot failed: {error:?}"))
    }

    /// Waits for an operation resource.
    pub async fn wait(
        &mut self,
        operation: ResourceAny,
    ) -> Result<crate::exports::crystarium::core::operations::OperationResult> {
        let ops = self.ops.clone();
        let result = self
            .store
            .run_concurrent(async |accessor| ops.operation().call_wait(accessor, operation).await)
            .await??;
        result.map_err(|error| anyhow::anyhow!("wait failed: {error:?}"))
    }

    /// Returns diagnostics recorded by the host.
    pub fn diagnostics(&self) -> &[String] {
        self.store.data().diagnostics()
    }
}

fn detect_plugin_kind(metadata: &crate::ComponentMetadata) -> PluginKind {
    let provides_echo = metadata
        .provides
        .iter()
        .any(|service| service.id.package_name == "test:echo");
    let requires_echo = metadata
        .requires
        .iter()
        .any(|requirement| requirement.service.id.package_name == "test:echo");
    if provides_echo {
        PluginKind::Provider
    } else if requires_echo
        && metadata
            .requires
            .iter()
            .any(|requirement| requirement.service.version == "0.2.0")
    {
        PluginKind::ConsumerV2
    } else if metadata
        .requires
        .iter()
        .any(|requirement| requirement.required)
    {
        PluginKind::Consumer
    } else if metadata
        .requires
        .iter()
        .any(|requirement| !requirement.required)
    {
        PluginKind::OptionalConsumer
    } else if !metadata.event_exports.is_empty() {
        PluginKind::Receiver
    } else if !metadata.event_imports.is_empty() {
        PluginKind::Sender
    } else if !metadata.lifecycle.start {
        PluginKind::NoStart
    } else if !metadata.lifecycle.stop
        && !metadata.lifecycle.cleanup
        && !metadata.lifecycle.validate
    {
        PluginKind::Minimal
    } else {
        PluginKind::Basic
    }
}

fn build_plugin_linker(
    engine: &Engine,
    kind: PluginKind,
) -> Result<wasmtime::component::Linker<HostState>> {
    let mut linker = wasmtime::component::Linker::<HostState>::new(engine);
    match kind {
        PluginKind::Basic => crate::plugin_bindings::Plugin::add_to_linker::<HostState, HostState>(
            &mut linker,
            |state| state,
        )?,
        PluginKind::Provider => crate::provider_bindings::ProviderPlugin::add_to_linker::<
            HostState,
            HostState,
        >(&mut linker, |state| state)?,
        PluginKind::Consumer => crate::consumer_bindings::ConsumerPlugin::add_to_linker::<
            HostState,
            HostState,
        >(&mut linker, |state| state)?,
        PluginKind::ConsumerV2 => crate::echo_v2_bindings::ConsumerPlugin::add_to_linker::<
            HostState,
            HostState,
        >(&mut linker, |state| state)?,
        PluginKind::OptionalConsumer => {
            crate::optional_consumer_bindings::OptionalConsumerPlugin::add_to_linker::<
                HostState,
                HostState,
            >(&mut linker, |state| state)?
        }
        PluginKind::Minimal => crate::minimal_bindings::PluginMinimal::add_to_linker::<
            HostState,
            HostState,
        >(&mut linker, |state| state)?,
        PluginKind::NoStart => crate::nostart_bindings::PluginNoStart::add_to_linker::<
            HostState,
            HostState,
        >(&mut linker, |state| state)?,
        PluginKind::Sender => crate::sender_bindings::SenderPlugin::add_to_linker::<
            HostState,
            HostState,
        >(&mut linker, |state| state)?,
        PluginKind::Receiver => crate::receiver_bindings::ReceiverPlugin::add_to_linker::<
            HostState,
            HostState,
        >(&mut linker, |state| state)?,
    }
    wasmtime_wasi::p2::add_to_linker_async(&mut linker)?;
    Ok(linker)
}
