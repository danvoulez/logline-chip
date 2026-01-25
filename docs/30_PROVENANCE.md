# Proveniência: copiado, adaptado, original

**Purpose:** Be explicitly honest about what we use as inspiration and what is LogLine's differential.

---

## Why this matters

1. **Avoid reinventing wheels** — if Buf solved breaking change detection, copy it
2. **Know what to defend** — when someone says "this is just X", know the delta
3. **Credit sources** — intellectual honesty builds trust
4. **Guide decisions** — "what would Goa do?" is a valid question

---

## The three categories

### Copiado (patterns)
Patterns we copied wholesale, applying them to LogLine's domain.

**See:** [docs/31_COPIED.md](./31_COPIED.md)

**Summary:**
- Contract-first → generate surfaces (Goa, Smithy, OpenAPI)
- Breaking change gates (Buf)
- Agent harness / loop (Codex)
- MCP as tool protocol (OpenAI)

### Adaptado (patterns + LogLine modification)
Patterns we copied but modified to fit LogLine's unique requirements.

**See:** [docs/32_ADAPTED.md](./32_ADAPTED.md)

**Summary:**
- Contract-first + canon proofs
- Agent loop + tri-state semantics
- MCP tools + deterministic registry
- Breaking gates + ledger replay safety

### Original (invented here)
Concepts that are LogLine's contribution, not found elsewhere.

**See:** [docs/33_ORIGINAL.md](./33_ORIGINAL.md)

**Summary:**
- Canon as law of proof
- ReceiptBundle as mandatory output
- Ghost as formal doubt state
- Ledger as identity substrate
- TDLN as intention compiler

---

## Quick reference table

| Concept | Source | Delta |
|---------|--------|-------|
| Contract-first | Goa, Smithy | + canon hash requirement |
| Generate surfaces | OpenAPI Generator | + MCP native |
| Breaking detection | Buf | + ledger replay check |
| Agent loop | Codex | + tri-state return |
| Tool registry | MCP | + DIM ordering |
| Canon serialization | JWS (RFC 7515) | + json_atomic impl |
| ReceiptBundle | — | **original** |
| Ghost/doubt state | — | **original** |
| Trajectory as identity | — | **original** |
| TDLN | — | **original** |

---

## Nota

This provenance is about **architecture and product patterns**, not about copying code.

We don't copy Goa's Go code; we copy the *idea* of design-first generation.
We don't copy Buf's Protobuf tooling; we copy the *discipline* of breaking change detection.

The code is ours. The patterns are industry wisdom.

---

## Maintenance

When adding new inspiration:
1. Add to `31_COPIED.md` with source link
2. If we modified it, add to `32_ADAPTED.md` explaining delta
3. Update this hub's quick reference table

When someone asks "isn't this just X?":
1. Check `31_COPIED.md` — did we copy X?
2. Check `32_ADAPTED.md` — did we change X?
3. Check `33_ORIGINAL.md` — or is it ours?
4. Answer honestly
