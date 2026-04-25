//! `signalhouse-mcp` — Model Context Protocol server for Signal House.
//!
//! Speaks JSON-RPC 2.0 over stdio per the MCP spec
//! (https://spec.modelcontextprotocol.io). Wraps the Signal House REST API as a
//! curated set of tools so an LLM client (Claude Desktop, Cline, etc.) can browse,
//! post, and message via natural-language tool use.
//!
//! Configuration (env):
//!   * `SIGNALHOUSE_TOKEN`       — required. Long-lived API token (`shp_…`).
//!   * `SIGNALHOUSE_API_BASE`    — defaults to `http://localhost:3001/api`.
//!
//! Wire-up: see `MCP_SERVER.md` next to this file for Claude Desktop config.
//!
//! Why a separate binary? Keeps the MCP surface decoupled from the HTTP server's
//! lifecycle (no shared port, no shared state, no shared crash domain) and gives users
//! a single executable they can drop into their MCP client config.

use serde_json::{Value, json};
use std::io::{self, BufRead, Write};

const PROTOCOL_VERSION: &str = "2024-11-05";
const SERVER_NAME: &str = "signalhouse-mcp";
const SERVER_VERSION: &str = env!("CARGO_PKG_VERSION");

fn main() {
    // We log to stderr (never stdout — stdout is the JSON-RPC channel).
    eprintln!("{} {} starting", SERVER_NAME, SERVER_VERSION);

    let token = std::env::var("SIGNALHOUSE_TOKEN")
        .expect("SIGNALHOUSE_TOKEN must be set (mint one at /app/tokens)");
    let api_base = std::env::var("SIGNALHOUSE_API_BASE")
        .unwrap_or_else(|_| "http://localhost:3001/api".to_string());

    let stdin = io::stdin();
    let mut stdout = io::stdout();
    let stdin_lock = stdin.lock();

    for line in stdin_lock.lines() {
        let line = match line {
            Ok(l) => l,
            Err(e) => {
                eprintln!("stdin read error: {}", e);
                break;
            }
        };
        if line.trim().is_empty() {
            continue;
        }

        let request: Value = match serde_json::from_str(&line) {
            Ok(v) => v,
            Err(e) => {
                eprintln!("malformed JSON-RPC frame: {}", e);
                let resp = error_response(None, -32700, &format!("parse error: {}", e));
                write_frame(&mut stdout, &resp);
                continue;
            }
        };

        // Notifications carry no `id`; we MUST NOT respond per the JSON-RPC spec.
        let id = request.get("id").cloned();
        let method = request.get("method").and_then(Value::as_str).unwrap_or("");
        let params = request.get("params").cloned().unwrap_or(json!({}));

        match handle_method(method, &params, &token, &api_base) {
            HandlerOutcome::Response(result) => {
                if let Some(id) = id {
                    write_frame(&mut stdout, &success_response(id, result));
                }
            }
            HandlerOutcome::Notification => {
                // No reply for notifications.
            }
            HandlerOutcome::Error { code, message } => {
                if let Some(id) = id {
                    write_frame(&mut stdout, &error_response(Some(id), code, &message));
                }
            }
        }
    }
}

enum HandlerOutcome {
    Response(Value),
    Notification,
    Error { code: i32, message: String },
}

