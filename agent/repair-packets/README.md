# Repair packets

Pre-canned recipes for common changes. Each packet is a short, numbered
checklist with the exact files to touch and the proof lane to run. They exist
so an agent doesn't have to re-derive the right steps from scratch every time.

When you finish a recipe, leave the file alone — don't append "done" or
remove steps. The next agent needs the same template you used.

## Available packets

- [`new-handler.md`](./new-handler.md) — add a new HTTP route to the backend.
- [`migration-add-column.md`](./migration-add-column.md) — add a column to an existing table.
- [`bump-nda-version.md`](./bump-nda-version.md) — change the canonical NDA legal text.
- [`new-mcp-tool.md`](./new-mcp-tool.md) — add a new MCP tool to `signalhouse-mcp`.
- [`new-frontend-page.md`](./new-frontend-page.md) — add a new React page + route.

## Adding a new packet

If you find yourself doing a multi-step change that wasn't covered, add a
packet for the next agent. Keep packets:

1. Numbered. Sequential steps, never bullet points.
2. File-pathed. Every step that touches code names the absolute repo path.
3. Lane-terminated. The last step is always "Run `just <lane>` and confirm
   green."
4. Owner-aware. If the change touches an owned path, the packet says so.
