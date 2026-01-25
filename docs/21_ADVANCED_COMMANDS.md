# Advanced Commands — The Reason to Install

**Purpose:** Specify commands that deliver concrete human value — not wrappers, not automation, but time saved, confidence gained, and clarity delivered.

**Philosophy:** These commands are why someone installs LogLine instead of building their own.

---

## 1. incident.timeline

**One line:** Post-mortem in minutes.

### What it does

Generates a narrative timeline of an incident with:
- Chronological events from ledger
- Relevant spans and their outcomes
- Evidence (receipts, ghosts, policy decisions)
- Actors involved and their actions

### UX

```bash
# By time range
logline incident timeline --from "2026-01-24T10:00:00Z" --to "2026-01-24T12:00:00Z"

# By service/component
logline incident timeline --service payments --last 2h

# By trace ID
logline incident timeline --trace trace_abc123

# Output formats
logline incident timeline --trace trace_abc123 --format markdown
logline incident timeline --trace trace_abc123 --format json
logline incident timeline --trace trace_abc123 --format html
```

### Example output (human)

```
# Incident Timeline: 2026-01-24 10:15 - 11:45 UTC

## Summary
- Duration: 1h 30m
- Services affected: payments, notifications
- Root span: span_deploy_v142
- Resolution: rollback @ 11:42

## Timeline

10:15:03 | span_deploy_v142 created
         | Actor: deploy-bot
         | Action: deploy payments-service v1.4.2
         
10:17:22 | span_healthcheck_001 DENY
         | Reason: endpoint /health returned 503
         | Receipt: receipt_abc123 [verified ✓]

10:18:45 | ghost_payment_timeout created
         | Doubt: payment processing timeout > 30s
         | Awaiting: human review

10:45:12 | ghost_payment_timeout resolved → DENY
         | Resolver: oncall@example.com
         | Decision: "confirmed degradation, triggering rollback"

11:42:33 | span_rollback_v141 ALLOW
         | Actor: oncall@example.com
         | Action: rollback to v1.4.1
         | Receipt: receipt_def456 [verified ✓]

## Evidence bundle
- 4 receipts attached
- 1 ghost resolved
- Full bundle: logline pack bundle --incident incident_20260124_1015
```

### ReceiptBundle

```rust
ReceiptBundle {
    output: IncidentTimeline {
        incident_id: "incident_20260124_1015",
        summary: Summary { ... },
        events: Vec<TimelineEvent>,
        actors: Vec<Actor>,
        evidence: EvidenceBundle {
            receipts: Vec<Receipt>,
            ghosts: Vec<Ghost>,
            spans: Vec<SpanSummary>,
        },
    },
    receipt: Receipt {
        command: "incident.timeline",
        input_hash: "...",
        output_hash: "...",
        timestamp: "...",
        // Query parameters recorded for reproducibility
    },
    status: Allow,
    ledger_entry: Some("entry_timeline_001"),
}
```

---

## 2. blame.trace

**One line:** Audit chain with 1 command.

### What it does

Answers "who did what, to whom, when" with cryptographic proof:
- Traces responsibility chain for an action or resource
- Shows delegation, approval, and execution actors
- Provides verifiable receipts for each step

### UX

```bash
# Who modified this resource?
logline blame trace --resource "config/production.yaml"

# Who approved this deployment?
logline blame trace --span span_deploy_v142 --aspect approval

# Full chain for an action
logline blame trace --action "delete user_12345"

# Output
logline blame trace --span span_xyz --format json
```

### Example output (human)

```
# Blame Trace: span_deploy_v142

## Question: Who deployed payments-service v1.4.2?

## Chain of Responsibility

1. REQUEST
   Actor: developer@example.com
   Action: create deployment request
   Time: 2026-01-24T09:45:00Z
   Receipt: receipt_req_001 [verified ✓]

2. APPROVAL
   Actor: tech-lead@example.com
   Action: approve deployment
   Time: 2026-01-24T10:00:00Z
   Receipt: receipt_apr_001 [verified ✓]
   Note: "LGTM, tests pass"

3. EXECUTION
   Actor: deploy-bot (service account)
   Action: execute deployment
   Time: 2026-01-24T10:15:03Z
   Receipt: receipt_exe_001 [verified ✓]
   Delegated by: tech-lead@example.com (approval)

## Verification
All receipts verified against ledger.
Chain is complete and unbroken.
```

