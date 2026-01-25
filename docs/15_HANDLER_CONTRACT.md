# Handler Contract

**Purpose:** Define the interface that all command handlers must follow. This is the "tight contract" that prevents salad.

**Law:** Handlers access the world only through capabilities. Direct system access is forbidden.

---

## 1. The core truth

The engine does NOT generate business logic.

```
Engine generates:        Human writes:
├── Registry             └── Handlers (in packs)
├── Router               
├── Adapters (CLI/API/MCP/Docs)
├── Schema validation
├── Policy evaluation
└── Receipt wrapping
```

Handlers contain the real product logic, but they're constrained by a contract so tight that "inventing local APIs" becomes impossible.

---

## 2. The Handler trait

```rust
/// The only interface a command handler implements.
/// Everything else comes from the engine.
pub trait CommandHandler: Send + Sync + 'static {
    /// Returns the command_id this handler serves.
    /// Must match exactly one entry in the registry.
    fn command_id(&self) -> &'static str;

    /// Executes the command.
    /// 
    /// # Arguments
    /// - `ctx`: Controlled context with capabilities, auth, policy decision
    /// - `input`: Already validated against input_schema (guaranteed by engine)
    /// 
    /// # Returns
    /// - `Ok(Value)`: Output (will be validated against output_schema by engine)
    /// - `Err(HandlerError)`: Failure (engine converts to deny + receipt)
    /// 
    /// # Contract
    /// - Handler MUST NOT access filesystem, network, or system directly
    /// - Handler MUST use capabilities from ctx for all side effects
    /// - Handler MUST be deterministic given same input + capabilities
    fn run(
        &self,
        ctx: &CommandContext,
        input: serde_json::Value,
    ) -> Result<serde_json::Value, HandlerError>;
}
```

### Why this shape?

| Design choice | Reason |
|---------------|--------|
| `&'static str` for command_id | Compile-time guarantee, no runtime allocation |
| `serde_json::Value` for input | Schema-validated by engine before handler sees it |
| `serde_json::Value` for output | Schema-validated by engine after handler returns |
| `CommandContext` by reference | Handler can't own or mutate context |
| `Result` return | Errors become deny decisions with receipts |
| `Send + Sync + 'static` | Handlers can be called from any thread/runtime |

---

## 3. CommandContext — the controlled world

```rust
/// Everything a handler can access. Nothing else.
pub struct CommandContext {
    // === Identity ===
    /// Who is making this request
    pub actor: ActorId,
    /// Which tenant/org context
    pub tenant: TenantId,
    /// Request correlation ID
    pub request_id: RequestId,
    
    // === Policy (already evaluated) ===
    /// The policy decision (always Allow when handler runs)
    pub policy_decision: PolicyDecision,
    /// Budget remaining after policy check
    pub budget_remaining: Option<Budget>,
    
    // === Capabilities (gated by contract) ===
    /// Filesystem capability (only if contract declares fs effects)
    pub fs: Option<FsCapability>,
    /// Network capability (only if contract declares network effects)
    pub net: Option<NetCapability>,
    /// Ledger capability (only if contract declares ledger effects)
    pub ledger: Option<LedgerCapability>,
    /// External service capability (only if contract declares service effects)
    pub services: Option<ServiceCapability>,
    
    // === Determinism controls ===
    /// Clock (controlled, can be mocked)
    pub clock: &'static dyn Clock,
    /// Random source (controlled, can be seeded)
    pub rng: Option<&'static dyn Rng>,
    
    // === Metadata ===
    /// Command being executed (for logging/tracing)
    pub command_id: &'static str,
    /// Span context for tracing
    pub span_context: Option<SpanContext>,
}
```

### Capability gating

The engine reads the command's `effects` from the contract and constructs `CommandContext` with **only** the declared capabilities:

```yaml
# In contract
commands:
  - id: span.create
    effects: [ledger_write]
    # ...
```

```rust
// Engine creates context
let ctx = CommandContext {
    // ...
    fs: None,                    // Not declared → not available
    net: None,                   // Not declared → not available
    ledger: Some(ledger_cap),    // Declared → available
    services: None,              // Not declared → not available
    // ...
};
```

