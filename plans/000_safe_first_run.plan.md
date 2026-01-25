# 000 — SAFE FIRST RUN

## Failing gates observed
- gate: `cargo_xtask_missing_alias`
  - evidence: `cargo xtask verify` fails with "no such command: xtask".
- gate: `workspace_manifest_invalid`
  - evidence: cargo fails parsing workspace due to duplicate key in `crates/logline-api/Cargo.toml`.
- gate: `xtask_workspace_dep_drift`
  - evidence: `xtask/Cargo.toml` inherits `tempfile.workspace = true` but `workspace.dependencies.tempfile` is missing.
- gate: `capabilities_default_conservative`
  - evidence: `Engine.execute()` defaulted to `Capabilities::allow_all()`.
- gate: `safe_first_run_cli_interface`
  - evidence: CLI did not provide `dispatch <command_id> --message ...`.

## Minimal change set (per gate)
1) Add `.cargo/config.toml` cargo alias so `cargo xtask <...>` works without installing external cargo subcommands.
2) Fix `crates/logline-api/Cargo.toml` duplicate dependency key.
3) Remove `tempfile` dependency from xtask and use `target/xtask_verify_tmp`.
4) Make engine capabilities conservative-by-default.
5) Add CLI `dispatch` interface for SAFE FIRST RUN.

## Proof commands
```bash
cargo xtask verify
cargo run -p logline-cli -- dispatch demo.ping --message "hello"
ls -la artifacts || true
```

## Expected PASS
- `cargo xtask verify` prints `ok: verify` and exits 0.
- demo.ping output has `ok: true` and CLI prints `badge: ALLOW`.
- `artifacts/receipt.json` contains `status=Allow` and `policy.status=Allow`.
- artifacts contain: receipt.json, context_frame.json, narrative_context.md, handoff.md.