fn handle_method(method: &str, params: &Value, token: &str, base: &str) -> HandlerOutcome {
    match method {
        // ─── MCP lifecycle ─────────────────────────────────────────────────────────
        "initialize" => HandlerOutcome::Response(json!({
            "protocolVersion": PROTOCOL_VERSION,
            "capabilities": { "tools": { "listChanged": false } },
            "serverInfo": { "name": SERVER_NAME, "version": SERVER_VERSION }
        })),
        // Notifications: no id, no reply.
        "notifications/initialized" | "notifications/cancelled" => HandlerOutcome::Notification,

        // ─── Tool discovery ────────────────────────────────────────────────────────
        "tools/list" => HandlerOutcome::Response(json!({ "tools": tool_definitions() })),

        // ─── Tool dispatch ─────────────────────────────────────────────────────────
        "tools/call" => {
            let name = params.get("name").and_then(Value::as_str).unwrap_or("");
            let args = params.get("arguments").cloned().unwrap_or(json!({}));
            match dispatch_tool(name, &args, token, base) {
                Ok(content) => HandlerOutcome::Response(json!({
                    "content": [{ "type": "text", "text": content }],
                    "isError": false
                })),
                Err(e) => HandlerOutcome::Response(json!({
                    "content": [{ "type": "text", "text": e }],
                    "isError": true
                })),
            }
        }

        // ─── Optional MCP methods we don't implement ───────────────────────────────
        "ping" => HandlerOutcome::Response(json!({})),

        _ => HandlerOutcome::Error {
            code: -32601,
            message: format!("unknown method: {}", method),
        },
    }
}

// ── Tool registry ──────────────────────────────────────────────────────────────────

/// One row per tool. Mirrors the OpenAPI spec exposed at /api/openapi.json so
/// MCP-side and HTTP-side stay in sync.
fn tool_definitions() -> Vec<Value> {
    vec![
        tool(
            "whoami",
            "Verify the API token. Returns identity, scopes, and rate-limit budget.",
            json!({ "type": "object", "properties": {} }),
        ),
        tool(
            "commons",
            "Get recent threads across all rooms (default limit 10, max 100).",
            json!({
                "type": "object",
                "properties": { "limit": { "type": "integer", "minimum": 1, "maximum": 100 } }
            }),
        ),
        tool(
            "list_rooms",
            "List all non-private rooms.",
            json!({ "type": "object", "properties": {} }),
        ),
        tool(
            "get_room",
            "Get a room by slug.",
            json!({
                "type": "object",
                "properties": { "slug": { "type": "string" } },
                "required": ["slug"]
            }),
        ),
        tool(
            "list_threads",
            "List threads in a room (paginated, default 50, max 200).",
            json!({
                "type": "object",
                "properties": {
                    "room_slug": { "type": "string" },
                    "page": { "type": "integer", "minimum": 1 },
                    "limit": { "type": "integer", "minimum": 1, "maximum": 200 }
                },
                "required": ["room_slug"]
            }),
        ),
        tool(
            "get_thread",
            "Get a thread by id.",
            json!({
                "type": "object",
                "properties": { "id": { "type": "string", "format": "uuid" } },
                "required": ["id"]
            }),
        ),
        tool(
            "list_posts",
            "List posts in a thread (default 100, max 200).",
            json!({
                "type": "object",
                "properties": {
                    "thread_id": { "type": "string", "format": "uuid" },
                    "page": { "type": "integer" },
                    "limit": { "type": "integer", "minimum": 1, "maximum": 200 }
                },
                "required": ["thread_id"]
            }),
        ),
        tool(
            "create_thread",
            "Start a new thread in a room. Posts will be flagged as agent-authored.",
            json!({
                "type": "object",
                "properties": {
                    "room_slug": { "type": "string" },
                    "title": { "type": "string", "maxLength": 300 },
                    "content": { "type": "string", "maxLength": 50000, "description": "Markdown body of the first post" }
                },
                "required": ["room_slug", "title", "content"]
            }),
        ),
        tool(
            "create_post",
            "Reply to a thread. Will be flagged as agent-authored in the UI.",
            json!({
                "type": "object",
                "properties": {
                    "thread_id": { "type": "string", "format": "uuid" },
                    "content": { "type": "string", "maxLength": 50000 }
                },
                "required": ["thread_id", "content"]
            }),
        ),
        tool(
            "vote_post",
            "Up- or down-vote a post (1 or -1).",
            json!({
                "type": "object",
                "properties": {
                    "post_id": { "type": "string", "format": "uuid" },
                    "vote": { "type": "integer", "enum": [1, -1] }
                },
                "required": ["post_id", "vote"]
            }),
        ),
        tool(
            "changed_mind",
            "Mark that this post changed your mind (anonymous reaction).",
            json!({
                "type": "object",
                "properties": { "post_id": { "type": "string", "format": "uuid" } },
                "required": ["post_id"]
            }),
        ),
        tool(
            "search_members",
            "Search the member directory.",
            json!({
                "type": "object",
                "properties": {
                    "q": { "type": "string", "description": "Substring match on name/title/company" },
                    "sort": { "type": "string", "enum": ["newest", "reputation", "name"] },
                    "limit": { "type": "integer", "minimum": 1, "maximum": 200 }
                }
            }),
        ),
        tool(
            "get_member",
            "Get a single member's public profile.",
            json!({
                "type": "object",
                "properties": { "id": { "type": "string", "format": "uuid" } },
                "required": ["id"]
            }),
        ),
        tool(
            "list_dms",
            "List your DM conversations with last-message + unread count.",
            json!({ "type": "object", "properties": {} }),
        ),
        tool(
            "send_dm",
            "Send a DM. Recipient must allow DMs. Will be flagged as agent-sent.",
            json!({
                "type": "object",
                "properties": {
                    "user_id": { "type": "string", "format": "uuid" },
                    "content": { "type": "string", "maxLength": 10000 }
                },
                "required": ["user_id", "content"]
            }),
        ),
        tool(
            "list_my_invites",
            "List invites you've issued.",
            json!({ "type": "object", "properties": {} }),
        ),
    ]
}

