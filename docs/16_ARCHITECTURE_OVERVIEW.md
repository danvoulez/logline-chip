# Architecture Overview

**Purpose:** Show how all the pieces fit together. The "map" of LogLine.

**One sentence:** Contract → Registry → Engine → Surfaces + Packs → ReceiptBundle.

---

## 1. The three layers (and only three)

```
┌─────────────────────────────────────────────────────────────────┐
│                         LAYER 3: PACKS                          │
│                                                                 │
│   Handlers (human-written, capability-constrained)              │
│   ┌──────────────┐ ┌──────────────┐ ┌──────────────┐           │
│   │  core_pack   │ │advanced_pack │ │   pro_pack   │           │
│   │ span.create  │ │ incident.*   │ │ enterprise.* │           │
│   │ ledger.*     │ │ audit.*      │ │              │           │
│   │ ghost.*      │ │ pack.*       │ │              │           │
│   └──────────────┘ └──────────────┘ └──────────────┘           │
│                           │                                     │
│                           │ impl CommandHandler                 │
│                           ▼                                     │
├─────────────────────────────────────────────────────────────────┤
│                       LAYER 2: ENGINE                           │
│                                                                 │
│   ┌─────────────────────────────────────────────────────────┐  │
│   │                    logline_engine                        │  │
│   │                                                          │  │
│   │  ┌─────────┐  ┌─────────┐  ┌─────────┐  ┌─────────┐    │  │
│   │  │Registry │  │ Policy  │  │ Schema  │  │Dispatch │    │  │
│   │  │ Loader  │  │  Gate   │  │  Gate   │  │Pipeline │    │  │
│   │  └─────────┘  └─────────┘  └─────────┘  └─────────┘    │  │
│   │                                                          │  │
│   │  ┌─────────┐  ┌─────────┐  ┌─────────┐  ┌─────────┐    │  │
│   │  │ Canon & │  │ Receipt │  │ Ledger  │  │Capabil- │    │  │
│   │  │  Proof  │  │ Bundle  │  │Interface│  │  ities  │    │  │
│   │  └─────────┘  └─────────┘  └─────────┘  └─────────┘    │  │
│   │                                                          │  │
│   └─────────────────────────────────────────────────────────┘  │
│                           │                                     │
│                           │ generates                           │
│                           ▼                                     │
├─────────────────────────────────────────────────────────────────┤
│                       LAYER 1: SURFACES                         │
│                                                                 │
│   ┌─────────┐  ┌─────────┐  ┌─────────┐  ┌─────────┐          │
│   │   CLI   │  │   API   │  │   MCP   │  │  DOCS   │          │
│   │ adapter │  │ adapter │  │ adapter │  │ adapter │          │
│   └─────────┘  └─────────┘  └─────────┘  └─────────┘          │
│       ↑            ↑            ↑            ↑                  │
│       │            │            │            │                  │
│   ┌─────────────────────────────────────────────────────────┐  │
│   │                    logline_codegen                       │  │
│   │          (templates for all surfaces)                    │  │
│   └─────────────────────────────────────────────────────────┘  │
│                           ↑                                     │
│                           │ reads                               │
│                           │                                     │
│   ┌─────────────────────────────────────────────────────────┐  │
│   │                      CONTRACT                            │  │
│   │              (commands.yaml — source of truth)           │  │
│   └─────────────────────────────────────────────────────────┘  │
│                                                                 │
└─────────────────────────────────────────────────────────────────┘
```

---

## 2. What each layer does

### Layer 1: Surfaces (generated)

| Component | What it does | Generated from |
|-----------|--------------|----------------|
| CLI adapter | `argv → Invocation → dispatch → render` | Templates + Registry |
| API adapter | `HTTP → Invocation → dispatch → JSON` | Templates + Registry |
| MCP adapter | `tools/call → Invocation → dispatch → result` | Templates + Registry |
| DOCS adapter | Markdown, man pages, OpenAPI, completions | Templates + Registry |

**Rule:** Surfaces contain zero business logic. They're pure I/O adapters.

### Layer 2: Engine (hand-written, once)

| Component | What it does |
|-----------|--------------|
| Registry Loader | Loads contract → builds command index |
| Policy Gate | Evaluates auth/tenant/effects/budget → Allow/Deny/Doubt |
| Schema Gate | Validates input/output against JSON Schema |
| Dispatch Pipeline | Orchestrates: validate → policy → handler → receipt |
| Canon & Proof | `json_atomic::canonize` → hash → sign |
| ReceiptBundle | Wraps output + receipt + status + ledger_entry |
| Ledger Interface | Append-only storage contract |
| Capabilities | Gated access to fs/net/ledger/services |

**Rule:** Engine is small, stable, and never contains command-specific logic.

### Layer 3: Packs (hand-written, per command)

| Component | What it does |
|-----------|--------------|
| Handlers | Implement `CommandHandler` trait |
| Business logic | The actual product value |
| Tests | Using mock capabilities |

