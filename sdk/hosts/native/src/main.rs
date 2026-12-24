use anyhow::{bail, Context, Result};
use std::fs;
use std::os::unix::fs::symlink;
use tempfile::TempDir;
use wasmtime::component::{Component, Linker, ResourceTable};
use wasmtime::{Config, Engine, Store};
use wasmtime_wasi::{FsPerms, WasiCtx, WasiCtxView, WasiView};

const APP_WASM: &[u8] = include_bytes!("../../../.build/wasm-only/app.wasm");
const EXPECTED_TEXT: &str = "Crystariumからこんにちは。\nRust / TypeScript / Python\n";

struct HostState {
    wasi: WasiCtx,
    table: ResourceTable,
}

impl WasiView for HostState {
    fn ctx(&mut self) -> WasiCtxView<'_> {
        WasiCtxView {
            ctx: &mut self.wasi,
            table: &mut self.table,
        }
    }
}

fn main() -> Result<()> {
    let component_path = match std::env::args().nth(1) {
        None => None,
        Some(flag) if flag == "--component" => Some(
            std::env::args()
                .nth(2)
                .context("--component requires a Component path")?,
        ),
        Some(other) => bail!("unexpected argument: {other}"),
    };
    let component_bytes = match component_path {
        Some(path) => fs::read(&path).with_context(|| format!("read component {path}"))?,
        None => APP_WASM.to_vec(),
    };

    let directory = TempDir::new().context("create workspace directory")?;
    let workspace = directory.path().join("workspace");
    fs::create_dir(&workspace).context("create /workspace")?;
    fs::write(workspace.join("note.txt"), EXPECTED_TEXT).context("write note.txt")?;
    fs::write(workspace.join("other.txt"), "outside the provider allowlist").context("write other.txt")?;
    let secret = directory.path().join("secret.txt");
    fs::write(&secret, "outside the granted workspace").context("write secret.txt")?;
    symlink(&secret, workspace.join("outside-link.txt")).context("create outside-link.txt")?;

    let mut builder = WasiCtx::builder();
    builder
        .preopened_dir(&workspace, "/workspace", FsPerms::ReadOnly)
        .map_err(|error| anyhow::anyhow!("preopen /workspace: {error:?}"))?;
    let state = HostState {
        wasi: builder.build(),
        table: ResourceTable::new(),
    };

    let mut config = Config::new();
    config.wasm_component_model(true);
    let engine = Engine::new(&config).map_err(|error| anyhow::anyhow!("create Wasmtime engine: {error:?}"))?;
    let component = Component::from_binary(&engine, &component_bytes)
        .map_err(|error| anyhow::anyhow!("load component: {error:?}"))?;
    let mut linker = Linker::new(&engine);
    wasmtime_wasi::p2::add_to_linker_sync(&mut linker)
        .map_err(|error| anyhow::anyhow!("link WASI preview 2: {error:?}"))?;

    let mut store = Store::new(&engine, state);
    let instance = linker
        .instantiate(&mut store, &component)
        .map_err(|error| anyhow::anyhow!("instantiate embedded component: {error:?}"))?;
    let run = instance
        .get_typed_func::<(), (String,)>(&mut store, "run")
        .map_err(|error| anyhow::anyhow!("find run export: {error:?}"))?;
    let (report,) = run
        .call(&mut store, ())
        .map_err(|error| anyhow::anyhow!("call run: {error:?}"))?;
    println!("{report}");
    Ok(())
}
