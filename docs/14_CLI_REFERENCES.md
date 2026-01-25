# CLI References — Patterns from "gente grande"

**Purpose:** Document CLI patterns we're copying from production-grade tools.

**Principle:** These CLIs have been battle-tested by millions of users. Copy their patterns, not their code.

---

## 1. Platform CLIs (command tree, UX consistency)

### GitHub CLI (gh)

**Repository:** https://github.com/cli/cli  
**License:** MIT

**What to copy:**
- Command tree structure: `gh <noun> <verb>` (e.g., `gh pr create`)
- Output modes: human-readable default, `--json` for machines
- Help quality: examples in every command's help
- Interactive mode: prompts when TTY, flags when not
- Extensions: `gh extension install` pattern
- Auth flow: `gh auth login` with browser flow

**Example patterns:**
```bash
gh pr list                      # Human output
gh pr list --json number,title  # Machine output
gh pr create                    # Interactive if TTY
gh pr create --title "x" --body "y"  # Scriptable
```

### GitLab CLI (glab)

**Repository:** https://github.com/gitlab-org/cli  
**License:** MIT

**What to copy:**
- CI/CD focus: `glab ci view`, `glab pipeline`
- Release automation: `glab release create`
- Similar UX to gh (users know the pattern)

### AWS CLI

**Repository:** https://github.com/aws/aws-cli  
**License:** Apache 2.0

**What to copy:**
- Massive API surface, consistent patterns
- `--output json|text|table` flag
- `--query` for JMESPath filtering
- Config profiles: `--profile prod`
- Pagination: `--max-items`, `--starting-token`
- Docs generated from service models

**Example patterns:**
```bash
aws s3 ls --output json
aws ec2 describe-instances --query 'Reservations[].Instances[].InstanceId'
aws --profile prod s3 cp ...
```

---

## 2. Infrastructure CLIs (plugins, state, dry-run)

### kubectl

**Repository:** https://github.com/kubernetes/kubectl  
**License:** Apache 2.0

**What to copy:**
- Subcommand ecosystem (get, apply, delete, describe, logs, exec)
- `--dry-run=client|server` pattern
- `--watch` for streaming
- `--output yaml|json|wide|name`
- `-n namespace` context
- Plugin system (krew)
- Generated docs from schema

**Example patterns:**
```bash
kubectl apply -f manifest.yaml --dry-run=server
kubectl get pods -w
kubectl get pods -o jsonpath='{.items[*].metadata.name}'
kubectl describe pod/my-pod
```

### Krew (kubectl plugin manager)

**Repository:** https://github.com/kubernetes-sigs/krew  
**License:** Apache 2.0

**What to copy:**
- Plugin discovery and installation
- Controlled marketplace (reviewed plugins)
- Version management
- `kubectl krew install <plugin>`

### Helm

**Repository:** https://github.com/helm/helm  
**License:** Apache 2.0

**What to copy:**
- Lifecycle commands: `install`, `upgrade`, `rollback`, `uninstall`
- `--dry-run` and `--debug`
- Release history: `helm history`
- Diff before apply: `helm diff` (plugin)
- Values layering: `--values`, `--set`

**Example patterns:**
```bash
helm install myapp ./chart --dry-run
helm upgrade myapp ./chart --values prod.yaml
helm rollback myapp 3
helm history myapp
```

### Pulumi

**Repository:** https://github.com/pulumi/pulumi  
**License:** Apache 2.0

**What to copy:**
- Stack/workspace concept
- `pulumi preview` before `pulumi up`
- State management
- Structured outputs
- Policy as code integration

**Example patterns:**
```bash
pulumi preview          # Show what would change
pulumi up               # Apply changes
pulumi stack export     # Export state
pulumi policy new       # Create policy pack
```

---

## 3. Operations CLIs (polish, diagnostics)

### Fly (flyctl)

**Repository:** https://github.com/superfly/flyctl  
**License:** Apache 2.0

**What to copy:**
- Modern UX (colors, progress, clear errors)
- `fly doctor` for diagnostics
- Guided flows (not just flags)
- Homebrew distribution
- `fly logs` streaming

**Example patterns:**
```bash
fly launch              # Guided setup
fly deploy              # Deploy with progress
fly doctor              # Diagnose issues
fly logs                # Stream logs
```

### Sentry CLI (sentry-cli)

**Repository:** https://github.com/getsentry/sentry-cli  
**License:** BSD-3-Clause

**What to copy:**
- Multi-channel distribution (npm, brew, docker, binary)
- `sentry-cli releases` workflow
- Upload artifacts pattern
- CI-friendly output (non-TTY mode)
- `sentry-cli info` for debugging

**Example patterns:**
```bash
sentry-cli releases new v1.0.0
sentry-cli releases files v1.0.0 upload-sourcemaps ./dist
sentry-cli releases finalize v1.0.0
```

### K9s

**Repository:** https://github.com/derailed/k9s  
**License:** Apache 2.0

**What to copy:**
- TUI as serious product (not just CLI)
- Real-time updates
- Keyboard-driven navigation
- Prove that terminal UI can be professional

---

## 4. AI-in-terminal (session, git integration)

### Aider

**Repository:** https://github.com/paul-gauthier/aider  
**License:** Apache 2.0

