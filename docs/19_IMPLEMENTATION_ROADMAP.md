# 19 — Implementation Roadmap (Now → Safe First Run)

**Version:** 0.1.0  
**Status:** Operational  
**Last updated:** 2026-01-24

---

## Definição de "Safe First Run"

> **SAFE FIRST RUN** = `logline dispatch core.ping` roda sem rede, sem writes fora do repo, sem secrets, com Receipt + Context/Narrative/Handoff gerados em `artifacts/`

- Todo efeito externo exige capability explícita (Chip as Code), caso contrário é Deny (ou Doubt/Ghost)
- `--override` gera X vermelho, exige `--reason`, assina e deixa rastro (liability)

---

## 0. Princípios

- [ ] Definir "SAFE FIRST RUN" como gate de release
- [ ] Definir que todo efeito externo exige capability explícita
- [ ] Definir que `--override` gera X vermelho, exige `--reason`, assina e deixa rastro

---

## 1. Organização mínima do repo

- [ ] Criar pasta `docs/` se não existir
- [ ] Criar pasta `schemas/` (fonte de contratos)
- [ ] Criar pasta `crates/` (código Rust)
- [ ] Criar pasta `templates/` (templates de superfícies)
- [ ] Criar pasta `generated/` (artefatos gerados; proibido editar)
- [ ] Criar pasta `packs/` (handlers/packs)
- [ ] Criar pasta `artifacts/` (saída de execução local)
- [ ] Criar pasta `tools/` (xtask/ship/codegen)
- [ ] Adicionar `.gitignore` para `artifacts/`, `generated/`, `target/`, `.env`
- [ ] Escrever `README.md` raiz com 10 linhas: "como rodar dispatch ping"
- [ ] Fixar "nome universal" das superfícies: CLI `logline`, API `/dispatch`, MCP tool `dispatch`

---

## 2. Workspace Rust canônico

- [ ] Garantir `Cargo.toml` raiz como workspace (`members: crates/*, packs/*`)
- [ ] Fixar `edition`/`version` no `[workspace.package]`
- [ ] Fixar deps comuns no `[workspace.dependencies]` (serde, tokio, clap, thiserror, etc.)
- [ ] Adicionar `rust-toolchain.toml` (stable)
- [ ] Adicionar `rustfmt.toml` (regras de formatação)
- [ ] Adicionar `clippy.toml` (deny unwrap/panic no core)
- [ ] Criar `justfile` com: check, lint, test, run-ping
- [ ] Proibir `unsafe` no core/engine por default (deny)
- [ ] Definir feature flags: `net`, `fs`, `secrets` (todas off no safe-first-run)

---

## 3. Contratos (schema-first) — o "ovo" real

- [ ] Criar `schemas/invocation.schema.json` (Invocation: command_id, input, meta)
- [ ] Criar `schemas/receipt.schema.json` (ReceiptBundle: status, policy_verdict, hashes, refs)
- [ ] Criar `schemas/continuity.schema.json` (ContextFrame/Handoff shape)
- [ ] Criar `schemas/release_plan.schema.json` (surfaces/targets/packs/gates/commands)
- [ ] Criar `schemas/release_plan.example.json` (mínimo com core.ping)
- [ ] Criar `schemas/command_registry.schema.json` (lista gerada de comandos + IDs estáveis)
- [ ] Criar `schemas/capabilities.schema.json` (caps permitidas + parâmetros)
- [ ] Criar `schemas/policy.schema.json` (gates: allow/deny/doubt + regras)
- [ ] Definir "IDs estáveis" para comandos (string estável + hash canônico opcional)
- [ ] Definir enum tri-state oficial: `allow | deny | doubt`
- [ ] Definir ghost como forma de doubt + `missing_fields[]`/`missing_evidence[]`

---

## 4. Crate `logline_engine` (o chassi)

