# `.config/`

Repo-level tool config. Most agents read these without being told.

| File | Tool | Note |
|------|------|------|
| `nextest.toml` | [cargo-nextest](https://nexte.st/) | Mirror of `backend/.config/nextest.toml`. The backend copy is what nextest auto-discovers; this root copy is documentation so agents can find the canonical profiles without descending into the crate. **Edit `backend/.config/nextest.toml` first**, then mirror here. |

When adding a tool config that lives at repo root (e.g. `.editorconfig`,
`rust-toolchain.toml`), add an entry above. If the tool is single-crate,
prefer the crate-local config and reference it from this README.
