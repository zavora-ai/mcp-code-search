mod server;
mod store;

use rmcp::{ServiceExt, transport::stdio};
use server::CodeSearchServer;
use store::CodeSearchStore;
use std::sync::Arc;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt().with_env_filter(tracing_subscriber::EnvFilter::from_default_env().add_directive("info".parse().unwrap())).init();
    let workspace = std::env::var("CODE_SEARCH_WORKSPACE")
        .unwrap_or_else(|_| std::env::current_dir().unwrap().to_string_lossy().to_string());
    let store = Arc::new(CodeSearchStore::new(workspace));
    let server = CodeSearchServer { store };
    let service = server.serve(stdio()).await?;
    service.waiting().await?;
    Ok(())
}
