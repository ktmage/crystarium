use anyhow::Result;

#[tokio::main]
async fn main() -> Result<()> {
    crystarium_host::scenario::run(std::env::args().skip(1).collect()).await
}
