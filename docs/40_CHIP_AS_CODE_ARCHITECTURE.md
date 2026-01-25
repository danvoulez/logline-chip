# LogLine × Chip as Code: Definitive Architecture

**Version:** 0.1.0  
**Status:** Canonical Vision  
**Date:** 2026-01-25

---

## 1. The Gap

The current LogLine implementation has:
- ✅ Contracts with declared effects
- ✅ Capability gating
- ✅ Receipts with hashes
- ✅ Tri-state (Allow/Deny/Doubt)

But it's still an **imperative runtime**:
- Handlers are Rust functions that "do things"
- The engine dispatches to handlers
- Capabilities are runtime checks

**Chip as Code** demands something different:
- **Policy Bits** as the atomic unit (not handlers)
- **Composition** as wiring (not function calls)
- **Evaluation** as circuit execution (not imperative code)
- **Materialization** to multiple backends (not just Rust)

---

## 2. The Vision: LogLine as Semantic Chip Runtime

```
┌─────────────────────────────────────────────────────────────────────────┐
│                           INTENTION LAYER                                │
│  ┌─────────────┐    ┌─────────────┐    ┌─────────────┐                  │
│  │ Natural     │    │ TDLN DSL    │    │ Contract    │                  │
│  │ Language    │    │ (formal)    │    │ YAML        │                  │
│  └──────┬──────┘    └──────┬──────┘    └──────┬──────┘                  │
│         │                  │                  │                          │
│         └──────────────────┼──────────────────┘                          │
│                            ▼                                             │
│                   ┌────────────────┐                                     │
│                   │  TDLN Core     │  ← Semantic ISA                     │
│                   │  (Canonical    │                                     │
│                   │   AST + Proof) │                                     │
│                   └────────┬───────┘                                     │
└────────────────────────────┼────────────────────────────────────────────┘
                             │
┌────────────────────────────┼────────────────────────────────────────────┐
│                            ▼                                             │
│                   ┌────────────────┐                                     │
│                   │ SEMANTIC CHIP  │  ← Compilable Policy Graph          │
│                   │                │                                     │
│                   │ ┌────┐ ┌────┐  │                                     │
│                   │ │ P₁ │→│ P₂ │  │  Policy Bits (transistors)          │
│                   │ └────┘ └────┘  │                                     │
│                   │    ↘   ↙       │                                     │
│                   │   ┌────┐       │                                     │
│                   │   │ Pₙ │       │  Wiring (composition)               │
│                   │   └────┘       │                                     │
│                   └────────┬───────┘                                     │
│                            │                                             │
│              SEMANTIC CHIP LAYER                                         │
└────────────────────────────┼────────────────────────────────────────────┘
                             │
         ┌───────────────────┼───────────────────┐
         │                   │                   │
         ▼                   ▼                   ▼
┌─────────────────┐ ┌─────────────────┐ ┌─────────────────┐
│ SOFTWARE        │ │ LOGLINE ENGINE  │ │ HARDWARE        │
│ RUNTIME         │ │ (Rust+Receipts) │ │ (Verilog/FPGA)  │
│ (Python/WASM)   │ │                 │ │                 │
└─────────────────┘ └─────────────────┘ └─────────────────┘
         │                   │                   │
         └───────────────────┼───────────────────┘
                             │
                             ▼
                   ┌────────────────┐
                   │    LEDGER      │  ← Append-only truth
                   │  (Receipts,    │
                   │   Proofs,      │
                   │   DNA Anchors) │
                   └────────────────┘
```

---

## 3. Core Concepts Mapping

### 3.1 Policy Bit = Semantic Transistor