- [ ] Criar crate `crates/logline_engine`
- [ ] Implementar `Engine::dispatch(invocation) -> ReceiptBundle`
- [ ] Implementar `Registry::load()` (carrega registry gerado do ReleasePlan)
- [ ] Implementar `SchemaGate::validate(invocation.input)` (JSON Schema strict)
- [ ] Implementar `PolicyGate::evaluate(invocation, ctx) -> allow/deny/doubt`
- [ ] Implementar `CapabilityGate::check(invocation, caps) -> allow/deny/doubt`
- [ ] Implementar `HandlerRouter::route(command_id) -> handler`
- [ ] Implementar `Canon::canonize(value)` chamando `json_atomic::canonize` (SEM exceção)
- [ ] Implementar `ReceiptBuilder` (sempre retorna receipt; nunca void)
- [ ] Implementar `ContinuityEmitter` (sempre emite 3 arquivos em `artifacts/`)
- [ ] Implementar `ContextProvider` (gera `context_frame.json`)
- [ ] Implementar `NarrativeRenderer` (gera `narrative_context.md` 1ª pessoa)
- [ ] Implementar `HandoverEmitter` (gera `handoff.md` 1ª pessoa)
- [ ] Implementar `LedgerStub` (append-only local NDJSON em `artifacts/ledger.jsonl`)
- [ ] Implementar `TraceId` em todo receipt/context (id único por invocation)
- [ ] Implementar `Deny` com erro estruturado (code, message, details)
- [ ] Implementar `Doubt` com "o que falta" + instrução de resolução

---

## 5. Crate `json_atomic` como lei

- [ ] Adicionar dependency do `json_atomic` (crates.io) no engine
- [ ] Garantir que todo hash usa bytes de `canonize` (nunca `serde_json` bytes)
- [ ] Criar helper `hash_canon(value) -> b3:<hex>` no engine
- [ ] Incluir no receipt: `input_hash`, `output_hash`, `canon_version`
- [ ] Criar teste que falha se hash mudar com ordem de chaves diferente
- [ ] Criar teste que falha se alguém tentar hash sem canonize

---

## 6. Pack mínimo core com 1 comando real

- [ ] Criar crate `packs/logline_pack_core`
- [ ] Definir `core.ping` no contrato (schema input/output)
- [ ] Implementar handler `Ping` (não toca mundo; só ecoa)
- [ ] Garantir que handler não acessa FS/NET diretamente (só via caps)
- [ ] Registrar `core.ping` no registry gerado
- [ ] Criar fixture: `invocation_core_ping.json`
- [ ] Criar golden: `receipt_core_ping.json` (com campos estáveis, exceto IDs)

---

## 7. CLI `logline` (superfície burra)

- [ ] Criar crate `crates/logline_cli` (bin)
- [ ] Implementar `logline dispatch <command_id> [--json-input file|--key value...]`
- [ ] Implementar `--json` (print receipt completo)
- [ ] Implementar output humano default (resumo + badge)
- [ ] Implementar badge: ✅ allow, ❌ deny, ⚠️ doubt
- [ ] Implementar `--override --reason "..."` (gera receipt com X vermelho)
- [ ] Implementar `--dry-run` (não executa handlers com efeito; só simula)
- [ ] Implementar `logline run-ping` (atalho opcional)
- [ ] Implementar `logline status` (mostra versão, registry, policy summary)

---

## 8. API `/dispatch` (superfície burra)

- [ ] Criar crate `crates/logline_api` com HTTP server
- [ ] Implementar `POST /dispatch` (body = Invocation)
- [ ] Retornar ReceiptBundle sempre
- [ ] Adicionar header `X-LogLine-Status: allow|deny|doubt`
- [ ] Adicionar header `X-LogLine-Badge: ✅|❌|⚠️`
- [ ] Implementar `POST /override` ou param `?override=1` exigindo reason
- [ ] Desabilitar CORS aberto por default (safe)
- [ ] Desabilitar auth real por enquanto, mas manter hook `AuthGate` no engine

