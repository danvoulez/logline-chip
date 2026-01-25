# Chassis References — Capability Gated = Chip as Code

**Version:** 0.1.0  
**Status:** Canonical Reference  
**Last updated:** 2026-01-24

This document is the "master reference" behind the law:
> **Handlers access the world only through capabilities.**  
> **Capabilities are gated by contract (effects).**  

This is LogLine's concrete form of **Chip as Code**.

---

## 1. The core idea (one paragraph)

A command is not "code that can do things". A command is a **semantic circuit** that can only touch reality through a small set of **capability lines** (world syscalls) that are **minted by policy** from the contract's declared `effects`. If the line is not granted, the syscall does not exist. This prevents drift, prevents accidental power, and makes every side effect auditable by construction.

---

## 2. Vocabulary (tight and unambiguous)

### 2.1 Effects (the opcode set)

**Effect** = a named permission to touch a category of reality.

Examples (illustrative):
- `ledger_read`, `ledger_write`
- `fs_read`, `fs_write`
- `net_http`
- `clock_read`
- `crypto_sign`
- `process_spawn`

A command declares its effects in contract/registry:
```yaml
effects: [ledger_write, net_http]
```

### 2.2 Capabilities (the capability lines)

**Capability** = the actual "handle" the handler receives to perform a side effect.

Examples:
- `LedgerCap.append(span)`
- `HttpCap.request(req)`
- `FsCap.write(path, bytes)`
- `ClockCap.now()`

**Rule:** Handlers must not import "the world" directly (`std::fs`, `reqwest`, `chrono::Utc::now()`, etc.).
They only talk to `ctx.caps.*`.

### 2.3 CapabilitySet (the chip mode)

**CapabilitySet** = a struct holding only the capabilities allowed for this dispatch.

If command does not declare `ledger_write`, then:
- `ctx.caps.ledger` is absent (or a stub that always Deny)
- the handler cannot append to the ledger, even by accident

### 2.4 Syscall receipt (side effects are never invisible)

Every capability call yields a **SyscallReceipt** (proof of attempt), attached to the command's ReceiptBundle.

Minimal fields:
- `capability`: e.g. "net_http"
- `action`: e.g. "request"
- `input_hash` and `output_hash` (canon-based)
- `status`: Allow | Deny | Doubt
- `timestamp` (from ClockCap)
- optional `ledger_entry_id` if the syscall itself wrote a ledger span

---

## 3. Engine flow (where capability gating happens)

### 3.1 Dispatch pipeline (single choke point)

```
Contract → Registry → Engine.dispatch(invocation) → ReceiptBundle
```

Inside dispatch:
1. **Registry lookup:** resolves command id → schema + effects + metadata
2. **Schema gate:** validates input
3. **Policy gate:** decides Allow | Deny | Doubt and may refine allowed effects (budget/rate/identity)
4. **Mint capabilities:** creates CapabilitySet from allowed effects
5. **Call handler:** `handler.run(ctx, input) -> output`
6. **Canon & proof:** canonize + hash + sign receipts (see section 4)
7. **Return ReceiptBundle**

### 3.2 Tri-state semantics is not optional

- **Allow:** proceed, produce output + receipts
- **Deny:** produce receipts proving the denial (not just an error string)
- **Doubt:** create Ghost (formal, persisted), return receipts that describe what is missing

Ghost is the "pipeline stall with state", not a crash.

---

## 4. Where canon enters (the non-negotiable anchor)

LogLine has a strict invariant:

> **Hash only canon bytes.**

### 4.1 Canon rule

Any hash or signature in:
- ReceiptBundle
- SyscallReceipt
- Ghost
- Ledger entries

MUST be computed from `json_atomic::canonize(...)`.

### 4.2 What gets canonized

At minimum:
- Invocation (input)
- Output (result)
- Each SyscallReceipt (attempts)
- Ghost payload (missing fields / next steps)

This guarantees:
- Deterministic receipts
- Replayable proofs
- No "same meaning, different bytes" signature failures

---

## 5. Why this is literally "Chip as Code"

The Chip-as-Code paper defines computation as a semantic circuit:
- **Policy bits:** `P_i(context) -> {0,1}`
- **Graphs:** serial/parallel composition of decisions
- **Hardware is a backend:** behavior defined by canonical text, not by metal

LogLine capability gating is that idea applied to execution:

| Chip as Code concept | LogLine implementation |
|----------------------|------------------------|
| ISA / opcode set | Effects declared in contract |
| Physical lines enabled | Capabilities minted by policy |
| Decision network | Policy gate (allow/deny/doubt) |
| Microprograms | Handlers (cannot exceed enabled lines) |
| Measurement/telemetry | Receipts attached to each syscall |
| if_doubt intermediate state | Ghost (formalized, persisted) |

**So the handler does not "have power"; it has only the lines the chip energizes.**

---

## 6. Practical consequences (why this avoids the 'salad')

### 6.1 No invention sprawl

Handlers are forced into a tiny interface:
- input in
- output out
- capabilities as the only world touchpoint

This prevents "one handler uses reqwest, another uses curl, another uses random SDK".

### 6.2 Security collapses into one place

All dangerous power is centralized in the capability implementations + policy minting.
Auditing becomes finite.

### 6.3 Surfaces stay dumb forever

CLI/API/MCP don't gain magical behavior over time.
They only serialize → dispatch → render receipts.

---

## 7. Minimal handler contract (what every handler looks like)

A handler must accept:
- `ctx.clock` (time comes from capability)
- `ctx.caps` (world access)
- `ctx.invocation_meta` (actor, workspace, trace_id, etc.)

And must return:
- `output` (typed)
- optional "notes" (human readable)
- never raw side effects without syscall receipts

See: [15_HANDLER_CONTRACT.md](./15_HANDLER_CONTRACT.md) for full specification.

---

## 8. Industry sources (what we copied and adapted)

### Copied patterns

| Pattern | Source | Link |
|---------|--------|------|
| Contract-first | Goa, Smithy, OpenAPI | [goadesign/goa](https://github.com/goadesign/goa) |
| Breaking change detection | Buf | [bufbuild/buf](https://github.com/bufbuild/buf) |
| Agent loop | OpenAI Codex | [Codex agent loop](https://openai.com/index/unrolling-the-codex-agent-loop/) |
| Tool protocol | MCP | [MCP docs](https://developers.openai.com/codex/mcp) |

### Adapted patterns

| Pattern | Source | LogLine delta |
|---------|--------|---------------|
| Contract-first | Goa/Smithy | + canon proofs + effects declaration |
| Agent loop | Codex | + tri-state (allow/deny/doubt) |
| Tool registry | MCP | + DIM ordering + capability gating |
| Breaking detection | Buf | + ledger replay safety |

### Original to LogLine

| Concept | What it means |
|---------|---------------|
| Canon as law | Proofs derive from canonized bytes, always |
| ReceiptBundle mandatory | No output without proof |
| Ghost as doubt state | Uncertainty is formal, not error |
| Capability gating | Chip as Code applied to execution |
| Syscall receipts | Every side effect produces proof |

---

## 9. The single sentence to remember

> **Chip as Code in LogLine: the only way to touch reality is through capability lines minted by policy from declared effects — and every touch returns a receipt built on canon.**
