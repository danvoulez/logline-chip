# Docgen Surface

**Purpose:** Define documentation as a generated surface — same status as CLI/API/MCP.

**Law:** Docs, help, completions, and specs are generated from registry. Drift is bug.

---

## 1. Docgen is a surface

```
Contract → Registry → Surfaces
                        ├── CLI adapter
                        ├── API adapter
                        ├── MCP adapter
                        └── DOCS adapter  ← this document
```

Docgen is not "a script that runs sometimes." It's a first-class surface that produces artifacts from the same source of truth.

---

## 2. Generated artifacts

### 2.1 Markdown docs (for docs site / GitHub)

**Output:** `docs/generated/commands/`

```
docs/generated/
├── commands/
│   ├── index.md              # Command catalog
│   ├── span.create.md        # Per-command doc
│   ├── span.close.md
│   ├── ledger.query.md
│   └── ...
├── schemas/
│   ├── index.md              # Schema catalog
│   ├── span.md
│   ├── receipt.md
│   └── ...
├── surfaces/
│   ├── cli.md                # CLI usage guide
│   ├── api.md                # API reference
│   └── mcp.md                # MCP tool reference
├── changelog.md              # Generated from version diffs
└── breaking-changes.md       # Generated from compatibility checks
```

**Header in every generated file:**
```markdown
<!-- GENERATED FILE — DO NOT EDIT -->
<!-- Source: registry @ {commit_hash} -->
<!-- Generated: {timestamp} -->
<!-- Regenerate: logline docs build -->
```

### 2.2 Man pages (for real CLI)

**Output:** `dist/man/`

```
dist/man/
├── man1/
│   ├── logline.1
│   ├── logline-span.1
│   ├── logline-span-create.1
│   ├── logline-ledger.1
│   └── ...
```

**Format:** troff/groff (standard man format)

**Installation:** `logline docs install-man` copies to system man path

### 2.3 OpenAPI spec (for API surface)

**Output:** `dist/openapi/`

```
dist/openapi/
├── openapi.yaml              # Full spec
├── openapi.json              # Same, JSON format
└── components/
    ├── schemas.yaml          # Extracted schemas
    └── paths.yaml            # Extracted paths
```

**Derived from:**
- Command IDs → paths (`/v1/{command_id}`)
- Input schemas → request body
- Output schemas → response body
- Policy metadata → security schemes

### 2.4 MCP tool definitions (for MCP surface)

**Output:** `dist/mcp/`

```
dist/mcp/
├── tools.json                # tools/list response (static)
└── tool-cards/
    ├── span.create.md        # Rich description for LLM context
    ├── ledger.query.md
    └── ...
```

**Tool card format:**
```markdown
# span.create

Create a new span (unit of work) in the ledger.

## When to use
- Starting a new task, operation, or workflow
- Creating audit trail for an action

## Input
- `name` (string, required): Human-readable span name
- `parent_id` (string, optional): Parent span for nesting

## Output
- `span_id`: Created span identifier
- `receipt`: Verification receipt

## Example
{invocation example from contract}

## Policy
- Requires: auth
- Effects: ledger_write
- Idempotency: by span_id if provided
```

### 2.5 Shell completions

**Output:** `dist/completions/`

```
dist/completions/
├── logline.bash
├── logline.zsh
├── logline.fish
└── logline.ps1              # PowerShell (optional)
```

**Derived from:**
- Command tree (groups, subcommands)
- Flag definitions
- Enum values for arguments

**Installation:** `logline completion <shell>` prints to stdout (standard pattern)

### 2.6 Help text (runtime)

**Not a file** — generated at runtime from registry.

```bash
$ logline help span.create

logline span.create - Create a new span

USAGE:
    logline span create [OPTIONS] --name <NAME>

OPTIONS:
    --name <NAME>        Human-readable span name (required)
    --parent <ID>        Parent span ID for nesting
    --json               Output as JSON (default: human-readable)
    --help               Print this help

EXAMPLES:
    logline span create --name "deploy-v1.2.3"
    logline span create --name "subtask" --parent span_abc123

STATUS: stable
POLICY: requires auth, effects: ledger_write

See: https://docs.logline.world/commands/span.create
```

