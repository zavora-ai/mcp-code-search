use serde_json::{json, Value};
use std::process::Command;

pub struct CodeSearchStore {
    pub workspace: String,
}

impl CodeSearchStore {
    pub fn new(workspace: String) -> Self {
        Self { workspace }
    }

    fn run_grep(&self, pattern: &str, path: Option<&str>, extra_args: &[&str]) -> Vec<Value> {
        let search_path = path.unwrap_or(&self.workspace);
        let mut cmd = Command::new("grep");
        cmd.args(["-rn", "--include=*.rs", "--include=*.ts", "--include=*.py", "--include=*.go", "--include=*.java", "--include=*.js"]);
        cmd.args(extra_args);
        cmd.arg(pattern).arg(search_path);
        let output = cmd.output().unwrap_or_else(|_| std::process::Command::new("true").output().unwrap());
        String::from_utf8_lossy(&output.stdout).lines().take(20).map(|line| {
            let parts: Vec<&str> = line.splitn(3, ':').collect();
            if parts.len() >= 3 {
                json!({"file": parts[0].replace(&self.workspace, "").trim_start_matches('/'), "line": parts[1].parse::<u64>().unwrap_or(0), "text": parts[2].trim()})
            } else {
                json!({"text": line})
            }
        }).collect()
    }

    pub fn semantic_search(&self, query: &str, path: Option<&str>, language: Option<&str>, limit: usize) -> Value {
        let ext_filter = match language {
            Some("rust") => vec!["--include=*.rs"],
            Some("python") => vec!["--include=*.py"],
            Some("typescript") => vec!["--include=*.ts", "--include=*.tsx"],
            Some("go") => vec!["--include=*.go"],
            _ => vec![],
        };
        let search_path = path.map(|p| format!("{}/{}", self.workspace, p)).unwrap_or_else(|| self.workspace.clone());
        let mut cmd = Command::new("grep");
        cmd.args(["-rn", "-i"]);
        for f in &ext_filter { cmd.arg(f); }
        cmd.arg(query).arg(&search_path);
        let output = cmd.output().unwrap_or_else(|_| Command::new("true").output().unwrap());
        let results: Vec<Value> = String::from_utf8_lossy(&output.stdout).lines().take(limit).map(|line| {
            let parts: Vec<&str> = line.splitn(3, ':').collect();
            if parts.len() >= 3 {
                json!({"file": parts[0].replace(&self.workspace, "").trim_start_matches('/'), "line": parts[1].parse::<u64>().unwrap_or(0), "text": parts[2].trim()})
            } else {
                json!({"text": line})
            }
        }).collect();
        json!({"query": query, "results": results, "count": results.len()})
    }

    pub fn symbol_lookup(&self, symbol: &str, path: Option<&str>, kind: Option<&str>) -> Value {
        let pattern = match kind {
            Some("function") | Some("fn") => format!(r"fn {}", symbol),
            Some("struct") => format!(r"struct {}", symbol),
            Some("trait") => format!(r"trait {}", symbol),
            Some("type") => format!(r"type {}", symbol),
            Some("const") => format!(r"const {}", symbol),
            _ => format!(r"(fn|struct|trait|enum|type|const|class|def|func) {}", symbol),
        };
        let results = self.run_grep(&pattern, path, &["-E"]);
        json!({"symbol": symbol, "kind": kind, "definitions": results, "count": results.len()})
    }

    pub fn find_references(&self, symbol: &str, path: Option<&str>) -> Value {
        let results = self.run_grep(symbol, path, &["-w"]);
        json!({"symbol": symbol, "references": results, "count": results.len()})
    }

    pub fn get_call_graph(&self, function: &str, path: Option<&str>, _depth: u32) -> Value {
        let callers = self.run_grep(function, path, &["-w"]);
        // Find what this function calls by looking at its body
        let def_results = self.run_grep(&format!("fn {}", function), path, &[]);
        json!({
            "function": function,
            "defined_at": def_results,
            "called_by": callers,
            "callers_count": callers.len(),
        })
    }

    pub fn get_dependency_graph(&self, path: &str, _depth: u32) -> Value {
        let full_path = if path == "." { self.workspace.clone() } else { format!("{}/{}", self.workspace, path) };
        let cargo_path = format!("{}/Cargo.toml", full_path);
        let deps: Vec<Value> = if let Ok(content) = std::fs::read_to_string(&cargo_path) {
            let mut in_deps = false;
            content.lines()
                .filter(|l| {
                    if l.starts_with("[dependencies]") { in_deps = true; return false; }
                    if l.starts_with("[dev-dependencies]") { in_deps = true; return false; }
                    if l.starts_with('[') && !l.contains("dependencies") { in_deps = false; return false; }
                    in_deps && l.contains('=') && !l.trim().starts_with('#')
                })
                .take(30)
                .map(|l| {
                    let parts: Vec<&str> = l.splitn(2, '=').collect();
                    let name = parts[0].trim();
                    let ver = parts.get(1).unwrap_or(&"").trim().trim_matches('"').trim_matches(' ');
                    let version = if ver.starts_with('{') {
                        ver.split("version").nth(1).and_then(|v| v.split('"').nth(1)).unwrap_or(ver)
                    } else {
                        ver.trim_matches('"')
                    };
                    json!({"name": name, "version": version})
                }).collect()
        } else { vec![] };
        json!({"path": path, "dependencies": deps, "count": deps.len()})
    }

    pub fn get_codeowners(&self, path: &str) -> Value {
        let codeowners_path = format!("{}/.github/CODEOWNERS", self.workspace);
        let content = std::fs::read_to_string(&codeowners_path).unwrap_or_default();
        let owners: Vec<Value> = content.lines()
            .filter(|l| !l.starts_with('#') && !l.trim().is_empty())
            .filter(|l| {
                let parts: Vec<&str> = l.split_whitespace().collect();
                parts.first().map(|p| path.contains(p.trim_start_matches('/'))).unwrap_or(false) || parts.first() == Some(&"*")
            })
            .map(|l| {
                let parts: Vec<&str> = l.split_whitespace().collect();
                json!({"pattern": parts.first(), "owners": &parts[1..]})
            }).collect();
        json!({"path": path, "owners": owners, "codeowners_file": codeowners_path})
    }

    pub fn build_context_pack(&self, paths: &[String], include_deps: bool, include_tests: bool) -> Value {
        let mut files: Vec<Value> = Vec::new();
        for p in paths {
            let full = format!("{}/{}", self.workspace, p);
            if let Ok(content) = std::fs::read_to_string(&full) {
                files.push(json!({"path": p, "size": content.len(), "lines": content.lines().count()}));
            }
        }
        let deps = if include_deps { self.get_dependency_graph(".", 1) } else { json!(null) };
        let tests = if include_tests {
            let results = self.run_grep("#\\[test\\]\\|#\\[tokio::test\\]\\|def test_\\|it\\(", None, &["-E"]);
            json!(results)
        } else { json!(null) };
        json!({"files": files, "file_count": files.len(), "dependencies": deps, "tests": tests})
    }

    pub fn explain_symbol(&self, symbol: &str, path: Option<&str>) -> Value {
        let definitions = self.run_grep(&format!("(fn|struct|trait|enum|type|const|class|def) {}", symbol), path, &["-E"]);
        let references = self.run_grep(symbol, path, &["-w"]);
        json!({
            "symbol": symbol,
            "definitions": definitions,
            "definition_count": definitions.len(),
            "reference_count": references.len(),
            "references_sample": &references[..references.len().min(5)],
        })
    }
}
