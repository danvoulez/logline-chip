# ADAPTED — Patterns copiados, mas com eixo LogLine

**Purpose:** Document where we took industry patterns and modified them for LogLine's unique requirements.

---

## 1. Contract-first + Canon-first proofs

### Original pattern (Goa/Smithy/OpenAPI)
- Spec defines API
- Generate code/docs/clients from spec
- Validation ensures conformance

### LogLine adaptation
- Spec defines commands **and proof requirements**
- Generation includes **canon serialization**
- Validation includes **hash/signature verification**

### The delta

**Standard contract-first:**
```yaml
command: span.create
input:
  type: object
  properties:
    name: { type: string }
```

**LogLine contract-first:**
```yaml
command: span.create
input:
  type: object
  properties:
    name: { type: string }
proof:
  required: true
  canon: json_atomic
  hash: blake3
```

### Why we adapted

Industry contract-first solves *structural conformance* — does the data match the schema?

LogLine needs *proof conformance* — can this data be verified cryptographically?

Without canon-first, two identical JSON objects might produce different hashes depending on serialization. That breaks trust.

---

## 2. Agent loop + tri-state semantics

### Original pattern (Codex)
- Loop: user → model → tool → model → ... → response
- Exit when model returns message without tool call
- Binary outcome: success or error

### LogLine adaptation
- Loop: intent → policy → handler → receipt → maybe loop
- Exit when policy returns `allow` or `deny`
- **Tri-state outcome: allow / deny / doubt**

### The delta

**Standard agent loop:**
```
try:
    result = execute(tool_call)
    return Success(result)
except Error as e:
    return Failure(e)
```

**LogLine agent loop:**
```rust
match policy.evaluate(invocation) {
    Allow => {
        let output = handler.execute(input);
        ReceiptBundle::allow(output, receipt)
    }
    Deny(reason) => {
        ReceiptBundle::deny(reason, receipt)
    }
    Doubt(reason) => {
        let ghost = create_ghost(invocation, reason);
        ReceiptBundle::doubt(ghost, receipt)
    }
}
```

### Why we adapted

Codex loop assumes binary outcomes because LLMs retry on failure.

LogLine needs **doubt as formal state** because:
1. Some decisions shouldn't be retried automatically
2. Human review is a valid outcome
3. Partial success needs representation
4. Audit trail must show uncertainty

---

## 3. MCP tools + deterministic registry

### Original pattern (MCP)
- `tools/list` returns available tools
- Tools defined by server implementation
- Order not specified

### LogLine adaptation
- `tools/list` returns tools **from registry**
- Tools defined by **contract, not code**
- Order is **DIM-sorted (deterministic)**

### The delta

**Standard MCP:**
```javascript
// Server defines tools in code
const tools = [
  { name: "search", ... },
  { name: "calculate", ... }
];
```

**LogLine MCP:**
```rust
// Tools derived from registry
fn tools_list() -> Vec<Tool> {
    registry.commands
        .iter()
        .filter(|c| c.exposure.contains("mcp"))
        .map(command_to_mcp_tool)
        .collect()  // Already DIM-sorted
}
```

### Why we adapted

Standard MCP doesn't require determinism because tools are runtime config.

LogLine needs determinism because:
1. Tool list is part of audit trail
2. Different runs must produce identical registries
3. Hash of registry must be stable
4. Debugging requires reproducibility

---

## 4. Breaking change detection + ledger replay

### Original pattern (Buf)
- Compare current schema vs baseline
- Block incompatible changes
- Categories: field removal, type change, etc.

### LogLine adaptation
- Compare current contract vs baseline
- Block incompatible changes **including ledger-breaking ones**
- Categories include: **receipt invalidation, replay breakage**

### The delta

**Standard breaking detection:**
```
BREAKING: Field 'name' removed from 'User' message
BREAKING: Type of 'age' changed from int32 to string
```

**LogLine breaking detection:**
```
BREAKING: Field 'name' removed from 'span.create' input
BREAKING: Type of 'outcome' changed (receipts invalid)
LEDGER-BREAKING: Command 'span.close' removed (replay fails)
LEDGER-BREAKING: Hash algorithm changed (verification fails)
```

### Why we adapted

Buf protects API consumers from breaking changes.

LogLine must also protect:
1. **Existing receipts** — old receipts must verify against new code
2. **Ledger replay** — old entries must be processable
3. **Audit continuity** — proof chain must not break

A change that's API-compatible might still break the ledger.

---

## Summary table

| Pattern | Original | LogLine delta |
|---------|----------|---------------|
| Contract-first | Structural validation | + canon proof requirement |
| Agent loop | Binary success/failure | + tri-state (allow/deny/doubt) |
| MCP tools | Server-defined list | + registry-derived, DIM-sorted |
| Breaking detection | API compatibility | + ledger/receipt compatibility |

---

## Implementation notes

### Canon adaptation
```rust
// Before hashing, always canonize
let canon_bytes = json_atomic::canonize(&value)?;
let hash = blake3::hash(&canon_bytes);
```

### Tri-state adaptation
```rust
enum PolicyDecision {
    Allow,
    Deny(DenyReason),
    Doubt(DoubtReason),  // ← This is the adaptation
}
```

### Registry DIM-sort
```rust
// Deterministic Index Method
commands.sort_by(|a, b| {
    a.command_id.cmp(&b.command_id)
        .then(a.version.cmp(&b.version))
});
```

### Ledger-breaking check
```rust
fn is_ledger_breaking(old: &Contract, new: &Contract) -> Vec<BreakingChange> {
    let mut breaks = vec![];
    
    // Command removal breaks replay
    for cmd in &old.commands {
        if !new.commands.contains(cmd) && !cmd.tombstoned {
            breaks.push(BreakingChange::LedgerReplay(cmd.id.clone()));
        }
    }
    
    // Hash algorithm change breaks verification
    if old.proof.hash != new.proof.hash {
        breaks.push(BreakingChange::HashAlgorithm);
    }
    
    breaks
}
```