**Rule:** Handlers access the world only through capabilities from `CommandContext`.

---

## 3. The request flow

```
User: "logline span create --name deploy-v1"

┌─────────────────────────────────────────────────────────────────┐
│ 1. CLI ADAPTER                                                  │
│    Parse argv → Invocation { command_id: "span.create", ... }   │
└─────────────────────────────────────────────────────────────────┘
                              │
                              ▼
┌─────────────────────────────────────────────────────────────────┐
│ 2. ENGINE: DISPATCH PIPELINE                                    │
│                                                                 │
│    a) Registry lookup → CommandDef                              │
│    b) Schema validate input → OK or reject                      │
│    c) Policy evaluate → Allow / Deny / Doubt                    │
│                                                                 │
│    [Deny]  → ReceiptBundle::deny(reason) → skip to step 6       │
│    [Doubt] → create Ghost → ReceiptBundle::doubt → skip to 6    │
│    [Allow] → continue                                           │
│                                                                 │
│    d) Build CommandContext (with capabilities from effects)     │
│    e) Call handler.run(ctx, input)                              │
│                                                                 │
│    [Err] → ReceiptBundle::deny(error) → skip to step 6          │
│    [Ok]  → continue                                             │
│                                                                 │
│    f) Schema validate output → OK or panic (handler bug)        │
│    g) Canonize output → hash → sign → Receipt                   │
│    h) Append to ledger (if effect declared)                     │
│    i) ReceiptBundle::allow(output, receipt, ledger_entry)       │
└─────────────────────────────────────────────────────────────────┘
                              │
                              ▼
┌─────────────────────────────────────────────────────────────────┐
│ 3. HANDLER (from pack)                                          │
│                                                                 │
│    SpanCreateHandler.run(ctx, input)                            │
│    - Uses ctx.ledger capability to append entry                 │
│    - Returns { span_id, entry_id }                              │
└─────────────────────────────────────────────────────────────────┘
                              │
                              ▼
┌─────────────────────────────────────────────────────────────────┐
│ 4. ENGINE: RECEIPT CREATION                                     │
│                                                                 │
│    - canon_bytes = canonize(output)                             │
│    - hash = blake3(canon_bytes)                                 │
│    - signature = sign(hash)                                     │
│    - receipt = Receipt { command_id, input_hash, output_hash,   │
│                          timestamp, signature }                 │
└─────────────────────────────────────────────────────────────────┘
                              │
                              ▼
┌─────────────────────────────────────────────────────────────────┐
│ 5. ENGINE: LEDGER APPEND                                        │
│                                                                 │
│    ledger.append(Entry::command_executed(...))                  │
│    → entry_id                                                   │
└─────────────────────────────────────────────────────────────────┘
                              │
                              ▼
┌─────────────────────────────────────────────────────────────────┐
│ 6. CLI ADAPTER                                                  │
│                                                                 │
│    Render ReceiptBundle:                                        │
│    - Human format (default): pretty output                      │
│    - --json: canonized JSON with receipt                        │
│                                                                 │
│    Exit code:                                                   │
│    - 0: Allow                                                   │
│    - 1: Deny                                                    │
│    - 2: Doubt                                                   │
└─────────────────────────────────────────────────────────────────┘
```

---

## 4. Repository structure

```
logline/
│
├── contract/
│   ├── commands.yaml           # Source of truth
│   └── schemas/                # JSON Schemas
│       ├── span.yaml
│       ├── ledger.yaml
│       └── ...
│
├── crates/
│   ├── logline_engine/         # HAND-WRITTEN (Layer 2)
│   │   ├── Cargo.toml
│   │   └── src/
│   │       ├── lib.rs
│   │       ├── dispatch.rs     # Dispatch pipeline
│   │       ├── policy.rs       # Policy gate
│   │       ├── schema.rs       # Schema gate
│   │       ├── registry.rs     # Registry loader
│   │       ├── canon.rs        # Canonicalization
│   │       ├── receipt.rs      # ReceiptBundle
│   │       ├── ledger.rs       # Ledger interface
│   │       ├── capabilities.rs # Capability types
│   │       ├── handler.rs      # CommandHandler trait
│   │       └── context.rs      # CommandContext
│   │
│   ├── logline_codegen/        # HAND-WRITTEN (templates)
│   │   ├── Cargo.toml
│   │   └── src/
│   │       ├── lib.rs
│   │       ├── cli.rs          # CLI template
│   │       ├── api.rs          # API template
│   │       ├── mcp.rs          # MCP template
│   │       ├── docs.rs         # Docs template
│   │       └── router.rs       # Router generator
│   │
│   ├── logline_cli/            # GENERATED (Layer 1)
│   │   ├── Cargo.toml
│   │   └── src/
│   │       └── main.rs         # <!-- GENERATED -->
│   │
│   ├── logline_api/            # GENERATED (Layer 1)
│   │   └── ...
│   │
│   └── logline_mcp/            # GENERATED (Layer 1)
│       └── ...
│
├── packs/                      # HAND-WRITTEN (Layer 3)
│   ├── core_pack/
│   │   ├── Cargo.toml
│   │   └── src/
│   │       ├── lib.rs          # register()
│   │       ├── span_create.rs
│   │       ├── span_close.rs
│   │       └── ...
│   │
│   ├── advanced_pack/
│   │   └── src/
│   │       ├── lib.rs
│   │       ├── incident_timeline.rs
│   │       ├── audit_report.rs
│   │       └── ...
│   │
│   └── pro_pack/               # (if needed)
│       └── ...
│
├── docs/
│   ├── 00_INDEX.md             # Hand-written
│   ├── 11_CHASSIS_LAW.md       # Hand-written
│   ├── ...
│   └── generated/              # GENERATED
│       ├── commands/
│       ├── schemas/
│       └── ...
│
├── dist/                       # GENERATED
│   ├── man/
│   ├── openapi/
│   ├── mcp/
│   └── completions/
│
└── Cargo.toml                  # Workspace
```