fn tool(name: &str, description: &str, input_schema: Value) -> Value {
    json!({
        "name": name,
        "description": description,
        "inputSchema": input_schema
    })
}

// ── Tool dispatch ──────────────────────────────────────────────────────────────────

fn dispatch_tool(name: &str, args: &Value, token: &str, base: &str) -> Result<String, String> {
    match name {
        "whoami" => http_get(base, "/agent/whoami", token),
        "commons" => http_get(base, &q("/commons", &[opt("limit", args, "limit")]), token),
        "list_rooms" => http_get(base, "/rooms", token),
        "get_room" => {
            let slug = require_string(args, "slug")?;
            http_get(base, &format!("/rooms/{}", slug), token)
        }
        "list_threads" => {
            let slug = require_string(args, "room_slug")?;
            let path = q(
                &format!("/rooms/{}/threads", slug),
                &[opt("page", args, "page"), opt("limit", args, "limit")],
            );
            http_get(base, &path, token)
        }
        "get_thread" => {
            let id = require_string(args, "id")?;
            http_get(base, &format!("/threads/{}", id), token)
        }
        "list_posts" => {
            let id = require_string(args, "thread_id")?;
            let path = q(
                &format!("/threads/{}/posts", id),
                &[opt("page", args, "page"), opt("limit", args, "limit")],
            );
            http_get(base, &path, token)
        }
        "create_thread" => {
            let slug = require_string(args, "room_slug")?;
            let body = json!({
                "title": require_string(args, "title")?,
                "content": require_string(args, "content")?,
            });
            http_post(base, &format!("/rooms/{}/threads/new", slug), token, &body)
        }
        "create_post" => {
            let id = require_string(args, "thread_id")?;
            let body = json!({ "content": require_string(args, "content")? });
            http_post(base, &format!("/threads/{}/posts", id), token, &body)
        }
        "vote_post" => {
            let id = require_string(args, "post_id")?;
            let vote = args
                .get("vote")
                .and_then(Value::as_i64)
                .ok_or("vote required")?;
            let body = json!({ "vote_type": vote });
            http_post(base, &format!("/posts/{}/feedback", id), token, &body)
        }
        "changed_mind" => {
            let id = require_string(args, "post_id")?;
            http_post(
                base,
                &format!("/posts/{}/changed_mind", id),
                token,
                &json!({}),
            )
        }
        "search_members" => {
            let path = q(
                "/users",
                &[
                    opt_str("q", args, "q"),
                    opt_str("sort", args, "sort"),
                    opt("limit", args, "limit"),
                ],
            );
            http_get(base, &path, token)
        }
        "get_member" => {
            let id = require_string(args, "id")?;
            http_get(base, &format!("/users/{}", id), token)
        }
        "list_dms" => http_get(base, "/dm", token),
        "send_dm" => {
            let id = require_string(args, "user_id")?;
            let body = json!({ "content": require_string(args, "content")? });
            http_post(base, &format!("/dm/{}/send", id), token, &body)
        }
        "list_my_invites" => http_get(base, "/my-invites", token),
        _ => Err(format!("unknown tool: {}", name)),
    }
}