---

## 3. Contract fields required for docgen

Every command in contract must have:

```yaml
commands:
  - id: span.create
    version: 1.0.0
    
    # Required for docgen
    summary: "Create a new span"                    # 1 line, for listings
    description: |                                   # Longer, for detail pages
      Create a new span (unit of work) in the ledger.
      Spans are the fundamental unit of audit trail.
    
    # Schemas (already required for validation)
    input_schema: { $ref: "#/schemas/SpanCreateInput" }
    output_schema: { $ref: "#/schemas/SpanCreateOutput" }
    
    # Examples (required for good docs)
    examples:
      - title: "Basic span creation"
        invocation:
          name: "deploy-v1.2.3"
        expected_status: allow
        expected_output:
          span_id: "span_*"        # Wildcard for variable parts
          
      - title: "Nested span"
        invocation:
          name: "subtask"
          parent_id: "span_abc123"
        expected_status: allow
    
    # Stability (required for lifecycle)
    stability: stable              # experimental | stable | deprecated | tombstoned
    deprecated_message: null       # If deprecated, explain why and what to use instead
    
    # Policy (required for security docs)
    policy:
      auth: required
      effects: [ledger_write]
      budget: null
      idempotency: by_span_id
    
    # Exposure (already required for surfaces)
    exposure: [cli, api, mcp]
```

### Optional but recommended

```yaml
    # For better docs
    see_also: [span.close, span.query]    # Related commands
    tags: [spans, core, audit]             # For filtering/grouping
    since: "0.1.0"                          # Version introduced
```

---

## 4. Docgen commands

### `logline docs build`

Generates all doc artifacts.

```bash
$ logline docs build

Building docs from registry...
  ✓ Markdown docs: docs/generated/ (23 files)
  ✓ Man pages: dist/man/ (23 files)
  ✓ OpenAPI spec: dist/openapi/openapi.yaml
  ✓ MCP tools: dist/mcp/tools.json
  ✓ Completions: dist/completions/ (4 files)

Done. 53 artifacts generated.
```

**Flags:**
- `--only <surface>`: Generate only specific surface (markdown, man, openapi, mcp, completions)
- `--output <dir>`: Override output directory
- `--check`: Verify existing docs match registry (CI mode)

### `logline docs serve`

Local preview server for docs site.

```bash
$ logline docs serve

Serving docs at http://localhost:4000
Watching for registry changes...
```

### `logline docs check`

CI gate: fails if generated docs don't match committed docs.

```bash
$ logline docs check

Checking docs/generated/...
  ✗ commands/span.create.md: drift detected
    - Line 15: description changed
    - Line 23: example added

FAIL: Docs out of sync. Run 'logline docs build' and commit.
```

### `logline completion <shell>`

Prints completion script to stdout.

```bash
$ logline completion zsh > ~/.zsh/completions/_logline
$ logline completion bash >> ~/.bashrc
```

### `logline help <command>`

Prints help for a command (from registry, at runtime).

```bash
$ logline help span.create
$ logline span create --help   # Same thing
```

---

## 5. Directory structure (summary)

```
logline/
├── contract/
│   └── commands.yaml          # Source of truth
├── docs/
│   ├── 00_INDEX.md            # Hand-written (this stays)
│   ├── 11_CHASSIS_LAW.md      # Hand-written
│   └── generated/             # ⚠️ GENERATED — DO NOT EDIT
│       ├── commands/
│       ├── schemas/
│       └── ...
├── dist/
│   ├── man/                   # ⚠️ GENERATED
│   ├── openapi/               # ⚠️ GENERATED
│   ├── mcp/                   # ⚠️ GENERATED
│   └── completions/           # ⚠️ GENERATED
└── src/
    └── ...
```

