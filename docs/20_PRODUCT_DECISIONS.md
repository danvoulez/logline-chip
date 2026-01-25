# Product Decisions

**Purpose:** Define what LogLine sells — the promise, principles, commands, and "gente grande" checklist.

---

## 1. The promise (two lines)

> **LogLine é a CLI de gente grande para executar intenções com receipts.**  
> **Contract → CLI + API + MCP + DOCS, com capability-gated syscalls e prova canon-first.**

---

## 2. The differentiator (one sentence)

> **No capability, no syscall. Every syscall yields a receipt.**

This is not "agent permissions". This is hardware semantics applied to software.

---

## 3. Principles

### 3.1 UX de primeira classe

| Principle | Implementation |
|-----------|----------------|
| Predictable tree | `logline <group> <action>` (like gh, kubectl) |
| Impeccable help | Generated from registry, with examples |
| Dual output | Human default + `--json` always available |
| Enterprise flags | `--quiet`, `--verbose`, `--trace`, `--no-color` |
| Completions | Generated from registry (bash/zsh/fish) |
| Tri-state exit | 0 = allow, 1 = deny, 2 = doubt |

### 3.2 Confiabilidade que dá pra auditar

| Principle | Implementation |
|-----------|----------------|
| ReceiptBundle sempre | No "void" returns |
| Canon-first sempre | `json_atomic::canonize` as law |
| Capability-gated sempre | Chip as Code |
| Offline verification | `logline receipt verify` works without network |
| CI drift detection | `logline docs check` fails on drift |

### 3.3 Distribuição e operabilidade real

| Principle | Implementation |
|-----------|----------------|
| Multi-arch binaries | Releases with checksums + signatures |
| One-command install | Homebrew formula |
| Self-diagnosis | `logline doctor` |
| Clear versioning | Tombstones, replay guaranteed |

---

## 4. Command catalog

### 4.1 Core Pack (v0.1 — must ship)

| command_id | description | exposure |
|------------|-------------|----------|
| `span.create` | Create a new span (unit of work) | cli, api, mcp |
| `span.close` | Close a span with outcome | cli, api, mcp |
| `span.query` | Query spans by filter | cli, api, mcp |
| `ledger.append` | Append entry to ledger | cli, api |
| `ledger.query` | Query ledger entries | cli, api, mcp |
| `ledger.verify` | Verify entry integrity | cli, api, mcp |
| `ghost.list` | List pending ghosts | cli, api |
| `ghost.resolve` | Resolve ghost to allow/deny | cli, api |
| `receipt.verify` | Verify receipt bundle | cli, api, mcp |
| `canon.hash` | Hash canonized value | cli, api, mcp |
| `registry.list` | List available commands | cli, api, mcp |
| `health.check` | Health check | api, mcp |
| `version` | Version info | cli |
| `doctor` | Diagnose issues | cli |

### 4.2 Advanced Pack (v0.2 — the "reason to install")

| command_id | description | value proposition |
|------------|-------------|-------------------|
| `incident.timeline` | Generate incident timeline | Post-mortem in minutes |
| `blame.trace` | Trace responsibility chain | Audit with 1 command |
| `audit.report` | Generate compliance report | Board-ready output |
| `gate.preflight` | Simulate execution | Prevent disasters |
| `pack.bundle` | Package verifiable bundle | Share and reproduce |

### 4.3 Future Pack (v0.3+)

| command_id | description |
|------------|-------------|
| `replay.verify` | Replay and verify ledger |
| `diff.intentions` | Compare plans by consequences |
| `lab.notebook` | Transform runs into research notebook |
| `trajectory.analyze` | Analyze span trajectory |
| `sync.push` / `sync.pull` | Remote ledger sync |

---

## 5. Public surfaces

### 5.1 CLI: `logline`

```bash
# Installation
brew install logline
# or
cargo install logline-cli

# Usage pattern
logline <group> <action> [options] [input]

# Examples
logline span create --name "deploy-v1.2.3"
logline ledger query --since "2024-01-01" --json
logline receipt verify --file receipt.json
logline doctor
```

### 5.2 API: `api.logline.world`

```http
POST /v1/{command_id}
Content-Type: application/json

{
  "input": { ... },
  "context": { ... }
}
```

Response always includes `receipt_bundle`.

### 5.3 MCP: `mcp.logline.world`