### ReceiptBundle

```rust
ReceiptBundle {
    output: BlameTrace {
        target: TraceTarget::Span("span_deploy_v142"),
        chain: Vec<ResponsibilityLink> {
            actor, action, timestamp, receipt, delegation,
        },
        verification: ChainVerification {
            complete: true,
            all_receipts_valid: true,
            gaps: vec![],
        },
    },
    receipt: Receipt { ... },
    status: Allow,
    ledger_entry: Some("entry_blame_001"),
}
```

---

## 3. audit.report

**One line:** Board-ready compliance report.

### What it does

Generates compliance/audit report from ledger data:
- Top denials with reasons
- Unresolved ghosts (pending decisions)
- Actor activity summary
- Policy violations and drift
- Exportable format for compliance teams

### UX

```bash
# Standard report
logline audit report --period 2026-Q1

# Specific compliance framework
logline audit report --framework SOC2 --period 2026-01

# Custom filters
logline audit report --actors "service-*" --period last-30d

# Output formats
logline audit report --period 2026-Q1 --format pdf
logline audit report --period 2026-Q1 --format csv
```

### Example output (summary)

```
# Audit Report: Q1 2026

## Executive Summary
- Total actions: 145,832
- Allow: 142,567 (97.8%)
- Deny: 2,891 (2.0%)
- Doubt (resolved): 312 (0.2%)
- Doubt (pending): 62

## Top Denial Reasons
1. Insufficient permissions (1,203)
2. Budget exceeded (892)
3. Rate limit (456)
4. Policy violation (340)

## Pending Ghosts (requires attention)
- ghost_payment_review_034: 3 days old
- ghost_access_request_089: 5 days old
- [60 more...]

## Actor Summary
| Actor | Actions | Deny Rate | Ghosts |
|-------|---------|-----------|--------|
| deploy-bot | 12,456 | 0.1% | 2 |
| api-gateway | 89,234 | 0.5% | 0 |
| oncall-rotation | 3,421 | 2.1% | 45 |

## Compliance Notes
- All receipts verified
- No ledger gaps detected
- 3 policy updates during period
```

### ReceiptBundle

```rust
ReceiptBundle {
    output: AuditReport {
        period: "2026-Q1",
        summary: ExecutiveSummary { ... },
        denials: Vec<DenialSummary>,
        ghosts: GhostReport { pending, resolved },
        actors: Vec<ActorSummary>,
        compliance: ComplianceNotes { ... },
    },
    receipt: Receipt { ... },
    status: Allow,
    ledger_entry: Some("entry_audit_001"),
}
```

---

## 4. replay.verify

**One line:** Reproducibility proof.

### What it does

Replays ledger entries and verifies:
- Deterministic execution produces same outputs
- Receipts match replayed results
- No drift between recorded and computed state

### UX

```bash
# Verify entire ledger
logline replay verify

# Verify specific range
logline replay verify --from entry_001 --to entry_500

# Verify specific projection
logline replay verify --projection "user_balances"

# Stop on first failure
logline replay verify --fail-fast
```

### Example output

```
# Replay Verification

## Scope
- Entries: 1 - 10,000
- Projection: all

## Progress
[████████████████████████████████] 10,000 / 10,000

## Results
- Verified: 9,998
- Skipped (tombstoned): 2
- Failed: 0

## Verification
✓ All receipts match
✓ Deterministic execution confirmed
✓ No state drift detected

Replay hash: blake3:abc123...
Ledger hash: blake3:abc123...
Match: ✓
```

### ReceiptBundle

```rust
ReceiptBundle {
    output: ReplayResult {
        scope: ReplayScope { from, to, projection },
        verified: 9998,
        skipped: 2,
        failed: 0,
        replay_hash: "blake3:...",
        ledger_hash: "blake3:...",
        match_confirmed: true,
    },
    receipt: Receipt { ... },
    status: Allow,  // or Deny if mismatch
    ledger_entry: Some("entry_replay_001"),
}
```

---

## 5. diff.intentions

**One line:** Semantic review, not text diff.

### What it does

Compares two plans/intentions by their consequences:
- What changes (resources, state, permissions)
- What could go wrong (if_not outcomes)
- What needs human review (if_doubt outcomes)
- Side effects comparison

### UX

