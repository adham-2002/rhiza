use rmcp::handler::server::router::tool::ToolRouter;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::{CallToolResult, ContentBlock, ServerCapabilities, ServerConfig};
use rmcp::{ErrorData as McpError, ServerHandler, tool, tool_handler, tool_router};
use schemars::JsonSchema;
use serde::Deserialize;
use spidergit_application::readonly::ReadOnlyMcpService;
use std::sync::Arc;

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ListProjectsParams {
    pub workspace_id: Option<String>,
    pub limit: Option<u32>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct GetStatusParams {
    pub checkout_id: String,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct GetDetailParams {
    pub checkout_id: String,
    pub section: String,
    pub limit: Option<u32>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ScanNowParams {
    pub workspace_id: String,
}

#[derive(Clone)]
pub struct SpiderGitMcpServer {
    service: Arc<ReadOnlyMcpService>,
    tool_router: ToolRouter<Self>,
}

/// Every tool below offloads its (synchronous, Git-subprocess-invoking) work to
/// `tokio::task::spawn_blocking` rather than running it directly in the `async fn` — otherwise a
/// single slow `get_status`/`get_detail`/`scan_now` call stalls the stdio transport for every
/// concurrent tool call sharing this process's tokio runtime.
fn blocking_task_failed_message() -> String {
    "Internal error: the request task ended unexpectedly.".to_string()
}

#[tool_router]
impl SpiderGitMcpServer {
    pub fn new(service: Arc<ReadOnlyMcpService>) -> Self {
        Self {
            service,
            tool_router: Self::tool_router(),
        }
    }

    #[tool(description = "List approved local SpiderGit projects with compact status counts.")]
    async fn list_projects(
        &self,
        Parameters(params): Parameters<ListProjectsParams>,
    ) -> Result<CallToolResult, McpError> {
        let limit = params.limit.unwrap_or(20);
        match self
            .service
            .list_projects(params.workspace_id.as_deref(), limit)
        {
            Ok(items) => {
                let json = serde_json::to_string(&items).unwrap_or_else(|_| "[]".to_string());
                Ok(CallToolResult::success(vec![ContentBlock::text(json)]))
            }
            Err(err) => Ok(CallToolResult::error(vec![ContentBlock::text(
                err.safe_message,
            )])),
        }
    }

    #[tool(description = "Get live read-only Git status for an approved checkout ID.")]
    async fn get_status(
        &self,
        Parameters(params): Parameters<GetStatusParams>,
    ) -> Result<CallToolResult, McpError> {
        let service = Arc::clone(&self.service);
        let result =
            tokio::task::spawn_blocking(move || service.get_status(&params.checkout_id)).await;
        Ok(match result {
            Ok(Ok(status)) => {
                let json = serde_json::to_string(&status).unwrap_or_else(|_| "{}".to_string());
                CallToolResult::success(vec![ContentBlock::text(json)])
            }
            Ok(Err(err)) => CallToolResult::error(vec![ContentBlock::text(err.safe_message)]),
            Err(_) => {
                CallToolResult::error(vec![ContentBlock::text(blocking_task_failed_message())])
            }
        })
    }

    #[tool(description = "Get bounded changes or commit history for an approved checkout ID.")]
    async fn get_detail(
        &self,
        Parameters(params): Parameters<GetDetailParams>,
    ) -> Result<CallToolResult, McpError> {
        let limit = params.limit.unwrap_or(10);
        let service = Arc::clone(&self.service);
        let result = tokio::task::spawn_blocking(move || {
            service.get_detail(&params.checkout_id, &params.section, limit)
        })
        .await;
        Ok(match result {
            Ok(Ok(detail)) => {
                let json = serde_json::to_string(&detail).unwrap_or_else(|_| "{}".to_string());
                CallToolResult::success(vec![ContentBlock::text(json)])
            }
            Ok(Err(err)) => CallToolResult::error(vec![ContentBlock::text(err.safe_message)]),
            Err(_) => {
                CallToolResult::error(vec![ContentBlock::text(blocking_task_failed_message())])
            }
        })
    }

    #[tool(
        description = "Run ephemeral read-only status scans across up to 27 approved checkouts."
    )]
    async fn scan_now(
        &self,
        Parameters(params): Parameters<ScanNowParams>,
    ) -> Result<CallToolResult, McpError> {
        let service = Arc::clone(&self.service);
        let result =
            tokio::task::spawn_blocking(move || service.scan_now(&params.workspace_id)).await;
        Ok(match result {
            Ok(Ok(results)) => {
                let json = serde_json::to_string(&results).unwrap_or_else(|_| "[]".to_string());
                CallToolResult::success(vec![ContentBlock::text(json)])
            }
            Ok(Err(err)) => CallToolResult::error(vec![ContentBlock::text(err.safe_message)]),
            Err(_) => {
                CallToolResult::error(vec![ContentBlock::text(blocking_task_failed_message())])
            }
        })
    }
}

#[tool_handler(router = self.tool_router)]
impl ServerHandler for SpiderGitMcpServer {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;
    use std::path::PathBuf;

    #[test]
    fn mcp_server_registers_exactly_four_readonly_tools() {
        let svc = Arc::new(ReadOnlyMcpService::new(
            PathBuf::from("nonexistent.sqlite"),
            HashSet::new(),
        ));
        let server = SpiderGitMcpServer::new(svc);
        let tools = server.tool_router.list_all();
        let mut names: Vec<String> = tools.into_iter().map(|t| t.name.to_string()).collect();
        names.sort();
        assert_eq!(
            names,
            vec!["get_detail", "get_status", "list_projects", "scan_now"]
        );
    }
}
