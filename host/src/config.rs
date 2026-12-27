use std::path::PathBuf;
use std::time::Duration;

use wasmtime::{Config, Engine, StoreLimits, StoreLimitsBuilder};
use wasmtime_wasi::FsPerms;
use wasmtime_wasi::WasiCtx;
use wasmtime_wasi::WasiCtxBuilder;

/// Runtime configuration for the reference host.
#[derive(Clone, Debug, Default)]
pub struct HostConfig {
    pub wasi: WasiPolicy,
    pub limits: ResourceLimits,
    /// Fuel budget for the whole store. `None` leaves fuel disabled.
    pub fuel: Option<u64>,
    /// Interval at which the host advances the engine epoch. `None` leaves
    /// epoch interruption disabled.
    pub epoch_tick: Option<Duration>,
    /// Maximum time for one host operation when epoch interruption is enabled.
    pub timeout: Option<Duration>,
    /// Allowed service contracts, matched by package, interface and version.
    pub allowed_services: Vec<ContractVersion>,
    /// Allowed event contracts, matched by package, interface and version.
    pub allowed_events: Vec<ContractVersion>,
}

#[derive(Clone, Debug, Default)]
pub struct ContractVersion {
    pub package: String,
    pub interface: String,
    pub version: String,
    /// Event mode for event contracts. `None` for service contracts.
    pub mode: Option<String>,
}

impl ContractVersion {
    pub fn service(package: &str, interface: &str, version: &str) -> Self {
        Self {
            package: package.to_string(),
            interface: interface.to_string(),
            version: version.to_string(),
            mode: None,
        }
    }

    pub fn event(package: &str, interface: &str, version: &str, mode: &str) -> Self {
        Self {
            package: package.to_string(),
            interface: interface.to_string(),
            version: version.to_string(),
            mode: Some(mode.to_string()),
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct WasiPolicy {
    pub inherit_env: bool,
    pub inherit_args: bool,
    pub inherit_stdio: bool,
    pub preopen_dirs: Vec<PreopenDir>,
}

#[derive(Clone, Debug)]
pub struct PreopenDir {
    pub host_path: PathBuf,
    pub guest_path: String,
    pub read_write: bool,
}

#[derive(Clone, Debug, Default)]
pub struct ResourceLimits {
    pub memory_size: Option<usize>,
    pub table_elements: Option<usize>,
    pub instances: Option<usize>,
    pub tables: Option<usize>,
    pub memories: Option<usize>,
    pub trap_on_grow_failure: bool,
}

impl ResourceLimits {
    pub fn store_limits(&self) -> StoreLimits {
        let mut builder = StoreLimitsBuilder::new();
        if let Some(limit) = self.memory_size {
            builder = builder.memory_size(limit);
        }
        if let Some(limit) = self.table_elements {
            builder = builder.table_elements(limit);
        }
        if let Some(limit) = self.instances {
            builder = builder.instances(limit);
        }
        if let Some(limit) = self.tables {
            builder = builder.tables(limit);
        }
        if let Some(limit) = self.memories {
            builder = builder.memories(limit);
        }
        builder
            .trap_on_grow_failure(self.trap_on_grow_failure)
            .build()
    }
}

pub fn build_engine(config: &HostConfig) -> anyhow::Result<Engine> {
    let mut engine_config = Config::new();
    engine_config.wasm_component_model(true);
    engine_config.wasm_component_model_async(true);
    engine_config.concurrency_support(true);
    if config.fuel.is_some() {
        engine_config.consume_fuel(true);
    }
    if config.epoch_tick.is_some() {
        engine_config.epoch_interruption(true);
    }
    Ok(Engine::new(&engine_config)?)
}

pub fn build_wasi_ctx(policy: &WasiPolicy) -> anyhow::Result<WasiCtx> {
    let mut builder = WasiCtxBuilder::new();
    if policy.inherit_env {
        builder.inherit_env();
    }
    if policy.inherit_args {
        builder.inherit_args();
    }
    if policy.inherit_stdio {
        builder.inherit_stdio();
    }
    for dir in &policy.preopen_dirs {
        builder.preopened_dir(
            &dir.host_path,
            &dir.guest_path,
            if dir.read_write {
                FsPerms::ReadWrite
            } else {
                FsPerms::ReadOnly
            },
        )?;
    }
    Ok(builder.build())
}

/// Diagnostics recorded by the host for operators and tests.
#[derive(Clone, Debug, Default)]
pub struct Diagnostics {
    events: Vec<String>,
    limit: usize,
}

impl Diagnostics {
    pub fn new(limit: usize) -> Self {
        Self {
            events: Vec::new(),
            limit,
        }
    }

    pub fn record(&mut self, event: impl Into<String>) {
        if self.events.len() < self.limit {
            self.events.push(event.into());
        }
    }

    pub fn events(&self) -> &[String] {
        &self.events
    }
}
