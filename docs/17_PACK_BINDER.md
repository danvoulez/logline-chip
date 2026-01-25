# 17 — Pack Binder (Registry ↔ Handlers) — Canonical

**Version:** 0.2.0  
**Status:** Canonical (Chassis)  
**Last updated:** 2026-01-24

---

## A Lei Fractal do LogLine (Lembrete Operacional)

> **Um sistema que não consegue explicar a própria construção não merece governar nada.**

LogLine é metalinguístico: ele descreve ações enquanto as executa, e executa apenas aquilo que pode descrever.

A mesma estrutura que governa uma ação governa a construção do próprio sistema:

**Identidade → Política → Registro → Execução → Prova → Memória**

Se algo viola esta lei, não é LogLine.

---

## 0. Propósito

Este documento define o **Pack Binder**, a arquitetura que conecta:

- **Registry (contract-generated)**: o que existe e como é descrito
- **Handlers (pack-provided)**: como roda na prática
- **Engine (enforced)**: o guardião que garante que a bijeção é verdadeira

O Pack Binder existe para impedir a salada:

- nenhum comando nasce "por fora"
- nenhuma superfície inventa comportamento
- nenhum handler tem poder sem capability
- nenhum release é real sem receipt

---

## 1. Princípio: Registry descreve, Packs executam, Engine impõe

### 1.1 Registry é descrição canônica

O Registry é **gerado do contract** e define, para cada `command_id`:

- schemas (input/output)
- policy/effects (o ISA de side-effects permitido)
- docs/help/examples
- exposure (CLI/API/MCP/DOCS)
- lifecycle (stable/deprecated/tombstoned)

> **Regra:** Registry não aponta para código. Ele descreve realidade, não implementa realidade.

### 1.2 Packs fornecem execução

Packs são crates que fornecem handlers e registram execução:

- `command_id -> Handler`

> **Regra:** Packs não definem "o que existe". Packs implementam "como roda" para o que já existe no Registry.

### 1.3 Engine é o juiz

O Engine constrói os dois mapas (registry + handlers) e roda a verificação:

- se há **buraco**, o sistema não sobe
- se há **excesso**, o sistema não sobe (ou exige tombstone explícito)
- se há **escape**, capability gating impede

> **Regra:** Se o Engine não consegue provar a construção, ele recusa governar.

---

## 2. A bijeção (a regra que impede drift)

O sistema exige uma bijeção entre:
- **Set R**: `command_id`s no Registry (ativos / replayable)
- **Set H**: `command_id`s registrados por packs

### 2.1 Regra de completude

Para todo `id ∈ R` que seja **runnable**, deve existir `id ∈ H`.

Caso contrário: **BootError.MissingHandler(id)**.

### 2.2 Regra de pureza (sem fantasmas)

Para todo `id ∈ H`, deve existir `id ∈ R`.

Caso contrário: **BootError.ExtraHandler(id)**  
(ou permitido apenas se o Registry declarar explicitamente `tombstoned` e "replay-only").

### 2.3 Regra de lifecycle

O Registry decide o estado:

| Lifecycle | Runnable | Handler required | Surfaces expose |
|-----------|----------|------------------|-----------------|
| `stable` | ✓ | ✓ | ✓ |
| `deprecated` | ✓ | ✓ | ✓ (com warning) |
| `tombstoned` | ✗ (ou replay-only) | opcional (replay) | ✗ |

> **Regra:** Nada é deletado. Comandos morrem por tombstone, não por esquecimento.

---

## 3. Estruturas formais

### 3.1 RegistryEntry (gerado)

```rust
struct RegistryEntry {
    command_id: &'static str,
    input_schema_id: &'static str,
    output_schema_id: &'static str,
    effects: &'static [&'static str],
    lifecycle: Lifecycle,
    surfaces: Surfaces,
    docs: DocsMeta,
    examples: &'static [Example],
}

enum Lifecycle {
    Stable,
    Deprecated { message: &'static str, since: &'static str },
    Tombstoned { reason: &'static str, since: &'static str },
}
```

### 3.2 HandlerRegistry (runtime)

```rust
struct HandlerRegistry {
    handlers: HashMap<String, Arc<dyn Handler>>,
}

impl HandlerRegistry {
    /// The ONLY way execution enters the system
    pub fn add(&mut self, command_id: &str, handler: Arc<dyn Handler>) {
        self.handlers.insert(command_id.to_string(), handler);
    }
}
```

> **Regra:** O único lugar em que execução "entra" no sistema é `HandlerRegistry.add()`.

### 3.3 Pack trait

```rust
/// Every pack implements this. Nothing more.
pub trait Pack {
    fn register(&self, registry: &mut HandlerRegistry);
}
```

### 3.4 Handler trait (anti-salada)

```rust
pub trait Handler: Send + Sync + 'static {
    fn command_id(&self) -> &'static str;
    
    fn run(
        &self,
        ctx: &CommandContext,  // meta + capabilities + policy result
        input: Value,          // already validated
    ) -> HandlerResult;        // Allow/Deny/Doubt
}

pub enum HandlerResult {
    Allow(Value),
    Deny(DenyReason),
    Doubt(DoubtReason),
}
```

> **Regra:** Handler NÃO retorna ReceiptBundle. Receipts pertencem ao Engine.

---

## 4. Boot sequence (como o sistema prova sua construção)