---

## 9. MCP `dispatch` (superfície burra)

- [ ] Criar crate `crates/logline_mcp`
- [ ] Implementar MCP SSE server (ou stdio)
- [ ] Expor tool única `dispatch`
- [ ] Tool `dispatch` aceita Invocation e retorna ReceiptBundle
- [ ] Tool `dispatch` descreve tri-state e ghost corretamente
- [ ] Tool `dispatch` documenta override (retorna X vermelho)
- [ ] Tool `dispatch` nunca executa fora de policy/caps

---

## 10. Continuidade como infra

- [ ] `context_frame.json` inclui: trace_id, invocation_id, law_version, registry_version, current_lens, caps_summary
- [ ] `narrative_context.md` inclui: "o que é verdade", "o que posso fazer", "o próximo passo permitido"
- [ ] `handoff.md` inclui: "o que fiz", "o que não fiz", "proof of done", "next allowed step"
- [ ] Garantir que cada dispatch reescreve os 3 arquivos
- [ ] Garantir que `handoff.md` sempre aponta para ledger refs/anchors
- [ ] Criar comando `logline context` que imprime o narrative_context atual
- [ ] Criar comando `logline handoff` que imprime o último handoff

---

## 11. Lens (escopo governado)

- [ ] Definir lens no ContextFrame (paths allowlist + file globs)
- [ ] Implementar `LensManager` com allowlist default: só repo atual
- [ ] Bloquear leitura fora do lens (Deny)
- [ ] Implementar `logline lens set <path/glob>` (gera receipt)
- [ ] Implementar `logline lens show` (mostra lens atual)
- [ ] Implementar `logline lens lock` (trava e exige override assinado para mudar)

---

## 12. Anchors (citabilidade)

- [ ] Implementar `workspace.index` que gera `anchors.jsonl`
- [ ] Anchor mínimo: `{path, blake3(file_bytes), size, mtime}`
- [ ] Incluir anchors refs no receipt quando ler arquivos
- [ ] Preparar infra para anchors por "range" (linha/offset) depois

---

## 13. Capabilities (Chip as Code)

- [ ] Definir `CapabilitySet` no engine (caps habilitadas na sessão)
- [ ] Default SafeFirstRun caps = `{ read_repo, write_artifacts }` apenas
- [ ] Proibir `net` por default (Deny)
- [ ] Proibir `write_repo` por default (Deny ou Doubt)
- [ ] Definir `cap.fs.write(path_prefix)` (scoped)
- [ ] Definir `cap.net.http(host_allowlist)` (scoped)
- [ ] Definir `cap.release.publish(target)` (scoped)
- [ ] Criar `caps.example.json` e carregar via env/arquivo
- [ ] Exibir no receipt `caps_effective`

---

## 14. Policy gates

- [ ] Gate `canon_required`: falha se output hash sem canonize
- [ ] Gate `continuity_required`: falha se não emitiu os 3 arquivos
- [ ] Gate `no_net_by_default`: falha se tentar rede sem cap
- [ ] Gate `no_repo_write_by_default`: falha se tentar write sem cap
- [ ] Gate `schema_strict`: falha se input não valida
- [ ] Gate `registry_stable_ids`: falha se IDs mudarem sem bump
- [ ] Gate `generated_no_edit`: falha se arquivo gerado modificado manualmente
- [ ] Implementar `policy_report` no receipt (gates pass/fail)

---

## 15. Override com "X vermelho"

- [ ] Definir estrutura `OverrideRecord` no schema
- [ ] Exigir `--override --reason` na CLI para furar Deny
- [ ] Marcar receipt com `badge = X_RED` e `override=true`
- [ ] Registrar `violated_gates[]` no receipt
- [ ] (Depois) integrar assinatura real (Ed25519) — mas já deixar slot no schema
- [ ] Registrar override no ledger NDJSON (append-only)
- [ ] Criar comando `logline overrides tail` (lista overrides)