If a handler tries to use a capability it doesn't have, it gets `None` and must handle it (or panic, which becomes a deny).

---

## 4. Capabilities — controlled side effects

### FsCapability

```rust
/// Controlled filesystem access.
/// Only paths within allowed scope.
pub struct FsCapability {
    /// Root path for all operations
    root: PathBuf,
    /// Allowed operations
    permissions: FsPermissions,
}

pub struct FsPermissions {
    pub read: bool,
    pub write: bool,
    pub create: bool,
    pub delete: bool,
}

impl FsCapability {
    /// Read file (relative to root)
    pub fn read(&self, path: &Path) -> Result<Vec<u8>, FsError>;
    
    /// Write file (relative to root)
    pub fn write(&self, path: &Path, data: &[u8]) -> Result<(), FsError>;
    
    /// List directory (relative to root)
    pub fn list(&self, path: &Path) -> Result<Vec<DirEntry>, FsError>;
    
    /// Check if path exists (relative to root)
    pub fn exists(&self, path: &Path) -> bool;
}
```

**Forbidden:** `std::fs::*` directly. Always use `ctx.fs.as_ref()?.read(...)`.

### NetCapability

```rust
/// Controlled network access.
/// Only allowed hosts/protocols.
pub struct NetCapability {
    /// Allowed hosts (domain or IP)
    allowed_hosts: Vec<HostPattern>,
    /// Allowed protocols
    allowed_protocols: Vec<Protocol>,
    /// HTTP client (pre-configured)
    client: HttpClient,
}

impl NetCapability {
    /// HTTP GET (only to allowed hosts)
    pub async fn get(&self, url: &str) -> Result<Response, NetError>;
    
    /// HTTP POST (only to allowed hosts)
    pub async fn post(&self, url: &str, body: &[u8]) -> Result<Response, NetError>;
    
    /// Check if host is allowed
    pub fn is_allowed(&self, host: &str) -> bool;
}
```

**Forbidden:** `reqwest::*`, `hyper::*`, `std::net::*` directly.

### LedgerCapability

```rust
/// Controlled ledger access.
pub struct LedgerCapability {
    ledger: Arc<dyn Ledger>,
    /// Actor making the request (for attribution)
    actor: ActorId,
}

impl LedgerCapability {
    /// Append entry to ledger
    pub fn append(&self, entry: Entry) -> Result<EntryId, LedgerError>;
    
    /// Query ledger
    pub fn query(&self, filter: Filter) -> Result<Vec<Entry>, LedgerError>;
    
    /// Verify entry
    pub fn verify(&self, entry_id: &EntryId) -> Result<VerifyResult, LedgerError>;
}
```

**Forbidden:** Direct database access, raw SQL, etc.

### ServiceCapability

```rust
/// Controlled access to external services.
pub struct ServiceCapability {
    /// Registered services (by name)
    services: HashMap<String, ServiceClient>,
}

impl ServiceCapability {
    /// Call a registered service
    pub async fn call(
        &self, 
        service: &str, 
        method: &str, 
        input: Value
    ) -> Result<Value, ServiceError>;
    
    /// Check if service is available
    pub fn is_available(&self, service: &str) -> bool;
}
```

**Forbidden:** Direct instantiation of service clients.

### Clock and Rng (determinism controls)

```rust
/// Controlled time source.
pub trait Clock: Send + Sync {
    fn now(&self) -> DateTime<Utc>;
}

/// Controlled randomness.
pub trait Rng: Send + Sync {
    fn next_u64(&self) -> u64;
    fn next_bytes(&self, buf: &mut [u8]);
}
```

**Why controlled?**
- Testing: mock time, seeded random
- Replay: deterministic execution
- Audit: reproducible results

**Forbidden:** `std::time::*`, `chrono::Utc::now()`, `rand::*` directly.

---

## 5. HandlerError — structured failures

```rust
/// Errors that handlers can return.
/// Engine converts these to deny decisions with receipts.
pub enum HandlerError {
    /// Input was valid per schema but semantically wrong
    InvalidInput { 
        field: String, 
        reason: String 
    },
    
    /// Required capability was not available
    MissingCapability { 
        capability: String 
    },
    
    /// External dependency failed
    DependencyFailed { 
        service: String, 
        reason: String 
    },
    
    /// Business rule violation
    BusinessRule { 
        rule: String, 
        reason: String 
    },
    
    /// Internal error (should be rare)
    Internal { 
        message: String 
    },
}
```

