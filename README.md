# LogLine / Dan / TDLN (Rust)

This repo is a **Rust-first** implementation of the two specs in the provided docs:

- **LogLine**: contract-driven commands surfaced identically via CLI, HTTP API, and MCP.
- **TDLN Core**: a minimal canonical AST + hashing + proof skeleton, with a simple DSL parser.

## What you get

- Contract files: `commands/*.yml`
- Stable DIM allocation: `commands.lock.json`
- Generated registry: `generated/command_index.json` + `generated/*.rs`
- Runtime engine: `crates/logline-engine`
- CLI: `crates/logline-cli` (`logline`)
- API+MCP server: `crates/logline-api` (`logline-api`)
- Audio helper: `crates/dan` (`dan`) + `scripts/hammerspoon_hold_to_talk.lua`

## Quick start

1. Generate registries (already included, but if you add commands you should regenerate):

```bash
cargo xtask gen
```

2. Run the CLI tracer bullet:

```bash
cargo run -p logline-cli -- demo ping --kv message="hello"
```

Artifacts written to `artifacts/`:
- `receipt.json`
- `context_frame.json`
- `narrative_context.md`
- `handoff.md`

3. Run API+MCP locally:

```bash
cargo run -p logline-api
# GET http://127.0.0.1:7070/health
# POST http://127.0.0.1:7070/v1/demo/ping
```

4. Try TDLN translation:

```bash
cargo run -p logline-cli -- tdln translate --kv text='ctx.user.account_type == "premium"'
```

5. Voice helper (macOS):

```bash
cargo run -p dan -- install
cargo run -p dan -- rec-start
cargo run -p dan -- rec-stop
```

For push-to-talk, use `scripts/hammerspoon_hold_to_talk.lua`.

## Notes

- The Cloudflare worker (`crates/logline-worker`) is a **gateway/proxy** skeleton (set `LOGLINE_ORIGIN_URL`).
- Ship plan executor (`cargo xtask ship -- plan schemas/release_plan.example.json`) is implemented in dry-run mode.
