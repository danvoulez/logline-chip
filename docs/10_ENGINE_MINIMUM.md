# Engine Minimum (sem produto)

**Purpose:** Define the inevitable chassis — what any LogLine implementation must have, regardless of product decisions.

---

## Core modules (mandatory)

### 1. Registry loader
```
contract/*.yaml → Registry { commands: Vec<CommandDef> }
```
- Loads command definitions from contract files
- Produces deterministic index (DIM-sorted)
- Validates schema references exist

### 2. Schema gate
```
input: Value → validate(schema) → Result<ValidInput, SchemaError>
output: Value → validate(schema) → Result<ValidOutput, SchemaError>
```
- JSON Schema validation for input and output
- Rejects malformed data before dispatch
- Schema comes from contract, not hardcoded

### 3. Policy gate
```
invocation + context → PolicyDecision { allow | deny | doubt }
```
Evaluates (in order):
1. **Auth** — is caller authorized?
2. **Tenant** — is tenant valid and active?
3. **Effects** — are side effects permitted?
4. **Budget** — is resource budget available?
5. **Idempotency** — is this a replay? (if so, return cached)

Any `deny` stops dispatch. Any `doubt` triggers ghost creation.

### 4. Dispatcher
```
Invocation → resolve(registry) → policy_gate → schema_gate → execute → receipt_bundle
```
- Single entry point for all command execution
- Never bypassed by surfaces
- Returns `ReceiptBundle`, never raw output

### 5. Execution runtime
```
CommandDef + ValidInput + Context → Handler → Output
```
- Handlers are pure functions (input → output)
- Side effects go through effect system
- Handlers don't know about surfaces

### 6. Canon & Proof
```
Value → canonize() → bytes → hash/sign
```
- `json_atomic::canonize` is the only path to bytes for proofs
- All hashes derive from canon bytes
- All signatures derive from canon bytes

### 7. ReceiptBundle
```rust
struct ReceiptBundle {
    output: Value,
    receipt: Receipt,
    status: TriState,
    ledger_entry: Option<EntryId>,
    ghost: Option<GhostId>,
}
```
- Every dispatch returns this structure
- Never return raw `Value` from engine
- `ghost` is populated when `status == doubt`

### 8. Ledger interface
```rust
trait Ledger {
    fn append(&self, entry: Entry) -> EntryId;
    fn query(&self, filter: Filter) -> Vec<Entry>;
    fn verify(&self, entry_id: EntryId) -> VerifyResult;
}
```
- Append-only by contract
- Implementation may be local file, SQLite, or remote
- Engine doesn't care about storage backend

---

## Surface templates (adapters)

### CLI adapter template
```
argv → parse → Invocation → engine.dispatch() → ReceiptBundle → print(canonize(output))
```
- Reads command list from registry at startup
- Zero hardcoded command names
- Output is always canonized JSON (or formatted from canon)

### API adapter template
```
HTTP request → parse → Invocation → engine.dispatch() → ReceiptBundle → HTTP response
```
- Routes derived from registry
- Content-Type: application/json (canon)
- Status codes map from TriState

### MCP adapter template
```
tools/list → registry.commands.map(to_mcp_tool)
tools/call → parse → Invocation → engine.dispatch() → ReceiptBundle → MCP response
```
- Tool definitions generated from registry
- Tool names = command_ids
- No manual tool definitions

---

## Invariants (must always hold)

1. `registry.commands` is sorted by (command_id, version) — deterministic
2. `dispatch()` always returns `ReceiptBundle` — no exceptions
3. `hash(x) == hash(y)` iff `canonize(x) == canonize(y)` — canon is source of truth
4. `ledger.append(e)` never overwrites — append-only
5. `status == doubt` implies `ghost.is_some()` — doubt creates ghost

---

## Forbidden (never implement)

| Forbidden | Why |
|-----------|-----|
| Surface matching command names | Breaks rule 4 of Chassis Law |
| Hashing raw JSON | Breaks rule 7 of Chassis Law |
| Returning `Value` from dispatch | Breaks rule 8 of Chassis Law |
| Ledger with `update()` method | Breaks rule 12 of Chassis Law |
| Handler accessing HTTP request | Handler must be surface-agnostic |
| Template containing `if command == "x"` | Template is mold, not logic |

---

## Module dependency graph

```
┌─────────────────────────────────────────────────────┐
│                    Surfaces                          │
│  ┌─────────┐  ┌─────────┐  ┌─────────┐              │
│  │   CLI   │  │   API   │  │   MCP   │              │
│  └────┬────┘  └────┬────┘  └────┬────┘              │
│       │            │            │                    │
│       └────────────┼────────────┘                    │
│                    ▼                                 │
│  ┌─────────────────────────────────────────────┐    │
│  │              Dispatcher                      │    │
│  └─────────────────────────────────────────────┘    │
│       │            │            │            │       │
│       ▼            ▼            ▼            ▼       │
│  ┌────────┐  ┌────────┐  ┌────────┐  ┌────────┐     │
│  │Registry│  │ Policy │  │ Schema │  │Handlers│     │
│  └────────┘  └────────┘  └────────┘  └────────┘     │
│                    │            │                    │
│                    ▼            ▼                    │
│  ┌─────────────────────────────────────────────┐    │
│  │         Canon & Proof + ReceiptBundle        │    │
│  └─────────────────────────────────────────────┘    │
│                         │                            │
│                         ▼                            │
│  ┌─────────────────────────────────────────────┐    │
│  │                   Ledger                     │    │
│  └─────────────────────────────────────────────┘    │
└─────────────────────────────────────────────────────┘
```

---

## What this document does NOT decide

- Which commands exist (see `20_PRODUCT_DECISIONS.md`)
- What the CLI looks like (product decision)
- What the API routes are (derived from registry)
- Storage backend for ledger (implementation choice)
- Deployment topology (infrastructure choice)
