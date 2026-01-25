# COPIED — Patterns que copiamos sem dó

**Purpose:** Document architectural patterns we copied from industry leaders, with sources.

---

## 1. Contract-first → generate surfaces

### Sources

**Goa** (Go design-first framework):
> "Goa provides a holistic approach for building microservices... define the design of your API using a simple Go DSL, and Goa generates code, documentation and clients."

- Link: https://github.com/goadesign/goa
- What they solved: API drift between spec and implementation
- How they solved it: Design DSL generates all artifacts

**Smithy** (AWS service modeling):
> "Smithy is a language for defining services and SDKs... Models can be used to generate clients, servers, documentation, and other artifacts."

- Link: https://smithy.io/2.0/quickstart.html
- What they solved: Consistent service definitions across AWS
- How they solved it: IDL with traits for extensibility

**OpenAPI Generator**:
> "OpenAPI Generator allows generation of API client libraries, server stubs, documentation and configuration automatically given an OpenAPI Spec."

- Link: https://openapi-generator.tech/
- Link: https://github.com/OpenAPITools/openapi-generator
- What they solved: Manual client/server code maintenance
- How they solved it: Templates generate from spec

### What we copy

1. **Contract is source of truth** — not code, not docs
2. **Generate, don't write** — surfaces come from contract
3. **Drift is bug** — manual edits to generated code are violations
4. **Templates are replaceable** — same contract, different output format

### LogLine application

```
commands/*.yaml  →  Registry  →  CLI/API/MCP adapters
     ↑                              ↓
  (source)                    (generated shells)
```

---

## 2. Breaking change detection as gate

### Source

**Buf** (Protocol Buffer tooling):
> "Buf provides lint, breaking change detection, and code generation for Protocol Buffers."

- Link: https://github.com/bufbuild/buf
- Link: https://buf.build/docs/breaking/

> "Breaking change detection helps you evolve your schema safely."

- What they solved: Accidental breaking changes in APIs
- How they solved it: Compare current vs previous, block incompatible changes

### What we copy

1. **Compare before publish** — current contract vs previous
2. **Block incompatible changes** — CI fails on breaking change
3. **Require explicit migration** — version bump or tombstone
4. **Document breaking policy** — what counts as breaking

### LogLine application

```bash
logline check contract --baseline v0.1.0
# Fails if:
# - command_id removed without tombstone
# - schema field removed or type changed
# - exposure demoted (api → internal)
```

---

## 3. Agent harness / loop

### Source

**OpenAI Codex** (agent architecture):
> "The agent loop is the core logic that orchestrates user ↔ model ↔ tool calls, repeating until the model stops emitting tool calls and returns a final message."

- Link: https://openai.com/index/unrolling-the-codex-agent-loop/

> "Context window management is responsibility of the agent/harness."

- What they solved: LLM-tool orchestration
- How they solved it: Central loop manages dispatch and context

### What we copy

1. **Single dispatcher** — one loop handles all tool calls
2. **Context management** — harness tracks state, not tools
3. **Tool calls as cycle** — dispatch → execute → return → maybe dispatch again
4. **Surfaces share harness** — CLI/Cloud/IDE use same loop

### LogLine application

```
User intent → Dispatcher → Policy → Handler → Receipt
                  ↑                              ↓
                  └──────────── (loop) ──────────┘
```

---

## 4. MCP as tool protocol

### Source

**MCP** (Model Context Protocol):
> "MCP is a protocol for connecting models to tools and context."

- Link: https://developers.openai.com/codex/mcp

- What they solved: Standardized tool interface for LLMs
- How they solved it: JSON-RPC with tools/list and tools/call

### What we copy

1. **tools/list** — registry of available tools
2. **tools/call** — invoke tool by name with arguments
3. **Streaming** — SSE for long-running operations
4. **Schema in protocol** — inputSchema for validation

### LogLine application

```json
// tools/list derived from registry
{
  "tools": [
    {
      "name": "span.create",
      "inputSchema": { /* from contract */ }
    }
  ]
}
```

---

## Summary

| Pattern | Source | Solved |
|---------|--------|--------|
| Contract-first | Goa, Smithy, OpenAPI | API drift |
| Breaking gates | Buf | Accidental breaks |
| Agent loop | Codex | Tool orchestration |
| Tool protocol | MCP | LLM integration |

---

## What this means for LogLine

These patterns are **not optional** — they're proven at scale.

If we find ourselves:
- Writing command names in CLI code → we're ignoring Goa/OpenAPI
- Changing schemas without version bump → we're ignoring Buf
- Having multiple dispatch paths → we're ignoring Codex
- Hand-writing MCP tool definitions → we're ignoring the protocol

The chassis law exists to enforce these patterns.