```rust
/// The atomic unit of semantic computation.
/// Maps context → {0, 1} (Allow/Deny)
/// 
/// In hardware: combinatorial logic
/// In software: pure function
/// In LogLine: the smallest auditable decision
pub struct PolicyBit {
    pub id: PolicyBitId,
    pub name: String,
    pub description: String,
    
    /// The condition as canonical AST
    pub condition: Expression,
    
    /// What happens if evaluation fails
    pub fallback: Decision,
    
    /// Cryptographic identity
    pub hash: CanonHash,
}

impl PolicyBit {
    /// P_i(context) → {0, 1}
    pub fn evaluate(&self, context: &Context) -> Decision {
        match eval_expression(&self.condition, context) {
            Ok(true) => Decision::Allow,
            Ok(false) => Decision::Deny,
            Err(_) => self.fallback,
        }
    }
}
```

### 3.2 Semantic Chip = Policy Graph

```rust
/// A compilable graph of Policy Bits.
/// This is the "chip" that can be materialized to any backend.
pub struct SemanticChip {
    pub id: ChipId,
    pub name: String,
    pub version: Version,
    
    /// The policy bits (nodes)
    pub policies: Vec<PolicyBit>,
    
    /// How they're wired (edges)
    pub wiring: Wiring,
    
    /// Named outputs
    pub outputs: Vec<Output>,
    
    /// Canonical hash of the entire chip
    pub hash: CanonHash,
}

pub enum Wiring {
    /// All must be true (AND gate)
    All(Vec<PolicyBitId>),
    
    /// Any must be true (OR gate)
    Any(Vec<PolicyBitId>),
    
    /// Sequential evaluation with short-circuit
    Sequential(Vec<PolicyBitId>),
    
    /// Majority voting
    Majority(Vec<PolicyBitId>),
    
    /// Weighted combination
    Weighted {
        policies: Vec<PolicyBitId>,
        weights: Vec<f64>,
        threshold: f64,
    },
    
    /// Custom graph
    Graph {
        nodes: Vec<PolicyBitId>,
        edges: Vec<(PolicyBitId, PolicyBitId)>,
        aggregator: Aggregator,
    },
}
```

### 3.3 Capabilities = Chip Mode (Enabled Lines)

```rust
/// Capabilities are NOT runtime checks.
/// They're the "mode" the chip is configured in.
/// Like setting which lines on a physical chip are active.
pub struct ChipMode {
    /// Which effects are enabled (like GPIO pins)
    pub enabled_effects: HashSet<Effect>,
    
    /// Which policy bits are active
    pub active_policies: HashSet<PolicyBitId>,
    
    /// Scoped permissions (like address spaces)
    pub scopes: HashMap<Effect, Scope>,
}

impl ChipMode {
    /// Conservative mode: only read, no external effects
    pub fn conservative() -> Self {
        Self {
            enabled_effects: hashset![Effect::Read],
            active_policies: HashSet::new(), // All policies active
            scopes: HashMap::new(),
        }
    }
    
    /// Check if an effect is allowed (O(1) lookup, not runtime logic)
    pub fn allows(&self, effect: Effect) -> bool {
        self.enabled_effects.contains(&effect)
    }
}
```

### 3.4 Receipt = Chip Telemetry

```rust
/// Receipt is not "what happened".
/// Receipt is the TELEMETRY of the chip execution.
pub struct ChipTelemetry {
    /// Which chip was executed
    pub chip_id: ChipId,
    pub chip_hash: CanonHash,
    
    /// The mode it ran in
    pub mode: ChipMode,
    
    /// Input (canonicalized)
    pub input: CanonSlot,
    
    /// Each policy bit's decision
    pub policy_decisions: Vec<PolicyDecision>,
    
    /// Final output
    pub output: CanonSlot,
    
    /// Aggregated decision
    pub decision: Decision,
    
    /// If Doubt, what triggered it
    pub ghost: Option<Ghost>,
    
    /// Cryptographic proof of execution
    pub proof: ExecutionProof,
}

pub struct PolicyDecision {
    pub policy_id: PolicyBitId,
    pub policy_hash: CanonHash,
    pub input_context: CanonHash,
    pub decision: Decision,
    pub evaluation_ns: u64,
}

pub struct ExecutionProof {
    /// Hash chain: input → policy₁ → policy₂ → ... → output
    pub hash_chain: Vec<CanonHash>,
    
    /// Timestamp
    pub timestamp: DateTime<Utc>,
    
    /// Signature (optional)
    pub signature: Option<Signature>,
}
```