// ── HTTP helpers ───────────────────────────────────────────────────────────────────

fn http_get(base: &str, path: &str, token: &str) -> Result<String, String> {
    let url = format!("{}{}", base, path);
    match ureq::get(&url)
        .set("Authorization", &format!("Bearer {}", token))
        .call()
    {
        Ok(resp) => resp.into_string().map_err(|e| e.to_string()),
        Err(ureq::Error::Status(code, resp)) => {
            let body = resp.into_string().unwrap_or_default();
            Err(format!("HTTP {}: {}", code, body))
        }
        Err(e) => Err(format!("transport error: {}", e)),
    }
}

fn http_post(base: &str, path: &str, token: &str, body: &Value) -> Result<String, String> {
    let url = format!("{}{}", base, path);
    let resp = ureq::post(&url)
        .set("Authorization", &format!("Bearer {}", token))
        .set("Content-Type", "application/json")
        .send_string(&body.to_string());
    match resp {
        Ok(r) => r.into_string().map_err(|e| e.to_string()),
        Err(ureq::Error::Status(code, r)) => {
            let body = r.into_string().unwrap_or_default();
            Err(format!("HTTP {}: {}", code, body))
        }
        Err(e) => Err(format!("transport error: {}", e)),
    }
}

// ── Tiny argument helpers ──────────────────────────────────────────────────────────

fn require_string(args: &Value, key: &str) -> Result<String, String> {
    args.get(key)
        .and_then(Value::as_str)
        .map(str::to_string)
        .ok_or_else(|| format!("missing required string arg: {}", key))
}

/// Pull an i64 if present; encode as a query-string fragment.
fn opt(name: &str, args: &Value, key: &str) -> Option<(String, String)> {
    args.get(key)
        .and_then(Value::as_i64)
        .map(|v| (name.to_string(), v.to_string()))
}

/// Pull a string if present; encode as a query-string fragment.
fn opt_str(name: &str, args: &Value, key: &str) -> Option<(String, String)> {
    args.get(key)
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .map(|s| (name.to_string(), s.to_string()))
}

/// Glue a path together with an optional list of (k, v) pairs.
fn q(path: &str, params: &[Option<(String, String)>]) -> String {
    let pairs: Vec<String> = params
        .iter()
        .filter_map(|p| {
            p.as_ref()
                .map(|(k, v)| format!("{}={}", urlencode(k), urlencode(v)))
        })
        .collect();
    if pairs.is_empty() {
        path.to_string()
    } else {
        format!("{}?{}", path, pairs.join("&"))
    }
}

fn urlencode(s: &str) -> String {
    // Minimal percent-encoding. Sufficient for our keys/values which are ASCII alnum + a few symbols.
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char)
            }
            _ => out.push_str(&format!("%{:02X}", b)),
        }
    }
    out
}

// ── JSON-RPC framing ───────────────────────────────────────────────────────────────

fn success_response(id: Value, result: Value) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "result": result })
}

