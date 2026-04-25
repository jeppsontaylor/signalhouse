# Repair packet: add an MCP tool

The `signalhouse-mcp` binary speaks JSON-RPC 2.0 over stdio and currently
exposes ~16 tools. Adding a new one means: (1) declaring it in the tools
list, (2) implementing the dispatcher arm, (3) testing it.

## Steps

1. Open `backend/src/bin/mcp_server.rs`.

2. Find the `tools_list` (or equivalent) function and add a new tool entry:
   - `name`: short snake_case (e.g. `"list_threads"`)
   - `description`: one short sentence; this is what the calling agent sees.
   - `inputSchema`: a JSON Schema object describing the parameters.
   - Required vs optional parameters: be strict; agents will pass exactly
     what the schema allows.

3. Find `dispatch_tool` (the match arm) and add a branch for the new name:
   - Parse the params via `serde_json::from_value`.
   - Call the backend HTTP API via `ureq` using the user's token (read
     from env or per-call header — match existing tools).
   - Return the JSON-RPC `result` object with the data.

4. Error handling: surface backend HTTP errors as JSON-RPC errors with
   stable `code` (use the same codes you'd use in HTTP). NEVER swallow
   errors as empty results.

5. Update the docs in `backend/src/bin/MCP_SERVER.md` — list the new tool
   in the wire-up section.

6. Add a unit test in the file's `#[cfg(test)]` module:
   - Construct the JSON-RPC request envelope by hand.
   - Call `dispatch_tool` directly with a mocked token state.
   - Assert the response shape.

7. Manual smoke test (no automation yet — Phase 4 will add a stdio harness):
   ```sh
   echo '{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"<your tool>","arguments":{}}}' \
     | cargo run --bin signalhouse-mcp
   ```

8. Update `agent/test-map.json` if the tool covers a backend area not
   already mapped.

9. Run:
   ```sh
   just medium
   ```
