# LogLine Chassis Law

**Version:** 0.1.0  
**Status:** Canonical  
**Last updated:** 2026-01-24

---

## A Lei Fractal (Preâmbulo)

> **Um sistema que não consegue explicar a própria construção não merece governar nada.**

LogLine é metalinguístico: ele descreve ações enquanto as executa, e executa apenas aquilo que pode descrever.

A mesma estrutura que governa uma ação governa a construção do próprio sistema:

**Identidade → Política → Registro → Execução → Prova → Memória**

Se algo viola esta lei, não é LogLine.

---

## The Law (16 rules, no exceptions)

### Contract is truth
1. **Contract defines commands.** If it's not in the contract, the command doesn't exist.
2. **Registry is generated.** Never hand-edit the command index; regenerate from contract.
3. **Order is canonical.** Registry order is deterministic and stable (DIM-sorted).

### Surfaces are shells
4. **Adapters don't know commands.** CLI/API/MCP read from registry; zero hardcoded command names.
5. **Templates are molds.** Business logic lives in handlers, not in surface code.
6. **Drift is a bug.** Any surface-specific behavior that isn't adapter plumbing fails review.

### Proofs are canon
7. **Hash only canon bytes.** All signatures/hashes derive from `json_atomic::canonize` output.
8. **ReceiptBundle is mandatory.** Every dispatch returns output + receipt + status. No silent returns.
9. **Doubt is a state.** `if_doubt` triggers ghost creation, not error text.

### Evolution is gated
10. **Breaking changes require tombstone or version bump.** No silent removal or schema incompatibility.
11. **Compatibility check runs on every contract change.** Inspired by Buf; enforced by CI.
12. **Ledger entries are immutable.** Append-only; corrections are new entries referencing old ones.

### Docs are generated
13. **Docs, help, completions, and specs are surfaces.** Generated from registry, not hand-written.
14. **Doc drift is bug.** CI fails if generated docs don't match committed docs or registry.

### Handlers are constrained
15. **Handlers access the world only through capabilities.** No direct `std::fs`, `std::net`, `reqwest`, etc.
16. **Capabilities are gated by contract.** If command doesn't declare `effects: [ledger_write]`, handler gets no ledger capability.

### Registry-Handler bijection
17. **Every runnable command has a handler.** Missing handler = BootError.MissingHandler.
18. **Every handler has a registry entry.** Extra handler = BootError.ExtraHandler.

### Continuity is mandatory
19. **Engine always generates context_frame + narrative_context.** No session without state.
20. **Handover is emitted at session end.** Verified against ledger.
21. **Anchors are canonical.** Hash via canonize, drift is detectable.
22. **Lens gates filesystem capability.** Outside lens = Deny.

---

## Violations (auto-reject in review)

| Violation | Why it's fatal |
|-----------|----------------|
| CLI with hardcoded command match | Breaks rule 4; recreates drift |
| Hash of non-canonized JSON | Breaks rule 7; proofs are fragile |
| Handler returning raw output (no receipt) | Breaks rule 8; loses auditability |
| Schema change without version bump | Breaks rule 10; breaks replay |
| Surface code with business logic | Breaks rule 5; templates aren't products |
| Hand-edited generated docs | Breaks rule 13; will be overwritten |
| Help text written in CLI code | Breaks rule 13; help comes from registry |
| Handler using `std::fs` directly | Breaks rule 15; must use capability |
| Handler using `reqwest` directly | Breaks rule 15; must use capability |
| Handler using `chrono::Utc::now()` | Breaks rule 15; must use `ctx.clock` |
| Command in registry without handler | Breaks rule 17; system won't boot |
| Handler not in registry | Breaks rule 18; system won't boot |
| Session ending without context_frame | Breaks rule 19; continuity lost |
| Session ending without handover | Breaks rule 20; no verifiable state |
| Anchor without canonical hash | Breaks rule 21; drift undetectable |
| Filesystem access outside lens | Breaks rule 22; scope violated |

---

## Provenance

This law is derived from patterns proven at scale:
- **Goa/Smithy/OpenAPI Generator**: contract-first, generate everywhere
- **Buf**: breaking change detection as discipline
- **Codex agent loop**: harness owns dispatch and context
- **MCP**: tool registry as protocol surface
- **Chip as Code (internal paper)**: capability gating as hardware semantics

What's original to LogLine:
- **Canon-first proofs** (rule 7)
- **ReceiptBundle as mandatory output** (rule 8)
- **Tri-state semantics with ghost** (rule 9)
- **Ledger as identity substrate** (rule 12)
- **Capability-gated handlers** (rules 15-16)

See: `docs/12_CHASSIS_REFERENCES.md` for the master reference on Capability Gated = Chip as Code.
See: `docs/31_COPIED.md`, `docs/32_ADAPTED.md`, `docs/33_ORIGINAL.md` for full provenance.

---

## Enforcement

- [ ] `logline check contract` — validates schema, detects breaking changes
- [ ] `logline check drift` — ensures surfaces don't contain command knowledge
- [ ] `logline check canon` — verifies all hashes use canonized bytes
- [ ] CI gate: all three checks pass before merge

---

## One sentence

> **Contract → Registry ↔ Packs (bijection) → Engine → Surfaces (CLI/API/MCP/Docs) + Continuity (Context/Narrative/Handover); proofs are canon; doubt is formal; drift is death.**