---

## 4. The Engine as Chip Runtime

The engine's job changes from "dispatch to handlers" to "materialize and execute chips":

```rust
pub struct ChipRuntime {
    /// Loaded semantic chips
    chips: HashMap<ChipId, SemanticChip>,
    
    /// Default mode (conservative)
    default_mode: ChipMode,
    
    /// Ledger for telemetry
    ledger: Box<dyn Ledger>,
    
    /// Continuity emitter
    continuity: Box<dyn ContinuityEmitter>,
}

impl ChipRuntime {
    /// Execute a chip with given input
    pub fn execute(
        &self,
        chip_id: &ChipId,
        input: Value,
        mode: Option<ChipMode>,
    ) -> Result<ChipTelemetry> {
        let chip = self.chips.get(chip_id)
            .ok_or(Error::ChipNotFound)?;
        
        let mode = mode.unwrap_or_else(|| self.default_mode.clone());
        
        // 1. Canonicalize input
        let input_canon = canonize(&input);
        let input_cid = cid(&input_canon);
        
        // 2. Check if chip's required effects are enabled
        for policy in &chip.policies {
            let required_effects = extract_effects(&policy.condition);
            for effect in required_effects {
                if !mode.allows(effect) {
                    return Ok(ChipTelemetry::denied(
                        chip,
                        mode,
                        input_canon,
                        format!("Effect {:?} not allowed", effect),
                    ));
                }
            }
        }
        
        // 3. Evaluate each policy bit
        let context = Context::from_value(&input_canon);
        let mut policy_decisions = Vec::new();
        let mut hash_chain = vec![input_cid.clone()];
        
        for policy in &chip.policies {
            let start = Instant::now();
            let decision = policy.evaluate(&context);
            let elapsed = start.elapsed().as_nanos() as u64;
            
            let decision_hash = cid(&canonize(&json!({
                "policy": policy.hash,
                "input": input_cid,
                "decision": decision,
            })));
            hash_chain.push(decision_hash.clone());
            
            policy_decisions.push(PolicyDecision {
                policy_id: policy.id.clone(),
                policy_hash: policy.hash.clone(),
                input_context: input_cid.clone(),
                decision,
                evaluation_ns: elapsed,
            });
        }
        
        // 4. Aggregate according to wiring
        let final_decision = self.aggregate(&chip.wiring, &policy_decisions);
        
        // 5. Generate output
        let output = self.generate_output(chip, &policy_decisions, final_decision);
        let output_canon = canonize(&output);
        let output_cid = cid(&output_canon);
        hash_chain.push(output_cid.clone());
        
        // 6. Build telemetry
        let telemetry = ChipTelemetry {
            chip_id: chip.id.clone(),
            chip_hash: chip.hash.clone(),
            mode,
            input: CanonSlot { raw: input, canon: input_canon, cid: input_cid },
            policy_decisions,
            output: CanonSlot { raw: output.clone(), canon: output_canon, cid: output_cid },
            decision: final_decision,
            ghost: if final_decision == Decision::Doubt {
                Some(self.create_ghost(&policy_decisions))
            } else {
                None
            },
            proof: ExecutionProof {
                hash_chain,
                timestamp: Utc::now(),
                signature: None,
            },
        };
        
        // 7. Append to ledger
        self.ledger.append(&telemetry)?;
        
        // 8. Emit continuity
        self.continuity.emit(&telemetry)?;
        
        Ok(telemetry)
    }
    
    fn aggregate(&self, wiring: &Wiring, decisions: &[PolicyDecision]) -> Decision {
        match wiring {
            Wiring::All(ids) => {
                let relevant: Vec<_> = decisions.iter()
                    .filter(|d| ids.contains(&d.policy_id))
                    .collect();
                if relevant.iter().all(|d| d.decision == Decision::Allow) {
                    Decision::Allow
                } else if relevant.iter().any(|d| d.decision == Decision::Doubt) {
                    Decision::Doubt
                } else {
                    Decision::Deny
                }
            }
            Wiring::Any(ids) => {
                let relevant: Vec<_> = decisions.iter()
                    .filter(|d| ids.contains(&d.policy_id))
                    .collect();
                if relevant.iter().any(|d| d.decision == Decision::Allow) {
                    Decision::Allow
                } else if relevant.iter().any(|d| d.decision == Decision::Doubt) {
                    Decision::Doubt
                } else {
                    Decision::Deny
                }
            }
            // ... other wiring types
        }
    }
}
```

