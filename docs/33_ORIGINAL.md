# ORIGINAL — O que é LogLine (não é só "mais um codegen")

**Purpose:** Document concepts that are LogLine's contribution — not copied, not adapted, but invented here.

---

## 1. Canon as law of proof

### The concept
**Every cryptographic proof (hash, signature, verification) must derive from canonized bytes.**

This is not just "use consistent serialization" — it's a **first-class architectural constraint**.

### Why it's original

Other systems canonize *when convenient*. LogLine canonizes *always, by law*.

- JWS (RFC 7515) recommends canonical JSON but doesn't enforce it
- Most APIs hash whatever JSON they receive
- Verification often fails silently due to serialization differences

LogLine makes `canonize()` the **only path to bytes for proofs**:

```rust
// This is the ONLY way to get hashable bytes
impl ReceiptBundle {
    fn hash(&self) -> Hash {
        let bytes = json_atomic::canonize(&self.output)?;
        blake3::hash(&bytes)
    }
}

// This is FORBIDDEN
fn bad_hash(value: &Value) -> Hash {
    let bytes = serde_json::to_vec(value)?;  // ❌ Non-deterministic
    blake3::hash(&bytes)
}
```

### What it enables

1. **Reproducible verification** — same content, same hash, always
2. **Cross-implementation compatibility** — any canonizer produces same bytes
3. **Audit trail integrity** — proofs don't break over time
4. **Trust foundation** — if you can't reproduce the hash, you can't trust it

---

## 2. ReceiptBundle as mandatory output

### The concept
**Every command execution returns output + proof + status. No exceptions.**

Not "return output, optionally attach proof" — **output without proof is forbidden**.

### Why it's original

Most systems treat receipts/proofs as optional:
- "Add audit logging if you need compliance"
- "Sign responses for security-critical endpoints"
- "Return metadata for debugging"

LogLine inverts this: **proof is default, absence is violation**.

```rust
// Engine ALWAYS returns this
struct ReceiptBundle {
    output: Value,           // What happened
    receipt: Receipt,        // Proof it happened
    status: TriState,        // How it resolved
    ledger_entry: Option<EntryId>,  // Where it's recorded
    ghost: Option<GhostId>,  // If doubt, the ghost
}

// This signature is FORBIDDEN in engine
fn execute(input: Input) -> Output  // ❌ No proof
fn execute(input: Input) -> Result<Output, Error>  // ❌ Still no proof
```

### What it enables

1. **Accountability by default** — can't have unverifiable outputs
2. **Audit trail completeness** — every action has proof
3. **Trust without trust** — verify without trusting the system
4. **Dispute resolution** — receipts settle arguments

---

## 3. Ghost as formal doubt state

### The concept
**Doubt is not an error, not a failure, not "needs retry" — it's a first-class state with its own object.**

When the system cannot confidently allow or deny, it creates a **Ghost** — a formal representation of uncertainty.

### Why it's original

Every system I know uses binary outcomes:
- Success/Failure
- Allow/Deny  
- OK/Error
- True/False

What happens to "I don't know"? It becomes an error, a retry, or silent success.

LogLine adds a third state with formal semantics:

```rust
enum PolicyDecision {
    Allow,
    Deny(DenyReason),
    Doubt(DoubtReason),  // ← The original contribution
}

// Doubt creates a Ghost
if decision == Doubt(reason) {
    let ghost = Ghost {
        id: generate_ghost_id(),
        invocation: invocation.clone(),
        reason: reason,
        created_at: now(),
        status: GhostStatus::Pending,
    };
    ledger.append(GhostCreated(ghost));
    return ReceiptBundle::doubt(ghost);
}
```

### What it enables

1. **Explicit uncertainty** — "I don't know" is a valid answer
2. **Human-in-the-loop** — ghosts queue for human review
3. **Partial success** — doubt doesn't discard work done
4. **Audit honesty** — record shows uncertainty, not false confidence

### Ghost lifecycle

```
Intent → Policy → Doubt → Ghost created → Human review → Allow or Deny
                    ↓
              Ledger records ghost
                    ↓
              Ghost resolves (allow/deny)
                    ↓
              Ledger records resolution
```

---

## 4. Ledger as identity substrate

### The concept
**"Who you are" is not a credential or attribute — it's your trajectory of recorded actions.**

