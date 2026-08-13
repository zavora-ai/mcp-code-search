use adk_mcp_sdk::{HealthCheck, HealthStatus};
use rmcp::{handler::server::wrapper::Parameters, schemars, tool, tool_router};
use serde::Deserialize;
use std::sync::Arc;
use crate::store::CodeSearchStore;

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct SemanticCodeSearchInput {
    pub query: String,
    pub path: Option<String>,
    pub language: Option<String>,
    #[serde(default = "default_limit")]
    pub limit: usize,
}
fn default_limit() -> usize { 10 }

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct SymbolLookupInput {
    pub symbol: String,
    pub path: Option<String>,
    pub kind: Option<String>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct FindReferencesInput {
    pub symbol: String,
    pub path: Option<String>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct GetCallGraphInput {
    pub function: String,
    pub path: Option<String>,
    pub depth: Option<u32>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct GetDependencyGraphInput {
    pub path: String,
    pub depth: Option<u32>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct GetCodeownersInput {
    pub path: String,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct BuildContextPackInput {
    pub paths: Vec<String>,
    pub include_dependencies: Option<bool>,
    pub include_tests: Option<bool>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct ExplainSymbolInput {
    pub symbol: String,
    pub path: Option<String>,
}

#[derive(Clone)]
pub struct CodeSearchServer {
    pub store: Arc<CodeSearchStore>,
}

#[tool_router]
impl CodeSearchServer {
    #[tool(description = "Semantic code search — find code by meaning, not just text matching")]
    async fn semantic_code_search(&self, Parameters(i): Parameters<SemanticCodeSearchInput>) -> String {
        let results = self.store.semantic_search(&i.query, i.path.as_deref(), i.language.as_deref(), i.limit);
        serde_json::to_string_pretty(&results).unwrap()
    }

    #[tool(description = "Look up a symbol definition (function, struct, trait, const, type)")]
    async fn symbol_lookup(&self, Parameters(i): Parameters<SymbolLookupInput>) -> String {
        let results = self.store.symbol_lookup(&i.symbol, i.path.as_deref(), i.kind.as_deref());
        serde_json::to_string_pretty(&results).unwrap()
    }

    #[tool(description = "Find all references to a symbol across the codebase")]
    async fn find_references(&self, Parameters(i): Parameters<FindReferencesInput>) -> String {
        let results = self.store.find_references(&i.symbol, i.path.as_deref());
        serde_json::to_string_pretty(&results).unwrap()
    }

    #[tool(description = "Get the call graph for a function (who calls it, what it calls)")]
    async fn get_call_graph(&self, Parameters(i): Parameters<GetCallGraphInput>) -> String {
        let graph = self.store.get_call_graph(&i.function, i.path.as_deref(), i.depth.unwrap_or(2));
        serde_json::to_string_pretty(&graph).unwrap()
    }

    #[tool(description = "Get the dependency graph for a module or crate")]
    async fn get_dependency_graph(&self, Parameters(i): Parameters<GetDependencyGraphInput>) -> String {
        let graph = self.store.get_dependency_graph(&i.path, i.depth.unwrap_or(2));
        serde_json::to_string_pretty(&graph).unwrap()
    }

    #[tool(description = "Get CODEOWNERS for a file or directory path")]
    async fn get_codeowners(&self, Parameters(i): Parameters<GetCodeownersInput>) -> String {
        let owners = self.store.get_codeowners(&i.path);
        serde_json::to_string_pretty(&owners).unwrap()
    }

    #[tool(description = "Build a context pack — gather related files, dependencies, and tests for a set of paths")]
    async fn build_context_pack(&self, Parameters(i): Parameters<BuildContextPackInput>) -> String {
        let pack = self.store.build_context_pack(&i.paths, i.include_dependencies.unwrap_or(true), i.include_tests.unwrap_or(true));
        serde_json::to_string_pretty(&pack).unwrap()
    }

    #[tool(description = "Explain a symbol — definition, signature, doc comments, usage count, and location")]
    async fn explain_symbol(&self, Parameters(i): Parameters<ExplainSymbolInput>) -> String {
        let explanation = self.store.explain_symbol(&i.symbol, i.path.as_deref());
        serde_json::to_string_pretty(&explanation).unwrap()
    }
}

#[async_trait::async_trait]
impl HealthCheck for CodeSearchServer {
    async fn check_health(&self) -> HealthStatus {
        HealthStatus {
            healthy: true,
            message: Some("operational".into()),
            latency_ms: Some(1),
        }
    }
}

adk_mcp_sdk::mcp_2026_server! {
    server: CodeSearchServer,
    task_tools: ["build_context_pack"],
    approval_tools: [],
    cache_ttl_ms: 60_000,
}