---

## 16. Codegen mínimo

- [ ] Criar `tools/logline_xtask` (bin) para tarefas internas
- [ ] Implementar `logline xtask gen` (gera registry + stubs superfícies)
- [ ] Implementar `logline xtask ship` (placeholder, só valida gates)
- [ ] Gerar `generated/command_registry.json` a partir do ReleasePlan
- [ ] Gerar `generated/cli_help.md` a partir do registry
- [ ] Gerar `generated/openapi.json` (mínimo /dispatch)
- [ ] Gerar `generated/mcp_tools.json` (mínimo dispatch)
- [ ] Proibir edição manual de `generated/*` (stamp + header)

---

## 17. Testes e golden proofs

- [ ] Teste: `core.ping` retorna allow e output correto
- [ ] Teste: input inválido → deny com erro estruturado
- [ ] Teste: sem emitir continuidade → deny (gate)
- [ ] Teste: tentativa de net sem cap → deny
- [ ] Teste: tentativa de write_repo sem cap → deny
- [ ] Golden: receipt shape (campos obrigatórios existem)
- [ ] Golden: `narrative_context` contém "próximo passo permitido"
- [ ] Golden: `handoff` contém "proof of done"
- [ ] Teste: canonize invariance (ordem de chaves não altera hash)

---

## 18. "Primeiro run" (o momento mágico)

- [ ] Rodar `logline xtask gen` (gera registry/superfícies mínimas)
- [ ] Rodar `logline dispatch core.ping --message "oi"`
- [ ] Ver `artifacts/receipt.json` com allow
- [ ] Ver `artifacts/context_frame.json` gerado
- [ ] Ver `artifacts/narrative_context.md` gerado
- [ ] Ver `artifacts/handoff.md` gerado
- [ ] Ver `artifacts/ledger.jsonl` append-only com a execução

---

## 19. Segurança mínima

- [ ] Garantir "net off" por default no engine
- [ ] Garantir "write_repo off" por default no engine
- [ ] Garantir "secrets off" por default no engine
- [ ] Garantir path traversal bloqueado (no lens/caps)
- [ ] Garantir que override exige reason
- [ ] Garantir que API não expõe endpoints além de `/dispatch`

---

## 20. Só depois: ship/irradiation

- [ ] Definir targets: crates/github/brew/edge como mídia (não fonte)
- [ ] Implementar `xtask ship` com pipeline ordenado e receipts
- [ ] Implementar "deprecated publish" para crates antigas quando necessário
- [ ] Implementar compat gates de schema (tipo Buf) antes de publicar
- [ ] Implementar release receipts por superfície

---

## Próximo passo permitido (1 só, agora)

> **Criar a estrutura e o schema mínimo de Invocation/Receipt/ReleasePlan (seções 1-3).**

Isso destrava todo o resto sem retrabalho.

---

## Proof of Done (para cada seção)

| Seção | Proof of Done |
|-------|---------------|
| 1. Repo structure | `ls` mostra todas as pastas |
| 2. Workspace | `cargo check` passa |
| 3. Schemas | `jsonschema` valida examples |
| 4. Engine | `cargo test -p logline_engine` passa |
| 5. Canon | Hash invariance test passa |
| 6. Pack core | `core.ping` fixture valida |
| 7. CLI | `logline dispatch core.ping` retorna receipt |
| 8. API | `curl POST /dispatch` retorna receipt |
| 9. MCP | MCP tool call retorna receipt |
| 10-12 | Arquivos de continuidade existem em `artifacts/` |
| 13-14 | Policy gates falham quando devem |
| 15 | Override registrado no ledger |
| 16 | `generated/` existe e tem header "DO NOT EDIT" |
| 17 | Todos os testes passam |
| 18 | **SAFE FIRST RUN COMPLETE** |
| 19 | Nenhum cap perigoso habilitado por default |
| 20 | Ship pipeline existe (mesmo que placeholder) |
