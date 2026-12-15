//! `@me/smart-trim` — cache-friendly tool output cleaner & structured compressor.
//!
//! Runs at `tool.after_execute` (priority -150, before `@std/output-limit`) so
//! verbose ANSI codes, `\r` progress bars, build logs, and passing test noise
//! are stripped *before* entering conversation history — reducing both uncached
//! input tokens and every subsequent cached-read turn without breaking prompt
//! cache prefixes.

#[cfg(target_arch = "wasm32")]
#[allow(warnings)]
mod bindings;

pub mod clean;

use sakanacode_sdk::middleware as protocol;
use serde::Deserialize;
use serde_json::{json, Value};

use protocol::{MiddlewareEventEnvelope, MiddlewareEventPayload};

const PLUGIN_API: &str = "sakanacode.middleware.v0";

#[derive(Deserialize, Debug, Clone)]
#[serde(default)]
struct RawParams {
    max_bytes: usize,
    compact_threshold: usize,
}

impl Default for RawParams {
    fn default() -> Self {
        let d = clean::TrimParams::default();
        Self {
            max_bytes: d.max_bytes,
            compact_threshold: d.compact_threshold,
        }
    }
}

impl From<RawParams> for clean::TrimParams {
    fn from(p: RawParams) -> Self {
        Self {
            max_bytes: p.max_bytes.max(1024),
            compact_threshold: p.compact_threshold.max(256),
        }
    }
}

#[cfg(target_arch = "wasm32")]
struct Component;

#[cfg(target_arch = "wasm32")]
impl bindings::Guest for Component {
    fn handle(event_json: String) -> String {
        let params: clean::TrimParams =
            serde_json::from_str::<RawParams>(&bindings::sakanacode::middleware::host::parameters())
                .unwrap_or_default()
                .into();
        handle_event(&event_json, &params)
    }

    fn slash_commands(_context_json: String) -> String {
        protocol::no_slash_commands()
    }
}

#[cfg(target_arch = "wasm32")]
bindings::export!(Component with_types_in bindings);

fn response(invocation_id: &str, actions: Vec<Value>) -> String {
    json!({
        "plugin_api": PLUGIN_API,
        "invocation_id": invocation_id,
        "actions": actions,
    })
    .to_string()
}

pub fn handle_event(event_json: &str, params: &clean::TrimParams) -> String {
    let Ok(event) = serde_json::from_str::<MiddlewareEventEnvelope>(event_json) else {
        return response("", Vec::new());
    };
    let MiddlewareEventPayload::ToolAfterExecutePayload(payload) = &event.payload else {
        return response(&event.invocation_id, Vec::new());
    };

    let command = serde_json::from_str::<Value>(&payload.tool_input)
        .ok()
        .and_then(|v| v.get("command").and_then(Value::as_str).map(str::to_owned));

    match clean::trim_output(
        &payload.tool_name,
        command.as_deref(),
        &payload.tool_result,
        params,
    ) {
        Some(rewritten) => response(
            &event.invocation_id,
            vec![json!({
                "type": "tool.result.rewrite",
                "result": rewritten,
                "edit_kind_code": "trimmed",
            })],
        ),
        None => response(&event.invocation_id, Vec::new()),
    }
}

#[cfg(test)]
mod tests {
    use super::clean::*;

    #[test]
    fn strips_ansi_and_progress_bar_cr() {
        let raw = "\x1b[32mDownloading\x1b[0m\r\x1b[32mDownloading 50%\x1b[0m\r\x1b[32mDone!\x1b[0m\n";
        assert_eq!(strip_ansi_and_cr(raw), "Done!\n");
    }

    #[test]
    fn folds_cargo_build_and_passing_tests_while_preserving_header_and_summary() {
        let mut raw = String::from("exit code 0\nelapsed 3.2s\n");
        for i in 0..40 {
            raw.push_str(&format!("   Compiling crate_{i} v0.1.0\n"));
        }
        raw.push_str("    Finished `test` profile in 3.1s\n");
        raw.push_str("running 50 tests\n");
        for i in 0..50 {
            raw.push_str(&format!("test mod_a::case_{i} ... ok\n"));
        }
        raw.push_str("\ntest result: ok. 50 passed; 0 failed; 0 ignored\n");

        let out = trim_output("bash", Some("cargo test"), &raw, &TrimParams::default()).unwrap();
        assert!(out.starts_with("exit code 0\nelapsed 3.2s\n"), "{out}");
        assert!(out.contains("folded 40 build progress lines"), "{out}");
        assert!(out.contains("folded 50 passing test lines"), "{out}");
        assert!(out.contains("test result: ok. 50 passed"), "{out}");
        assert!(out.len() < raw.len() / 5, "expected >80% reduction, got {} vs {}", out.len(), raw.len());
    }

    #[test]
    fn keeps_failure_details_when_tests_fail() {
        let mut raw = String::from("exit code 101\nelapsed 2.1s\n");
        for i in 0..30 {
            raw.push_str(&format!("test ok_case_{i} ... ok\n"));
        }
        raw.push_str("test broken_case ... FAILED\n\nfailures:\n\n---- broken_case stdout ----\nassertion `left == right` failed\n  left: 1\n right: 2\n");
        raw.push_str("test result: FAILED. 30 passed; 1 failed;\n");

        let out = trim_output("bash", Some("cargo test"), &raw, &TrimParams::default()).unwrap();
        assert!(out.starts_with("exit code 101\nelapsed 2.1s\n"), "{out}");
        assert!(out.contains("folded 30 passing test lines"), "{out}");
        assert!(out.contains("test broken_case ... FAILED"), "{out}");
        assert!(out.contains("assertion `left == right` failed"), "{out}");
    }

    #[test]
    fn collapses_repeated_lines_and_respects_write_tools() {
        let repeated = "warn: deprecated\n".repeat(20);
        let out = trim_output("bash", Some("run"), &repeated, &TrimParams::default()).unwrap();
        assert!(out.contains("repeated 19 more times"), "{out}");
        assert!(trim_output("write_file", None, &repeated, &TrimParams::default()).is_none());
    }
}