```
┌─────────────────────────────────────────────────────────────────┐
│                        ENGINE BOOT                              │
│                                                                 │
│  1. Load Registry (from generated contract)                     │
│     └─ Parse command definitions, schemas, effects              │
│                                                                 │
│  2. Init HandlerRegistry (empty)                                │
│     └─ handlers: HashMap::new()                                 │
│                                                                 │
│  3. Call packs.register() (pack-provided handlers)              │
│     └─ core_pack.register(&mut handler_registry)                │
│     └─ advanced_pack.register(&mut handler_registry)            │
│                                                                 │
│  4. VerifyBindings (bijection + lifecycle)                      │
│     └─ Check: ∀ id ∈ R_runnable → id ∈ H                        │
│     └─ Check: ∀ id ∈ H → id ∈ R                                 │
│     └─ If fail → BootError (system does not start)              │
│                                                                 │
│  5. Freeze (create immutable Engine)                            │
│     └─ No structural mutation after this point                  │
│     └─ Engine ready to dispatch                                 │
│                                                                 │
└─────────────────────────────────────────────────────────────────┘
```

Se qualquer passo falhar, o sistema não sobe.

**Isso é o dogfooding:** o sistema só existe se puder explicar a própria existência.

---

## 5. VerifyBindings (enforcement mecânico)

```rust
fn verify_bindings(
    registry: &Registry,
    handlers: &HandlerRegistry,
) -> Result<(), BootError> {
    // 5.1 Missing handlers
    for entry in registry.runnable_entries() {
        if !handlers.contains(&entry.command_id) {
            return Err(BootError::MissingHandler(entry.command_id));
        }
    }
    
    // 5.2 Extra handlers (ghosts)
    for command_id in handlers.keys() {
        if !registry.contains(command_id) {
            return Err(BootError::ExtraHandler(command_id));
        }
    }
    
    // 5.3 Surface exposure gate (optional but recommended)
    // Generally avoided because surfaces are generated from registry
    
    // 5.4 Effects/capabilities sanity (v1.1+)
    // - capabilities minted ⊆ effects declared
    // - syscalls without capability don't exist
    // - every syscall generates SyscallReceipt
    
    Ok(())
}
```

---

## 6. Dispatch under the binder (execução real)

### 6.1 Execução é sempre:

```
Lookup → Validate → Policy → MintCaps → RunHandler → Canon → Receipt → Ledger
```

| Step | Who | What |
|------|-----|------|
| Lookup | Registry | Find command definition |
| Validate | Engine | Check input against schema |
| Policy | Engine | Evaluate allow/deny/doubt, refine budget |
| MintCaps | Engine | Create CapabilitySet with only permitted lines |
| RunHandler | Handler | Execute via `ctx.caps.*` only |
| Canon | Engine | Canonize output (`json_atomic::canonize`) |
| Receipt | Engine | Generate ReceiptBundle + SyscallReceipts |
| Ledger | Engine | Append events (append-only) |

### 6.2 Tri-state é realidade

| Decision | What happens |
|----------|--------------|
| **Allow** | output + receipts + ledger events |
| **Deny** | receipts proving the refusal (not just error text) |
| **Doubt** | Ghost formal (if_doubt) with receipts |

> Onde falta evidência, não se inventa decisão: registra-se a dúvida.

---

## 7. O que isso torna impossível (o legado prático)

Com o Pack Binder, LogLine torna **impossível**:

| Impossible | Why |
|------------|-----|
| Adicionar comando pela CLI "na mão" | CLI is generated from registry |
| Handler "solto" sem contract | BootError.ExtraHandler |
| Comando descrito sem execução | BootError.MissingHandler |
| Drift entre superfícies e catálogo | Surfaces generated from registry |
| Side effects fora de policy | Capability-gated |
| Execução sem receipt | Engine-owned receipts |
| Output/prova instável | Canon-first |

**Se algo disso acontece, não é LogLine — é outra coisa.**

---

## 8. Minimal public API

### Engine

```rust
impl Engine {
    /// Boot the engine from contract and packs
    /// Fails if bijection is violated
    pub fn boot(
        contract_registry: Registry,
        packs: Vec<Box<dyn Pack>>,
    ) -> Result<Engine, BootError>;
    
    /// Dispatch a command
    /// Returns ReceiptBundle (always)
    pub fn dispatch(&self, invocation: Invocation) -> ReceiptBundle;
}
```

### Pack

```rust
pub trait Pack {
    fn register(&self, registry: &mut HandlerRegistry);
}
```

### No mais:

- Surfaces só chamam `dispatch()`
- Codegen só gera registry/surfaces/docs

---

## 9. Relationship to other docs

| Doc | Relationship |
|-----|--------------|
| 10_ENGINE_MINIMUM | Pack Binder implements the dispatch pipeline |
| 11_CHASSIS_LAW | Rules 4-6 (surfaces are shells) enforced by binder |
| 12_CHASSIS_REFERENCES | Capability gating is enforced at MintCaps step |
| 15_HANDLER_CONTRACT | Handler trait defined here is implemented by packs |
| 16_ARCHITECTURE_OVERVIEW | Pack Binder is the glue between Layer 2 and Layer 3 |

---

## 10. One sentence (para PR review)

> **Registry defines what exists. Packs define how it runs. Engine enforces the bijection, capability-gates reality, canonizes proofs, and returns receipts.**
