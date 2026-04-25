//! `cargo xtask` — dev task runner. See `Cargo.toml` header for the menu.
//!
//! Why a Rust binary instead of "just call the bash scripts"?
//!   * Works on Windows without WSL.
//!   * One install (`cargo build -p xtask` once) gives you the whole menu.
//!   * Subcommands can share helpers (workspace-root discovery, output
//!     formatting) without spawning N independent shell processes.
//!
//! For CI: keep using the bash scripts directly — they're shorter to read
//! when a workflow fails.

#![forbid(unsafe_code)]

use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let cmd = args.first().map(String::as_str).unwrap_or("help");

    let result = match cmd {
        "audit-unsafe" => audit_unsafe(),
        "audit-lanes" => audit_lanes(),
        "audit-generated" => audit_generated(),
        "audit-all" => audit_all(),
        "install-tools" => install_tools(),
        "help" | "-h" | "--help" => {
            print_help();
            Ok(())
        }
        other => Err(format!("unknown subcommand: {other}\n\n{}", help_text())),
    };

    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(msg) => {
            eprintln!("xtask: {msg}");
            ExitCode::FAILURE
        }
    }
}

// ─── help ────────────────────────────────────────────────────────────────────

fn print_help() {
    println!("{}", help_text());
}

fn help_text() -> &'static str {
    "cargo xtask <subcommand>

Subcommands:
  audit-unsafe        Verify every `unsafe` block is declared in agent/unsafe-ledger.toml
  audit-lanes         Verify justfile recipes match agent/proof-lanes.toml
  audit-generated     Verify generated zones aren't stale
  audit-all           Run all audit-* subcommands in order
  install-tools       Install cargo-* tools the lanes need (deny, audit, mutants, …)
  help                Show this message

Tip: `bash scripts/audit_unsafe.sh` and `bash scripts/audit_lanes.sh` are the
canonical CI implementations. This binary mirrors them for Windows + IDE use."
}

// ─── workspace root discovery ────────────────────────────────────────────────

fn workspace_root() -> Result<PathBuf, String> {
    // The build runs from `backend/xtask/`; walk up until we find the repo
    // root (the directory containing `agent/`).
    let mut p = std::env::current_dir().map_err(|e| e.to_string())?;
    for _ in 0..6 {
        if p.join("agent").join("AGENTS.md").exists() {
            return Ok(p);
        }
        if !p.pop() {
            break;
        }
    }
    Err("could not locate workspace root (no agent/AGENTS.md found)".into())
}

// ─── audit-unsafe ────────────────────────────────────────────────────────────

fn audit_unsafe() -> Result<(), String> {
    let root = workspace_root()?;
    delegate_to_script(&root, "audit_unsafe.sh")
}

// ─── audit-lanes ─────────────────────────────────────────────────────────────

fn audit_lanes() -> Result<(), String> {
    let root = workspace_root()?;
    delegate_to_script(&root, "audit_lanes.sh")
}

// ─── audit-generated ─────────────────────────────────────────────────────────

fn audit_generated() -> Result<(), String> {
    let root = workspace_root()?;
    let frontend = root.join("frontend");
    if !frontend.exists() {
        return Err(format!("frontend/ not found at {}", frontend.display()));
    }
    let status = Command::new("npm")
        .arg("run")
        .arg("check:api-types")
        .current_dir(&frontend)
        .status()
        .map_err(|e| format!("failed to spawn npm: {e}"))?;
    if !status.success() {
        return Err(
            "frontend OpenAPI types are stale — run `cd frontend && npm run generate:api-types`"
                .into(),
        );
    }
    println!("audit-generated: ok (frontend/src/api/generated.ts is current)");
    Ok(())
}

// ─── audit-all ───────────────────────────────────────────────────────────────

fn audit_all() -> Result<(), String> {
    audit_unsafe()?;
    audit_lanes()?;
    audit_generated()?;
    println!("\nall audits passed.");
    Ok(())
}

// ─── install-tools ───────────────────────────────────────────────────────────

fn install_tools() -> Result<(), String> {
    let tools = [
        "cargo-nextest",
        "cargo-deny",
        "cargo-audit",
        "cargo-vet",
        "cargo-public-api",
        "cargo-semver-checks",
        "cargo-mutants",
        "cargo-llvm-cov",
        "cargo-hack",
        "cargo-insta",
        "cargo-cyclonedx",
    ];
    println!("xtask install-tools: {} cargo binaries", tools.len());
    for tool in tools {
        println!(" → {tool}");
        let status = Command::new("cargo")
            .args(["install", "--locked", tool])
            .status()
            .map_err(|e| format!("failed to spawn cargo: {e}"))?;
        if !status.success() {
            eprintln!("  WARN: install of {tool} failed (continuing)");
        }
    }
    println!("\nNote: gitleaks + actionlint are non-cargo. Install via:");
    println!("    brew install gitleaks actionlint");
    println!("Note: sqlx-cli for offline metadata:");
    println!("    cargo install --locked sqlx-cli --no-default-features --features postgres");
    Ok(())
}

// ─── helpers ─────────────────────────────────────────────────────────────────

fn delegate_to_script(root: &Path, script: &str) -> Result<(), String> {
    let path = root.join("scripts").join(script);
    if !path.exists() {
        return Err(format!("script not found: {}", path.display()));
    }
    let status = Command::new("bash")
        .arg(&path)
        .current_dir(root)
        .status()
        .map_err(|e| format!("failed to spawn bash: {e}"))?;
    if !status.success() {
        return Err(format!("{script} failed"));
    }
    Ok(())
}