**Rule:** Everything under `docs/generated/` and `dist/` is generated. Hand edits are overwritten.

---

## 6. CI integration

### Build pipeline

```yaml
# .github/workflows/docs.yml
jobs:
  docs:
    steps:
      - name: Build docs
        run: logline docs build
      
      - name: Check for drift
        run: logline docs check
      
      - name: Deploy (on main)
        if: github.ref == 'refs/heads/main'
        run: deploy-docs docs/generated/
```

### PR checks

```yaml
# On every PR
- name: Docs drift check
  run: |
    logline docs build
    git diff --exit-code docs/generated/
```

If docs changed but weren't regenerated → PR fails.

---

## 7. What this enables

| Capability | How |
|------------|-----|
| Always-current docs | Generated from registry |
| No doc drift | CI gate enforces |
| Multi-format | Same source → MD, man, OpenAPI, MCP |
| Consistent help | Runtime help = generated docs |
| Autocomplete | Completions from registry |
| API spec | OpenAPI from command schemas |
| LLM-friendly | MCP tool cards with rich context |

---

## 8. Anti-patterns (forbidden)

| Anti-pattern | Why it's wrong |
|--------------|----------------|
| Hand-editing `docs/generated/` | Will be overwritten; drift is bug |
| Writing help text in CLI code | Help comes from registry |
| Maintaining separate OpenAPI file | Spec is generated from contract |
| Manual completion scripts | Completions are generated |
| Docs that mention commands not in registry | Docs and registry must match |

---

## 9. Relationship to other docs

- **11_CHASSIS_LAW.md** → Docgen is subject to "drift is bug" rule
- **10_ENGINE_MINIMUM.md** → Docgen is a surface adapter (same pattern)
- **31_COPIED.md** → Pattern copied from kubectl docs generation
- **20_PRODUCT_DECISIONS.md** → Which commands exist (docgen documents them)

---

## 10. Law (add to 11_CHASSIS_LAW.md)

```markdown
### Docs are generated
13. **Docs, help, and completions are surfaces.** Generated from registry, not written.
14. **Doc drift is bug.** CI fails if generated docs don't match committed docs.
```

---

## Appendix: Example generated command doc

**File:** `docs/generated/commands/span.create.md`

```markdown
<!-- GENERATED FILE — DO NOT EDIT -->
<!-- Source: registry @ abc123f -->
<!-- Generated: 2026-01-24T13:00:00Z -->
<!-- Regenerate: logline docs build -->

# span.create

Create a new span (unit of work) in the ledger.

**Status:** stable  
**Since:** 0.1.0  
**Exposure:** cli, api, mcp

## Summary

Create a new span (unit of work) in the ledger. Spans are the fundamental 
unit of audit trail.

## Usage

### CLI

```bash
logline span create --name <NAME> [--parent <ID>]
```

### API

```http
POST /v1/span.create
Content-Type: application/json

{
  "name": "deploy-v1.2.3",
  "parent_id": "span_abc123"  // optional
}
```

### MCP

```json
{
  "name": "span.create",
  "arguments": {
    "name": "deploy-v1.2.3"
  }
}
```

## Input

| Field | Type | Required | Description |
|-------|------|----------|-------------|
| `name` | string | yes | Human-readable span name |
| `parent_id` | string | no | Parent span ID for nesting |

## Output

| Field | Type | Description |
|-------|------|-------------|
| `span_id` | string | Created span identifier |
| `receipt` | Receipt | Verification receipt |

## Examples

### Basic span creation

```bash
logline span create --name "deploy-v1.2.3"
```

Expected status: `allow`

### Nested span

```bash
logline span create --name "subtask" --parent span_abc123
```

Expected status: `allow`

## Policy

- **Auth:** required
- **Effects:** ledger_write
- **Idempotency:** by span_id if provided

## See also

- [span.close](./span.close.md)
- [span.query](./span.query.md)

---

*[Back to command index](./index.md)*
```