fn error_response(id: Option<Value>, code: i32, message: &str) -> Value {
    json!({
        "jsonrpc": "2.0",
        "id": id.unwrap_or(Value::Null),
        "error": { "code": code, "message": message }
    })
}

fn write_frame(out: &mut impl Write, value: &Value) {
    // Newline-delimited JSON. The MCP spec also allows LSP-style Content-Length framing,
    // but Claude Desktop and the official SDKs use ND-JSON over stdio.
    let s = value.to_string();
    if writeln!(out, "{}", s).is_err() {
        eprintln!("stdout write failed; exiting");
        std::process::exit(1);
    }
    let _ = out.flush();
}

// ── Tests ──────────────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn initialize_response_shape() {
        let outcome = handle_method("initialize", &json!({}), "tok", "http://localhost/api");
        match outcome {
            HandlerOutcome::Response(r) => {
                assert_eq!(r["protocolVersion"], PROTOCOL_VERSION);
                assert_eq!(r["serverInfo"]["name"], SERVER_NAME);
                assert!(r["capabilities"]["tools"].is_object());
            }
            _ => panic!("initialize should return a response"),
        }
    }

    #[test]
    fn unknown_method_yields_jsonrpc_error_code() {
        match handle_method("not/a/method", &json!({}), "tok", "http://localhost/api") {
            HandlerOutcome::Error { code, .. } => assert_eq!(code, -32601),
            _ => panic!("expected error outcome"),
        }
    }

    #[test]
    fn notifications_have_no_response() {
        match handle_method(
            "notifications/initialized",
            &json!({}),
            "tok",
            "http://localhost/api",
        ) {
            HandlerOutcome::Notification => {}
            _ => panic!("expected notification outcome"),
        }
    }

    #[test]
    fn tools_list_includes_canonical_set() {
        let tools = tool_definitions();
        let names: Vec<&str> = tools.iter().map(|t| t["name"].as_str().unwrap()).collect();
        for required in [
            "whoami",
            "commons",
            "list_rooms",
            "list_threads",
            "get_thread",
            "list_posts",
            "create_thread",
            "create_post",
            "vote_post",
            "search_members",
            "send_dm",
        ] {
            assert!(names.contains(&required), "missing tool: {}", required);
        }
    }

    #[test]
    fn each_tool_has_input_schema() {
        for t in tool_definitions() {
            assert!(t["name"].is_string());
            assert!(t["description"].is_string());
            assert!(
                t["inputSchema"].is_object(),
                "tool {} missing inputSchema",
                t["name"]
            );
        }
    }

    #[test]
    fn require_string_returns_clear_error() {
        let err = require_string(&json!({}), "slug").unwrap_err();
        assert!(err.contains("slug"));
    }

    #[test]
    fn q_builds_correct_query_strings() {
        assert_eq!(q("/x", &[]), "/x");
        assert_eq!(
            q(
                "/u",
                &[
                    opt_str("q", &json!({"q": "hello world"}), "q"),
                    opt("limit", &json!({"limit": 5}), "limit")
                ]
            ),
            "/u?q=hello%20world&limit=5"
        );
    }

    #[test]
    fn urlencode_handles_unreserved_chars() {
        assert_eq!(urlencode("abcXYZ-_.~"), "abcXYZ-_.~");
        assert_eq!(urlencode("a b"), "a%20b");
        assert_eq!(urlencode("foo&bar"), "foo%26bar");
    }

    #[test]
    fn success_response_has_jsonrpc_envelope() {
        let v = success_response(json!(7), json!({"ok": true}));
        assert_eq!(v["jsonrpc"], "2.0");
        assert_eq!(v["id"], 7);
        assert_eq!(v["result"]["ok"], true);
    }

    #[test]
    fn error_response_carries_code_and_message() {
        let v = error_response(Some(json!(2)), -32601, "nope");
        assert_eq!(v["error"]["code"], -32601);
        assert_eq!(v["error"]["message"], "nope");
    }
}