---

## 5. Commands as Chips

In this model, LogLine commands ARE semantic chips:

```yaml
# commands/demo.ping.yml becomes:
chip:
  id: demo.ping
  version: 1
  
  policies:
    - id: input_valid
      name: "Input schema valid"
      condition:
        type: function_call
        function: schema_valid
        arguments:
          - { type: context_ref, path: ["input"] }
          - { type: literal, value: { type: object, properties: { message: { type: string } } } }
      fallback: deny
      
    - id: no_dangerous_effects
      name: "No dangerous effects required"
      condition:
        type: literal
        value: true  # demo.ping has no effects
      fallback: deny
      
  wiring:
    type: all
    policies: [input_valid, no_dangerous_effects]
    
  outputs:
    - name: allow_ping
      source: wiring
      
  # Metadata for surfaces (CLI/API/MCP)
  expose:
    cli:
      path: [demo, ping]
    api:
      method: POST
      path: /demo/ping
    mcp:
      tool: demo_ping
```

---

## 6. Materialization Drivers

The same chip can be compiled to multiple backends:

### 6.1 Rust Runtime (Current LogLine)

```rust
impl MaterializationDriver for RustDriver {
    fn materialize(&self, chip: &SemanticChip) -> Result<Box<dyn Executable>> {
        // Generate Rust code that evaluates the chip
        // This is what the current handlers do, but generated
        Ok(Box::new(RustChipExecutor::new(chip)))
    }
}
```

### 6.2 Python Runtime

```python
def materialize_to_python(chip: SemanticChip) -> str:
    """Generate Python code for the chip"""
    code = []
    code.append(f"# Semantic Chip: {chip.name}")
    code.append(f"# Hash: {chip.hash}")
    code.append("")
    code.append("def evaluate(context: dict) -> bool:")
    
    for policy in chip.policies:
        code.append(f"    # Policy: {policy.name}")
        expr = transpile_expression_to_python(policy.condition)
        code.append(f"    {policy.id} = {expr}")
    
    code.append("")
    code.append(f"    # Wiring: {chip.wiring.type}")
    if chip.wiring.type == "all":
        policies = " and ".join(chip.wiring.policies)
        code.append(f"    return {policies}")
    
    return "\n".join(code)
```

### 6.3 Verilog (Hardware)

```verilog
/*
 * Semantic Chip: demo_ping
 * Hash: b3:abc123...
 * Generated by LogLine Verilog Driver
 */
module demo_ping (
    input wire clk,
    input wire [255:0] input_hash,
    input wire schema_valid,
    output wire allow_ping
);
    // Policy: input_valid
    wire policy_input_valid;
    assign policy_input_valid = schema_valid;
    
    // Policy: no_dangerous_effects
    wire policy_no_effects;
    assign policy_no_effects = 1'b1;  // Always true
    
    // Wiring: ALL
    assign allow_ping = policy_input_valid & policy_no_effects;
    
endmodule
```

### 6.4 SQL (Database)