---

## 5. What gets committed vs generated

| Path | Committed | Generated | By |
|------|-----------|-----------|-----|
| `contract/` | ✓ | | Human |
| `crates/logline_engine/` | ✓ | | Human |
| `crates/logline_codegen/` | ✓ | | Human |
| `crates/logline_cli/` | | ✓ | `logline codegen cli` |
| `crates/logline_api/` | | ✓ | `logline codegen api` |
| `crates/logline_mcp/` | | ✓ | `logline codegen mcp` |
| `packs/` | ✓ | | Human |
| `docs/*.md` (except generated/) | ✓ | | Human |
| `docs/generated/` | | ✓ | `logline docs build` |
| `dist/` | | ✓ | `logline docs build` |

**CI rule:** Generated files must match `logline codegen --check && logline docs check`.

---

## 6. Dependency graph

```
┌─────────────────┐
│    contract     │  (YAML, no code)
└────────┬────────┘
         │ read by
         ▼
┌─────────────────┐     ┌─────────────────┐
│ logline_codegen │────▶│  logline_cli    │  (generated)
│                 │────▶│  logline_api    │  (generated)
│                 │────▶│  logline_mcp    │  (generated)
│                 │────▶│  docs/generated │  (generated)
└────────┬────────┘     └─────────────────┘
         │ uses
         ▼
┌─────────────────┐
│ logline_engine  │  (core runtime)
└────────┬────────┘
         │ trait CommandHandler
         ▼
┌─────────────────┐
│     packs       │  (handlers)
│  core_pack      │
│  advanced_pack  │
└─────────────────┘
```

**Compilation order:**
1. `logline_engine` (no deps on packs)
2. `packs/*` (depend on `logline_engine`)
3. `logline_codegen` (depends on `logline_engine`)
4. Run codegen → produces `logline_cli`, `logline_api`, `logline_mcp`
5. Build final binaries (depend on packs + generated code)

---

## 7. The "complexo uma vez só" principle

| Complex once | Simple forever |
|--------------|----------------|
| Define `CommandHandler` trait | Every handler follows same pattern |
| Build capability system | Every handler gets gated access |
| Write codegen templates | Every surface is generated |
| Set up CI gates | Every PR is checked |

**The investment:** ~2-3 weeks to build engine + codegen properly.

**The payoff:** Every new command is just:
1. Add to `contract/commands.yaml`
2. Write handler in `packs/`
3. Run codegen
4. Done (docs, CLI, API, MCP all work)

---

## 8. What this prevents

| Problem | How architecture prevents it |
|---------|------------------------------|
| CLI drift | CLI is generated from contract |
| API drift | API is generated from contract |
| Doc drift | Docs are generated from contract |
| Handler chaos | Handlers constrained by trait + capabilities |
| Proof inconsistency | All proofs go through canon pipeline |
| Policy bypass | Policy evaluated before handler runs |
| Unaudited actions | Every action produces ReceiptBundle |

---

## 9. Relationship to other docs

| Doc | What it defines |
|-----|-----------------|
| 10_ENGINE_MINIMUM | Engine components (Layer 2) |
| 11_CHASSIS_LAW | Rules that constrain all layers |
| 13_DOCGEN_SURFACE | Docs adapter (Layer 1) |
| 14_CLI_REFERENCES | CLI patterns (Layer 1) |
| 15_HANDLER_CONTRACT | Handler interface (Layer 3) |
| 20_PRODUCT_DECISIONS | Command catalog |
| 21_ADVANCED_COMMANDS | Advanced handlers (Layer 3) |

---

## One sentence

> **Contract defines commands; Engine validates and orchestrates; Packs implement handlers with constrained capabilities; Surfaces are generated adapters; everything produces ReceiptBundle.**
