# LogLine — FIX Status (2026-01-25)

Este documento consolida o status dos FIXes do playbook.

---

## ✅ FIXES APLICADOS NESTA SESSÃO

### 1. Engine: Schema validation hard-stop
**Playbook item:** `[Engine] Engine validates input schema before execution`

**O que foi feito:**
- Input schema failure agora resulta em `Status::Deny` (não Doubt)
- Execução é pulada se schema falhar
- Badge agora indica motivo: `DENY_SCHEMA_INPUT`

**Arquivo:** `crates/logline-engine/src/engine.rs`

### 2. Engine: Plan-apply dry_run/plan_only enforcement
**Playbook item:** `[Handlers] Plan-apply mode exists and is side-effect safe`

**O que foi feito:**
- Apply é pulado se `dry_run` ou `plan_only` estiver setado
- Plan JSON é retornado como output nesses casos
- Verify report indica `exec.apply_skipped`

**Arquivo:** `crates/logline-engine/src/engine.rs`

### 3. xtask verify: Verificar TODOS os arquivos gerados
**Playbook item:** `[Verification] cargo xtask verify detects drift (ALL generated outputs)`

**O que foi feito:**
- Verify agora compara todos os arquivos:
  - `generated/command_index.json`
  - `generated/cli_registry.rs`
  - `generated/api_routes.rs`
  - `generated/mcp_tools.rs`
  - `generated/dim_registry.rs`
- Lista arquivos com drift
- Falha se qualquer arquivo estiver desatualizado

**Arquivo:** `xtask/src/main.rs`

### 4. Policy unit tests
**Playbook item:** `[Testing] Policy unit tests exist`

**O que foi feito:**
- Testes para `evaluate_policy()`:
  - Allow when no requirements
  - Deny on effects not allowed
  - Doubt on missing tenant
  - Doubt on missing idempotency
  - Override lifts Deny to Allow
  - Override does not fix missing fields
  - Allow with all effects permitted
  - Deny on auth insufficient

**Arquivo:** `crates/logline-engine/src/policy_tests.rs`

### 5. SAFE FIRST RUN golden test
**Playbook item:** `[Testing] Golden test for SAFE FIRST RUN exists`

**O que foi feito:**
- Teste que verifica `demo.ping`:
  - Status é Allow
  - Badge é ALLOW
  - Output contém echo
  - Continuity artifacts não estão vazios
  - Canon hashes estão presentes
  - Verify report tem checks esperados

**Arquivo:** `tests/safe_first_run.rs`

---

## 🔲 FIXES PENDENTES

### PHASE 1 — Drift gate

- [ ] **[CLI] CLI verify subcommand** — Atualmente só carrega engine e imprime count
  - Fix: Fazer CLI verify chamar `cargo xtask verify`
  - Ou: Remover CLI verify e documentar para usar xtask

- [ ] **[MCP] MCP tool registry** — Endpoints MCP não estão completos
  - Fix: Adicionar `/mcp/sse` e `/mcp/tools` endpoints
  - Fix: Adicionar testes

- [ ] **[Testing] Codegen determinism tests** — Não existem
  - Fix: Adicionar teste que roda generate 2x e compara bytes

### PHASE 2 — Golden tests

- [ ] **[API] API emits continuity artifacts** — API só retorna receipt JSON
  - Decisão: API escreve artifacts server-side OU expõe apenas receipts
  - Documentar comportamento

- [ ] **[Continuity] Artifacts determinísticos** — MD tem timestamps variáveis
  - Fix: Remover timestamps de dentro do MD ou declará-los
  - Fix: Adicionar hashes/anchors estáveis nas seções

- [ ] **[Repo] README** — Precisa atualizar com SAFE FIRST RUN commands
  - Fix: Adicionar seção de quick start

- [ ] **[Shipping] Irradiation surfaces** — Não implementado
  - Status: Próxima fase (após SAFE FIRST RUN)

### PHASE 3 — Override accountability

- [ ] **[Policy] Override requires signature** — OverrideInfo.signed_by não é verificado
  - Fix: Adicionar verificação de assinatura
  - Fix: Registrar override no ledger com actor+reason+signature

---

## 📋 PROOF OF DONE (SAFE FIRST RUN)

Para considerar SAFE FIRST RUN completo:

```bash
# 1. Build passa
cargo build

# 2. Todos os testes passam
cargo test

# 3. Verify passa (todos os arquivos gerados)
cargo xtask verify

# 4. dispatch demo.ping retorna Allow
cargo run -p logline-cli -- dispatch demo.ping --message "hello"
# Deve retornar badge: ALLOW

# 5. Artifacts são gerados
ls artifacts/
# receipt.json, context_frame.json, narrative_context.md, handoff.md
```

---

## 🎯 PRÓXIMOS PASSOS (ordem recomendada)

1. **Rodar `cargo build`** — Verificar que compila
2. **Rodar `cargo test`** — Verificar que testes passam
3. **Rodar `cargo xtask verify`** — Verificar drift
4. **Rodar dispatch demo.ping** — Verificar SAFE FIRST RUN
5. **Aplicar FIXes pendentes de PHASE 1** — CLI verify, MCP endpoints, codegen determinism
6. **Aplicar FIXes pendentes de PHASE 2** — API artifacts, README
7. **PHASE 3** — Override accountability (após SAFE FIRST RUN passar)