```sql
-- Semantic Chip: demo.ping
-- Hash: b3:abc123...

CREATE OR REPLACE FUNCTION evaluate_demo_ping(
    p_input JSONB
) RETURNS TABLE (
    decision TEXT,
    policy_decisions JSONB
) AS $$
DECLARE
    v_input_valid BOOLEAN;
    v_no_effects BOOLEAN := TRUE;
BEGIN
    -- Policy: input_valid
    v_input_valid := jsonb_typeof(p_input->'message') = 'string';
    
    -- Wiring: ALL
    decision := CASE 
        WHEN v_input_valid AND v_no_effects THEN 'allow'
        ELSE 'deny'
    END;
    
    policy_decisions := jsonb_build_object(
        'input_valid', v_input_valid,
        'no_effects', v_no_effects
    );
    
    RETURN NEXT;
END;
$$ LANGUAGE plpgsql;
```

---

## 7. TDLN Integration

The TDLN Core from your paper becomes the canonical intermediate representation:

```
User: "Premium users can download if they have quota"
            ↓
      [TDLN Translator]
            ↓
┌─────────────────────────────────────────┐
│ TDLN Core AST                           │
│                                         │
│ semantic_unit:                          │
│   name: premium_download                │
│   policies:                             │
│     - policy_bit:                       │
│         name: is_premium                │
│         condition:                      │
│           binary: EQ                    │
│           left: context.user.tier       │
│           right: "premium"              │
│     - policy_bit:                       │
│         name: has_quota                 │
│         condition:                      │
│           binary: GT                    │
│           left: context.user.quota      │
│           right: 0                      │
│   wiring: all(is_premium, has_quota)    │
│                                         │
│ proof:                                  │
│   source_hash: abc123...                │
│   translation_steps: [...]              │
└─────────────────────────────────────────┘
            ↓
      [Chip Compiler]
            ↓
┌─────────────────────────────────────────┐
│ Semantic Chip (LogLine format)          │
│                                         │
│ chip_id: premium_download               │
│ chip_hash: def456...                    │
│ policies: [...]                         │
│ wiring: All([is_premium, has_quota])    │
└─────────────────────────────────────────┘
            ↓
      [Materialization]
            ↓
    ┌───────┴───────┐
    ↓               ↓
[Rust Handler] [Verilog HDL]
```

---

## 8. What Changes in the Codebase

### Current Structure:
```
crates/
├── logline-engine/
│   ├── handlers/        # Imperative Rust code
│   │   ├── demo.rs
│   │   └── ledger.rs
│   └── engine.rs        # Dispatcher
```

### Chip as Code Structure:
```
crates/
├── logline-engine/
│   ├── chip/
│   │   ├── mod.rs           # SemanticChip, PolicyBit
│   │   ├── evaluate.rs      # Expression evaluator
│   │   └── wiring.rs        # Aggregation logic
│   ├── runtime/
│   │   ├── mod.rs           # ChipRuntime
│   │   ├── mode.rs          # ChipMode (capabilities)
│   │   └── telemetry.rs     # Receipt generation
│   ├── materialize/
│   │   ├── mod.rs           # Driver trait
│   │   ├── rust.rs          # Rust backend
│   │   ├── python.rs        # Python backend
│   │   └── verilog.rs       # Hardware backend
│   └── tdln/
│       ├── mod.rs           # TDLN Core types
│       ├── translator.rs    # NL/DSL → Core
│       └── compiler.rs      # Core → Chip
├── chips/                   # Compiled chips (instead of handlers)
│   └── generated/
│       ├── demo_ping.chip.json
│       └── ledger_append.chip.json
```

---

## 9. Migration Path

1. **Phase 1: Keep current handlers, add chip representation**
   - Commands have both handler (legacy) and chip (new)
   - Engine can use either

2. **Phase 2: Generate handlers from chips**
   - Rust handlers are generated from chip definitions
   - Hand-written handlers deprecated

3. **Phase 3: Pure chip execution**
   - Engine only executes chips
   - Handlers don't exist as a concept

4. **Phase 4: Multi-backend**
   - Same chip → Rust, Python, Verilog, SQL
   - LogLine becomes a semantic compiler

---

## 10. The One Sentence

> **A LogLine command is a Semantic Chip: a graph of Policy Bits with canonical wiring. The engine materializes the chip into executable form, runs it with capability-gated context, and emits telemetry to the ledger. Hardware is just one backend choice.**
