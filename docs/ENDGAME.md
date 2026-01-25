# LogLine Endgame

## One objective
**Run `./RUN_SAFE.sh` and get a clean, reproducible SAFE FIRST RUN with a verifiable receipt.**

If new work appears and it does **not** make this objective more reliable, it goes to `docs/BACKLOG.md`.

## What “done” means
You are *done* when all are true:
1. `./RUN_SAFE.sh` exits 0 on a clean machine clone.
2. `cargo test --workspace` passes.
3. `cargo xtask verify` passes.
4. `cargo run -p logline-cli -- dispatch demo.ping --message "hello"` produces `artifacts/receipt.json`.
5. Receipt contains at least:
   - `chip_telemetry` (decision trail)
   - proof / hashes (input + output CIDs / hash-chain)

## How to work (anti-infinite)
- You are allowed to fix only what fails in `./RUN_SAFE.sh`.
- Everything else becomes backlog.

## The shortest path (order matters)
1. **Make `./RUN_SAFE.sh` pass locally**
2. **Make it pass after `git clean -xfd`**
3. **Make it pass from a fresh clone**

## Emergency rule
If you are tempted to add features: don’t.
Stability first. The product grows *after* the runway exists.