```json
// tools/list → derived from registry
// tools/call → dispatch to engine
```

### 5.4 DOCS: `docs.logline.world`

Generated from registry:
- Command reference
- Schema reference
- OpenAPI spec
- Man pages

---

## 6. "Gente Grande" Checklist (v0.1 release gate)

### 6.1 UX

| Item | Status | Notes |
|------|--------|-------|
| Command tree `logline <group> <action>` | ☐ | Like gh/kubectl |
| `--help` on every command with examples | ☐ | Generated |
| `--json` on every command | ☐ | Canonized output |
| `--quiet`, `--verbose` flags | ☐ | Enterprise standard |
| Exit codes 0/1/2 (allow/deny/doubt) | ☐ | Tri-state |
| Completions (bash/zsh/fish) | ☐ | Generated |
| Colors disabled in non-TTY | ☐ | CI-friendly |
| `logline version` with build info | ☐ | |
| `logline doctor` self-diagnosis | ☐ | |

### 6.2 Reliability

| Item | Status | Notes |
|------|--------|-------|
| ReceiptBundle on every command | ☐ | No exceptions |
| Canon-based hashes only | ☐ | `json_atomic::canonize` |
| Capability-gated handlers | ☐ | No direct std::fs etc |
| `logline receipt verify` works offline | ☐ | |
| Schema validation on input/output | ☐ | |
| Policy gate (allow/deny/doubt) | ☐ | |
| Ghost creation on doubt | ☐ | |
| Ledger append-only | ☐ | |

### 6.3 Distribution

| Item | Status | Notes |
|------|--------|-------|
| GitHub Releases (multi-arch) | ☐ | Linux, macOS, Windows |
| Checksums (SHA256) | ☐ | |
| Homebrew formula | ☐ | `brew install logline` |
| Cargo publish | ☐ | `cargo install logline-cli` |
| Docker image | ☐ | Optional for v0.1 |

### 6.4 Documentation

| Item | Status | Notes |
|------|--------|-------|
| README with quick start | ☐ | |
| Generated command docs | ☐ | `logline docs build` |
| Man pages | ☐ | Generated |
| OpenAPI spec | ☐ | Generated |
| `logline docs check` in CI | ☐ | Drift detection |

### 6.5 CI/CD

| Item | Status | Notes |
|------|--------|-------|
| Contract validation | ☐ | `logline check contract` |
| Breaking change detection | ☐ | Buf-style |
| Doc drift detection | ☐ | `logline docs check` |
| Generated code freshness | ☐ | `logline codegen --check` |

---

## 7. What we DON'T promise (yet)

| Not in v0.1 | Why |
|-------------|-----|
| Real-time sync | Complexity |
| Multi-party consensus | Complexity |
| Blockchain integration | Not needed yet |
| Smart contracts | Out of scope |
| GUI | CLI-first |

---

## 8. Success metrics

| Metric | Target | Why |
|--------|--------|-----|
| Command latency p99 | < 100ms | UX |
| Receipt verification | < 10ms | Trust |
| Ledger query | < 500ms | Usability |
| Time to first span | < 5 min | Onboarding |
| `brew install` to working | < 2 min | First impression |

---

## 9. Versioning and deprecation

### API versioning
- Path prefix: `/v1/`, `/v2/`
- Major = breaking, Minor = additive, Patch = fixes

### Command versioning
- Commands have semver: `span.create@1.0.0`
- Default = latest stable

### Deprecation policy
1. Add `deprecated: true` to contract
2. Maintain 6 months minimum
3. Tombstone (returns 410 Gone)
4. Remove from code after 12 months

---

## 10. Pricing (placeholder)

| Tier | Limits | Price |
|------|--------|-------|
| Free | 1000 spans/month, 100MB ledger | $0 |
| Pro | 100k spans/month, 10GB ledger | $29/mo |
| Enterprise | Unlimited, self-hosted | Contact |

---

## 11. Relationship to other docs

| Doc | What it defines |
|-----|-----------------|
| 11_CHASSIS_LAW | Rules that constrain everything |
| 12_CHASSIS_REFERENCES | Capability gating = Chip as Code |
| 15_HANDLER_CONTRACT | How handlers are written |
| 21_ADVANCED_COMMANDS | Detailed specs for advanced commands |

---

## One sentence

> **LogLine ships when the Gente Grande Checklist is 100% complete.**
