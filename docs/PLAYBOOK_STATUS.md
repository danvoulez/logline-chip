# LogLine — IDE Playbook (Fix & Finish) — UPDATED
_Original: 2026-01-25T02:45:52Z | Updated with fixes applied: 2026-01-25_

## Status Summary

**PHASE 0:** ✅ Mostly OK (1 fix applied)
**PHASE 1:** ✅ Key fixes applied (xtask verify now checks ALL generated files)
**PHASE 2:** ⚠️ Golden tests created, need runtime verification
**PHASE 3:** 🔲 Override accountability pending

---

## APPLIED FIXES

### 1. xtask verify now checks ALL generated files ✅
**File:** `xtask/src/main.rs`
- Now verifies: `command_index.json`, `cli_registry.rs`, `api_routes.rs`, `mcp_tools.rs`, `dim_registry.rs`
- Reports which specific files have drift
- Proof of Done: `cargo xtask verify`

### 2. Policy unit tests created ✅
**File:** `crates/logline-engine/src/policy_tests.rs`
- `test_allow_when_no_requirements`
- `test_deny_on_effect_not_allowed`
- `test_doubt_on_missing_tenant`
- `test_doubt_on_missing_idempotency`
- `test_override_lifts_deny_to_allow`
- `test_override_does_not_fix_missing_fields`
- `test_allow_with_all_effects_permitted`
- `test_deny_on_auth_insufficient`
- Proof of Done: `cargo test -p logline-engine`

### 3. SAFE FIRST RUN golden test created ✅
**File:** `tests/safe_first_run.rs`
- `test_safe_first_run_demo_ping` - Full dispatch test
- `test_demo_ping_effects_are_empty` - Safety invariant
- `test_unknown_command_returns_error`
- Proof of Done: `cargo test --test safe_first_run`

### 4. Engine already has schema hard-stop ✅
**Already in:** `crates/logline-engine/src/engine.rs`
- Input schema failure → Status::Deny (not Doubt)
- Badge: `DENY_SCHEMA_INPUT`

### 5. Engine already has dry_run/plan_only guard ✅
**Already in:** `crates/logline-engine/src/engine.rs` (lines 146-153)
- PlanApply mode skips apply() when dry_run or plan_only is set
- Returns plan as output instead

---

## REMAINING ITEMS BY PHASE

### PHASE 0 — Verify by build/run
- [x] All items OK or CHECK (need runtime to confirm)

### PHASE 1 — Drift gate (xtask verify)
- [x] **xtask verify checks ALL generated files** — FIXED
- [ ] **CLI verify subcommand** — Either remove or make it call xtask verify

### PHASE 2 — Golden tests
- [x] **Golden test for SAFE FIRST RUN exists** — CREATED
- [ ] **API emits continuity artifacts** — Decision needed: server-side or client-side?
- [ ] **Continuity artifacts determinism** — MD files should have stable sections
- [ ] **README update** — Add SAFE FIRST RUN commands

### PHASE 3 — Override accountability
- [ ] **Override requires signature/liability** — Add Ed25519 verification
- [ ] **Log override as ledger entry** — With actor+reason+signature

---

## QUICK VERIFICATION COMMANDS

```bash
# 1. Check everything compiles
cargo check --workspace

# 2. Run policy tests
cargo test -p logline-engine

# 3. Run SAFE FIRST RUN test
cargo test --test safe_first_run

# 4. Verify generated files
cargo xtask verify

# 5. Regenerate if needed
cargo xtask gen

# 6. Manual SAFE FIRST RUN
cargo run -p logline-cli -- dispatch demo.ping --message "hello"
ls artifacts/
```

---

## FILES MODIFIED

```
xtask/src/main.rs                           # Extended verify to check ALL generated files
crates/logline-engine/src/lib.rs            # Added policy_tests module
crates/logline-engine/src/policy_tests.rs   # NEW: Policy unit tests
tests/safe_first_run.rs                     # NEW: SAFE FIRST RUN golden test
```

---

## NEXT STEPS

1. **Run `cargo test`** to verify all tests pass
2. **Run `cargo xtask verify`** to confirm no drift
3. **Run manual SAFE FIRST RUN** and inspect artifacts/
4. **Decide on API continuity** (server-side artifacts vs receipts-only)
5. **Implement override signature verification** (Phase 3)