**What to copy:**
- Session concept (ongoing interaction)
- Git integration (commits changes)
- Repo context awareness
- Incremental operation
- Clear diff output

**Example patterns:**
```bash
aider                   # Start session
aider --yes             # Auto-accept changes
aider file1.py file2.py # Scope to files
```

---

## 5. License notes

| Project | License | Safe to copy patterns? |
|---------|---------|------------------------|
| GitHub CLI | MIT | ✓ Yes |
| GitLab CLI | MIT | ✓ Yes |
| AWS CLI | Apache 2.0 | ✓ Yes |
| kubectl | Apache 2.0 | ✓ Yes |
| Krew | Apache 2.0 | ✓ Yes |
| Helm | Apache 2.0 | ✓ Yes |
| Pulumi | Apache 2.0 | ✓ Yes |
| Fly | Apache 2.0 | ✓ Yes |
| Sentry CLI | BSD-3 | ✓ Yes |
| K9s | Apache 2.0 | ✓ Yes |
| Aider | Apache 2.0 | ✓ Yes |
| Terraform | BSL 1.1 | ⚠️ Patterns OK, code risky |
| OpenTofu | MPL 2.0 | ✓ Yes (Terraform fork) |

---

## 6. Patterns extracted → LogLine requirements

### Command structure
- `logline <group> <action>` (like gh, kubectl)
- Groups: span, ledger, ghost, incident, audit, pack, lab, etc.
- Consistent verb patterns: create, list, get, delete, verify

### Output modes
- Human-readable default (colors, formatting)
- `--json` for machine consumption (canonized)
- `--output json|yaml|table` (like kubectl)
- `--query` for filtering (like AWS)

### Flags (consistent across commands)
- `--dry-run` — simulate without side effects
- `--wait` — wait for completion
- `--watch` — stream updates
- `--timeout` — operation timeout
- `--format` — output format
- `--verbose` / `-v` — more detail
- `--quiet` / `-q` — less output

### Config layering
1. Defaults (compiled)
2. Config file (`~/.config/logline/config.yaml`)
3. Environment variables (`LOGLINE_*`)
4. Flags (highest priority)

### Auth patterns
- `logline auth login` — browser flow (like gh)
- `logline auth token` — show current token
- `logline auth status` — show auth state
- Support for service account tokens

### Diagnostics
- `logline doctor` — diagnose issues (like fly)
- `logline version` — detailed version info
- `logline status` — system health

### Distribution
- Binary releases (GitHub Releases)
- Homebrew: `brew install logline`
- Cargo: `cargo install logline-cli`
- Docker: `docker run logline/cli`
- npm (optional): `npx logline`

### CI mode
- Detect non-TTY automatically
- No colors, no progress bars
- Machine-parseable output
- Exit codes: 0 (allow), 1 (deny), 2 (doubt)

### Completions
- `logline completion bash|zsh|fish|powershell`
- Generated from registry (not hand-written)

---

## 7. Implementation checklist

Based on these references, LogLine CLI must have:

- [ ] Command tree: `logline <group> <action>`
- [ ] Output: `--json`, `--output`, `--query`
- [ ] Dry run: `--dry-run` on mutating commands
- [ ] Watch: `--watch` on list/query commands
- [ ] Config: file + env + flags layering
- [ ] Auth: `logline auth login|token|status`
- [ ] Diagnostics: `logline doctor`, `logline version`
- [ ] Help: examples in every command
- [ ] Completions: generated from registry
- [ ] CI mode: non-TTY detection, clean output
- [ ] Distribution: brew + cargo + releases

---

## 8. Anti-patterns (avoid these)

| Anti-pattern | Seen in | Why bad |
|--------------|---------|---------|
| Inconsistent verbs | Many | User confusion |
| No `--json` option | Many | Breaks automation |
| Help without examples | Many | Users guess |
| TTY-only output | Many | Breaks CI |
| Manual completions | Many | Drift from commands |
| No dry-run | Many | Fear of running commands |
| Config not layered | Many | Hard to override |

---

## 9. Relationship to other docs

- **11_CHASSIS_LAW** — CLI is a surface (rule 4-6)
- **13_DOCGEN_SURFACE** — Help/completions generated from registry
- **31_COPIED** — CLI patterns added to copied patterns
- **20_PRODUCT_DECISIONS** — Command catalog

---

## Appendix: Quick reference card

```
# Pattern: gh/kubectl style
logline <group> <action> [resource] [flags]

# Examples following the pattern
logline span create --name "deploy-v1"
logline span list --status active
logline span get span_abc123
logline span close span_abc123 --outcome success

logline ledger query --since "2024-01-01"
logline ledger verify --entry entry_001

logline ghost list --status pending
logline ghost resolve ghost_001 --decision allow

logline incident timeline --trace trace_xyz
logline audit report --period 2024-Q1
logline pack bundle --span span_exp_001

# Universal flags
--json              # Machine output
--output json|yaml  # Format selection
--dry-run           # Simulate only
--watch             # Stream updates
--verbose           # More detail
--quiet             # Less output

# Config override
--config ./my-config.yaml
--profile production
LOGLINE_TOKEN=xxx logline ...
```