```bash
# Compare two plan files
logline diff intentions plan-v1.yaml plan-v2.yaml

# Compare current vs proposed
logline diff intentions --current --proposed deploy-plan.yaml

# Show only breaking changes
logline diff intentions plan-v1.yaml plan-v2.yaml --breaking-only
```

### Example output

```
# Intention Diff: plan-v1 → plan-v2

## Summary
- Added: 3 actions
- Removed: 1 action
- Modified: 2 actions
- Breaking: 1

## Changes

### Added
+ deploy notifications-service v2.0.0
  if_ok: service running
  if_not: rollback triggered
  if_doubt: ghost created for review

+ create index users_email_idx
  if_ok: index created
  if_not: table locked > 5min → abort
  if_doubt: n/a

### Removed
- delete legacy-auth-service
  ⚠️ BREAKING: dependent services exist
  Dependents: [api-gateway, admin-panel]

### Modified
~ update payments-service v1.4.1 → v1.4.2
  if_ok: unchanged
  if_not: NEW failure mode (timeout handling)
  if_doubt: unchanged

## Risk Assessment
- Breaking changes: 1
- New failure modes: 1
- Human review required: 1 action
```

### ReceiptBundle

```rust
ReceiptBundle {
    output: IntentionDiff {
        from: "plan-v1",
        to: "plan-v2",
        added: Vec<IntentionChange>,
        removed: Vec<IntentionChange>,
        modified: Vec<IntentionChange>,
        risk: RiskAssessment {
            breaking: 1,
            new_failure_modes: 1,
            requires_review: 1,
        },
    },
    receipt: Receipt { ... },
    status: Allow,
    ledger_entry: Some("entry_diff_001"),
}
```

---

## 6. gate.preflight

**One line:** Prevent disasters before they happen.

### What it does

Simulates execution without side effects:
- Runs all policy checks
- Returns allow/deny/doubt decision
- Shows what would happen
- No actual execution

### UX

```bash
# Preflight a command
logline gate preflight span.create --name "risky-operation"

# Preflight from file
logline gate preflight --file intention.yaml

# Preflight with specific context
logline gate preflight deploy.execute --env production --actor bot
```

### Example output

```
# Preflight: deploy.execute

## Decision: DOUBT

## Policy Evaluation

1. Auth: ✓ ALLOW
   Actor: deploy-bot
   Required: deploy:execute
   Has: deploy:*

2. Budget: ✓ ALLOW
   Required: 50 compute units
   Available: 1,000 compute units

3. Effects: ⚠️ DOUBT
   Side effect: database migration
   Reason: "migration > 100 tables requires human approval"
   
4. Time window: ✓ ALLOW
   Current: Tuesday 14:00 UTC
   Allowed: weekdays 09:00-17:00 UTC

## Would create
- Ghost: ghost_migration_review_xxx
- Awaiting: human approval

## Recommendation
Run with --force to bypass doubt (not recommended)
Or: resolve via 'logline ghost resolve ghost_migration_review_xxx'
```

### ReceiptBundle

```rust
ReceiptBundle {
    output: PreflightResult {
        command: "deploy.execute",
        decision: Doubt(DoubtReason::RequiresApproval),
        policy_results: Vec<PolicyCheckResult>,
        would_create: WouldCreate {
            ghost: Some("ghost_migration_review_xxx"),
            spans: vec![],
            ledger_entries: vec![],
        },
        recommendation: "...",
    },
    receipt: Receipt { ... },
    status: Doubt,  // Reflects the preflight decision
    ghost: Some("ghost_preflight_001"),
}
```

---

## 7. pack.bundle

**One line:** Share and reproduce with proof.

### What it does

Creates a verifiable bundle containing:
- Inputs used
- Outputs produced
- All receipts
- Ledger entries
- Hashes for verification

### UX

```bash
# Pack a span and its children
logline pack bundle --span span_experiment_001

# Pack an incident
logline pack bundle --incident incident_20260124

# Pack with specific outputs
logline pack bundle --span span_xyz --include-artifacts

# Export formats
logline pack bundle --span span_xyz --format tar.gz
logline pack bundle --span span_xyz --format zip
```

### Example output