**Contract:** Handlers MUST use structured errors. No `anyhow::Error` or `Box<dyn Error>`.

---

## 6. What handlers MUST NOT do

| Forbidden | Why | Use instead |
|-----------|-----|-------------|
| `std::fs::*` | Uncontrolled filesystem | `ctx.fs` capability |
| `std::net::*` | Uncontrolled network | `ctx.net` capability |
| `reqwest::*`, `hyper::*` | Uncontrolled HTTP | `ctx.net` capability |
| `std::time::*`, `chrono::Utc::now()` | Non-deterministic | `ctx.clock` |
| `rand::*` | Non-deterministic | `ctx.rng` |
| `std::env::*` | Uncontrolled config | Injected via context |
| `std::process::*` | Uncontrolled execution | Not allowed (or separate capability) |
| `tokio::spawn` without control | Untracked concurrency | Use structured concurrency |
| `panic!` for control flow | Unstructured errors | Return `HandlerError` |
| `println!`, `eprintln!` | Unstructured output | Use tracing/logging capability |
| Direct database queries | Uncontrolled persistence | `ctx.ledger` or declared service |

### Enforcement

1. **Code review:** PRs touching handlers are reviewed for forbidden patterns
2. **Clippy lints:** Custom lints can flag `std::fs`, `std::net`, etc.
3. **Testing:** Handlers run with mock capabilities; real I/O fails
4. **Future:** WASM isolation (handlers can't access host without capabilities)

---

## 7. Handler registration

Handlers are registered in "packs" — crates that group related handlers.

```rust
// In packs/core_pack/src/lib.rs

use logline_engine::{CommandHandler, HandlerRegistry};

mod span_create;
mod span_close;
mod ledger_query;

/// Register all handlers from this pack
pub fn register(registry: &mut HandlerRegistry) {
    registry.register(Box::new(span_create::SpanCreateHandler));
    registry.register(Box::new(span_close::SpanCloseHandler));
    registry.register(Box::new(ledger_query::LedgerQueryHandler));
}
```

```rust
// In packs/core_pack/src/span_create.rs

use logline_engine::{CommandHandler, CommandContext, HandlerError};
use serde_json::Value;

pub struct SpanCreateHandler;

impl CommandHandler for SpanCreateHandler {
    fn command_id(&self) -> &'static str {
        "span.create"
    }

    fn run(&self, ctx: &CommandContext, input: Value) -> Result<Value, HandlerError> {
        // Get ledger capability (declared in contract)
        let ledger = ctx.ledger.as_ref()
            .ok_or(HandlerError::MissingCapability { 
                capability: "ledger".into() 
            })?;

        // Parse input (already validated by engine)
        let name = input["name"].as_str()
            .ok_or(HandlerError::InvalidInput { 
                field: "name".into(), 
                reason: "must be string".into() 
            })?;

        // Create span entry
        let span_id = format!("span_{}", uuid_from_rng(ctx.rng));
        let entry = Entry::span_created(span_id.clone(), name, ctx.clock.now());

        // Append to ledger (uses capability)
        let entry_id = ledger.append(entry)?;

        // Return output (engine wraps in ReceiptBundle)
        Ok(serde_json::json!({
            "span_id": span_id,
            "entry_id": entry_id,
        }))
    }
}
```

---

## 8. The dispatch pipeline (engine side)

```
Request arrives (CLI/API/MCP)
    ↓
Parse → Invocation { command_id, input, context }
    ↓
Registry lookup → CommandDef
    ↓
Schema validation (input) → reject if invalid
    ↓
Policy evaluation → Allow/Deny/Doubt
    ↓
[Deny] → ReceiptBundle::deny(reason)
[Doubt] → create Ghost → ReceiptBundle::doubt(ghost)
[Allow] → continue
    ↓
Build CommandContext (with capabilities from contract.effects)
    ↓
Call handler.run(ctx, input)
    ↓
[Err] → ReceiptBundle::deny(error)
[Ok] → continue
    ↓
Schema validation (output) → panic if invalid (bug in handler)
    ↓
Canonize output → hash → sign → Receipt
    ↓
Append to ledger (if ledger effect declared)
    ↓
ReceiptBundle::allow(output, receipt, ledger_entry)
    ↓
Return to adapter (CLI/API/MCP renders appropriately)
```

**Key insight:** Handler only runs if policy says Allow. Handler never sees Deny/Doubt cases.

---

## 9. Testing handlers

```rust
#[cfg(test)]
mod tests {
    use super::*;
    use logline_engine::testing::{mock_context, MockLedger, MockClock};

    #[test]
    fn test_span_create() {
        // Create mock capabilities
        let ledger = MockLedger::new();
        let clock = MockClock::fixed("2026-01-24T12:00:00Z");
        
        // Create context with mocks
        let ctx = mock_context()
            .with_ledger(ledger.clone())
            .with_clock(clock)
            .build();

        // Run handler
        let handler = SpanCreateHandler;
        let input = serde_json::json!({ "name": "test-span" });
        let result = handler.run(&ctx, input).unwrap();

        // Assert output
        assert!(result["span_id"].as_str().unwrap().starts_with("span_"));
        
        // Assert side effects
        assert_eq!(ledger.entries().len(), 1);
        assert!(ledger.entries()[0].is_span_created());
    }

    #[test]
    fn test_span_create_without_ledger_capability() {
        // Context without ledger capability
        let ctx = mock_context().build();  // No ledger!

        let handler = SpanCreateHandler;
        let input = serde_json::json!({ "name": "test-span" });
        let result = handler.run(&ctx, input);

        // Should fail with MissingCapability
        assert!(matches!(
            result, 
            Err(HandlerError::MissingCapability { capability }) if capability == "ledger"
        ));
    }
}
```

**Contract:** All handlers must have tests using mock capabilities.

---

## 10. Pack structure

```
packs/
├── core_pack/
│   ├── Cargo.toml
│   ├── src/
│   │   ├── lib.rs           # register() function
│   │   ├── span_create.rs
│   │   ├── span_close.rs
│   │   ├── span_query.rs
│   │   ├── ledger_query.rs
│   │   ├── ledger_verify.rs
│   │   ├── ghost_list.rs
│   │   ├── ghost_resolve.rs
│   │   └── receipt_verify.rs
│   └── tests/
│       └── integration.rs
│
├── advanced_pack/
│   ├── Cargo.toml
│   ├── src/
│   │   ├── lib.rs
│   │   ├── incident_timeline.rs
│   │   ├── blame_trace.rs
│   │   ├── audit_report.rs
│   │   ├── replay_verify.rs
│   │   ├── diff_intentions.rs
│   │   ├── gate_preflight.rs
│   │   ├── pack_bundle.rs
│   │   └── lab_notebook.rs
│   └── tests/
│       └── integration.rs
│
└── pro_pack/  # (if needed for paid features)
    └── ...
```

---

## 11. Summary

| Layer | Who writes | What it does |
|-------|------------|--------------|
| Engine | Us (once) | Dispatch, validation, policy, receipts |
| Codegen | Us (once) | Generate adapters, router, docs |
| Packs | Us (per command) | Business logic via Handler trait |
| Contract | Us (per command) | Define command shape and effects |

| Rule | Enforcement |
|------|-------------|
| Handlers use capabilities only | Code review, lints, mocks |
| Handlers return structured errors | Type system |
| Handlers are deterministic | Controlled clock/rng, testing |
| Handlers don't touch engine internals | Trait boundary |

---

## 12. Relationship to other docs

- **11_CHASSIS_LAW** → Handlers are the "business logic in one place" (rule 5)
- **10_ENGINE_MINIMUM** → Engine calls handlers via dispatch pipeline
- **20_PRODUCT_DECISIONS** → Commands are implemented as handlers
- **21_ADVANCED_COMMANDS** → Advanced commands are handlers in packs

---

## One sentence

> **Handlers implement `CommandHandler`, receive `CommandContext` with gated capabilities, return `Value` or `HandlerError`, and never touch the world directly.**