Identity emerges from behavior over time, not from claims at registration.

### Why it's original

Traditional identity:
- "I am Dan" (claim)
- "Here's my passport" (credential)
- "I have role X" (attribute)

LogLine identity:
- "Here's my ledger" (trajectory)
- "These are my actions" (receipts)
- "This is what I've done" (history)

```rust
// Traditional: identity is input
fn authorize(user: User, action: Action) -> bool {
    user.roles.contains(action.required_role)
}

// LogLine: identity is trajectory
fn authorize(ledger: &Ledger, actor: ActorId, action: Action) -> PolicyDecision {
    let trajectory = ledger.query_by_actor(actor);
    let trust_score = compute_trust(trajectory);
    let risk = assess_risk(action);
    
    if trust_score > risk.threshold {
        Allow
    } else if trust_score < risk.min_threshold {
        Deny(InsufficientTrajectory)
    } else {
        Doubt(NeedsReview)
    }
}
```

### What it enables

1. **Behavioral trust** — trust earned, not claimed
2. **Trajectory analysis** — patterns reveal identity
3. **Sybil resistance** — fake identities lack trajectory
4. **Reputation portability** — ledger is proof of history

---

## 5. TDLN as intention compiler

### The concept
**Natural language intent is compiled/normalized before becoming action.**

Not "parse NL into command" — **compile NL into deterministic representation, or reject**.

### Why it's original

Most NL→action systems:
1. Parse intent with LLM
2. Map to closest command
3. Execute with best-effort parameters
4. Hope it's what user meant

TDLN (Truth-Determining Language Network):
1. Parse intent into TDLN representation
2. **Compile** to canonical form (or fail with doubt)
3. **Verify** compilation is deterministic
4. Execute only if compilation succeeds

```rust
// Standard NL→action
fn execute_intent(nl: &str) -> Result<Output> {
    let command = llm.parse_command(nl)?;  // Hope this is right
    engine.dispatch(command)  // Execute anyway
}

// TDLN compilation
fn compile_intent(nl: &str) -> CompilationResult {
    let ast = tdln.parse(nl)?;
    let canonical = tdln.normalize(ast)?;
    
    // Verify determinism
    let reparse = tdln.parse(&canonical.to_string())?;
    let renormalize = tdln.normalize(reparse)?;
    
    if canonical != renormalize {
        return Doubt(NonDeterministicCompilation);
    }
    
    Allow(canonical)
}
```

### What it enables

1. **Intent verification** — user confirms compiled form
2. **Deterministic execution** — same intent, same action
3. **Audit clarity** — ledger shows normalized intent
4. **Doubt on ambiguity** — unclear intent doesn't execute

---

## Summary

| Original concept | One-line |
|------------------|----------|
| Canon as law | Proofs derive from canonized bytes, always |
| ReceiptBundle mandatory | No output without proof |
| Ghost as doubt state | Uncertainty is formal, not error |
| Ledger as identity | Trajectory is who you are |
| TDLN compilation | Intent compiles or doubts |
| Skin-in-the-game narrative | 1ª pessoa como superfície oficial |
| Capability-gated cognition | Lens limits what agent can see/touch |
| Anchors as canonical citations | Hash via canonize, drift detectable |
| Continuity as infrastructure | Narrative + Handover are engine outputs, not UX |

---

## Why these matter together

Each original concept reinforces the others:

- **Canon** enables **ReceiptBundle** (reproducible proofs)
- **ReceiptBundle** populates **Ledger** (complete audit trail)
- **Ledger** enables **identity-as-trajectory** (behavioral trust)
- **Ghost** captures **doubt** (honest uncertainty)
- **TDLN** generates **canonical intents** (deterministic input)

This is the LogLine differential. Everything else is (gratefully) copied or adapted.

---

## Defending originality

When someone says "this is just X":

| Claim | Response |
|-------|----------|
| "Canon is just JSON canonicalization" | Yes, but as architectural law, not convenience |
| "Receipts are just audit logs" | No — mandatory, verified, with tri-state |
| "Ghosts are just error handling" | No — first-class objects with lifecycle |
| "Ledger identity is just reputation" | No — trajectory is substrate, not score |
| "TDLN is just NL parsing" | No — compilation with determinism check |

The originality is not in the components, but in making them **mandatory, integrated, and formal**.
