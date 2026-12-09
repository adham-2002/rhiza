mod tools;

use rmcp::ServiceExt;
use spidergit_application::readonly::ReadOnlyMcpService;
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::Arc;
use tools::SpiderGitMcpServer;

fn default_catalog_path() -> PathBuf {
    if let Ok(path) = std::env::var("SPIDERGIT_CATALOG_PATH") {
        return PathBuf::from(path);
    }
    if let Ok(local_app_data) = std::env::var("LOCALAPPDATA") {
        return PathBuf::from(local_app_data)
            .join("SpiderGit")
            .join("catalog.sqlite");
    }
    std::env::temp_dir()
        .join("SpiderGit")
        .join("catalog.sqlite")
}

fn allowed_workspaces_from_env() -> HashSet<String> {
    std::env::var("SPIDERGIT_MCP_WORKSPACES")
        .unwrap_or_default()
        .split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .collect()
}

#[tokio::main]
async fn main() {
    let service = Arc::new(ReadOnlyMcpService::new(
        default_catalog_path(),
        allowed_workspaces_from_env(),
    ));
    let server = SpiderGitMcpServer::new(service);
    let transport = rmcp::transport::stdio();

    match server.serve(transport).await {
        Ok(running) => {
            if let Err(err) = running.waiting().await {
                eprintln!("spidergit-mcp stopped with error: {err}");
                std::process::exit(1);
            }
        }
        Err(err) => {
            eprintln!("spidergit-mcp failed to start: {err}");
            std::process::exit(1);
        }
    }
}