```
# Pack Bundle: span_experiment_001

## Contents
- manifest.json (bundle metadata)
- inputs/
  - params.json
  - config.yaml
- outputs/
  - results.json
  - metrics.csv
- receipts/
  - receipt_001.json
  - receipt_002.json
- ledger/
  - entries.jsonl
- verification/
  - hashes.json
  - signatures.json

## Verification
Bundle hash: blake3:abc123...
Signature: ed25519:def456...
Signer: experiment-runner@logline.world

## Usage
To verify: logline pack verify bundle_span_experiment_001.tar.gz
To replay: logline pack replay bundle_span_experiment_001.tar.gz
```

### ReceiptBundle

```rust
ReceiptBundle {
    output: PackBundle {
        bundle_id: "bundle_span_experiment_001",
        contents: BundleContents { ... },
        verification: BundleVerification {
            hash: "blake3:...",
            signature: "ed25519:...",
            signer: "...",
        },
        path: "bundle_span_experiment_001.tar.gz",
    },
    receipt: Receipt { ... },
    status: Allow,
    ledger_entry: Some("entry_pack_001"),
}
```

---

## 8. lab.notebook

**One line:** Science with receipts.

### What it does

Transforms execution history into research notebook:
- Hypothesis → execution → results format
- Linked receipts for reproducibility
- Export to Jupyter, Markdown, or HTML

### UX

```bash
# Create notebook from spans
logline lab notebook --spans "span_experiment_*" --title "Protein Folding v3"

# Create from time range
logline lab notebook --from "2026-01-01" --to "2026-01-15" --tag research

# Export formats
logline lab notebook --spans "span_exp_*" --format jupyter
logline lab notebook --spans "span_exp_*" --format markdown
logline lab notebook --spans "span_exp_*" --format html
```

### Example output (Markdown)

```markdown
# Lab Notebook: Protein Folding v3

**Generated:** 2026-01-24T15:00:00Z  
**Spans:** 15  
**Receipts:** 47  
**Verification:** All receipts valid ✓

---

## Experiment 1: Baseline Configuration

**Hypothesis:** Default parameters should achieve >80% accuracy

**Execution:** span_exp_baseline_001
- Started: 2026-01-10T09:00:00Z
- Duration: 4h 23m
- Parameters: `{"learning_rate": 0.001, "epochs": 100}`

**Results:**
- Accuracy: 78.3%
- Loss: 0.234
- Receipt: receipt_baseline_001 [verified ✓]

**Conclusion:** Below target. Adjusting learning rate.

---

## Experiment 2: Increased Learning Rate

**Hypothesis:** Higher learning rate will improve convergence

**Execution:** span_exp_lr_002
- Started: 2026-01-11T10:00:00Z
- Duration: 3h 45m
- Parameters: `{"learning_rate": 0.01, "epochs": 100}`

**Results:**
- Accuracy: 84.7% ✓
- Loss: 0.189
- Receipt: receipt_lr_002 [verified ✓]

**Conclusion:** Target achieved. Proceeding with this configuration.

---

## Reproducibility

All experiments can be reproduced:
```bash
logline pack replay bundle_protein_folding_v3.tar.gz
```

Bundle hash: blake3:abc123...
```

### ReceiptBundle

```rust
ReceiptBundle {
    output: LabNotebook {
        title: "Protein Folding v3",
        experiments: Vec<Experiment> {
            hypothesis, execution, results, conclusion, receipt,
        },
        reproducibility: ReproducibilityInfo {
            bundle_command: "...",
            bundle_hash: "...",
        },
    },
    receipt: Receipt { ... },
    status: Allow,
    ledger_entry: Some("entry_notebook_001"),
}
```

---

## Summary: Why these commands matter

| Command | Time saved | Confidence gained | Clarity delivered |
|---------|------------|-------------------|-------------------|
| incident.timeline | Hours → minutes | Evidence-backed | Narrative structure |
| blame.trace | Days → seconds | Cryptographic proof | Clear chain |
| audit.report | Weeks → hours | Complete coverage | Board-ready |
| replay.verify | Manual → automatic | Determinism proof | No drift |
| diff.intentions | Review fatigue → focus | Risk assessment | Semantic view |
| gate.preflight | Post-disaster → prevention | Policy simulation | Clear decision |
| pack.bundle | "Works on my machine" → proof | Verifiable | Reproducible |
| lab.notebook | Scattered notes → structure | Receipt trail | Publication-ready |

These are the commands that make someone say: *"I need LogLine."*
