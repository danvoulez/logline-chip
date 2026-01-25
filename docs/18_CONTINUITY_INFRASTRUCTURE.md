# 18 — Continuity Infrastructure (Narrative + Handover + Anchors)

**Version:** 0.1.0  
**Status:** Canonical (Chassis)  
**Last updated:** 2026-01-24

---

## Lei

> **Narrative Context + Handover não são UX. São infraestrutura de continuidade.**

O engine sempre gera artefatos de continuidade. O próximo ciclo sempre começa lendo isso — não "memória da plataforma".

Se isso for opcional, morre. Portanto: SPEC.

---

## 0. Propósito

Este documento define os **invariantes de continuidade** do LogLine:

- **Context Frame**: estado canônico (frio, máquina)
- **Narrative Context**: estado em 1ª pessoa (quente, convincente)
- **Handover**: compromisso de fim de sessão (próximo passo)
- **Anchors**: citações verificáveis (hash + path)
- **Lens**: escopo governado (o que o agente pode ver/tocar)
- **Evidence Mode**: respostas sempre com prova

Esses não são comandos opcionais. São **outputs obrigatórios do engine** e **inputs obrigatórios pro próximo modelo**.

---

## 1. Os três artefatos de continuidade

### 1.1 Context Frame (canônico, frio)

**O que é:** JSON determinístico com o estado completo da sessão/workspace.

**Quando é gerado:** A cada comando, ao final da sessão, e sob demanda.

**Formato mínimo:**

```json
{
  "frame_id": "frame_abc123",
  "timestamp": "2026-01-24T15:00:00Z",
  "workspace": {
    "root": "/path/to/workspace",
    "anchors": [
      {
        "anchor_id": "anchor_001",
        "path": "src/main.rs",
        "hash": "blake3:...",
        "line_range": [10, 25],
        "label": "main entrypoint"
      }
    ],
    "lens": {
      "include": ["src/**", "docs/**"],
      "exclude": ["target/**", "node_modules/**"],
      "locked": false
    }
  },
  "session": {
    "session_id": "session_xyz",
    "actor": "user@example.com",
    "started_at": "2026-01-24T14:00:00Z",
    "spans": ["span_001", "span_002"],
    "ghosts": ["ghost_001"]
  },
  "state": {
    "last_command": "span.create",
    "pending_decisions": 1,
    "open_questions": ["Should we refactor the auth module?"]
  },
  "canon_hash": "blake3:..."
}
```

**Invariantes:**
- Sempre canonizado via `json_atomic::canonize`
- Hash é computado do frame inteiro (sem o hash field)
- Verificável: `context.verify(frame)` retorna Allow/Deny

### 1.2 Narrative Context (1ª pessoa, quente)

**O que é:** Markdown em 1ª pessoa que "reencarna" o agente.

**Quando é gerado:** Junto com context_frame, sempre.

**Propósito:** Um modelo que lê isso consegue continuar o trabalho com skin-in-the-game.

**Formato mínimo:**

```markdown
# Narrative Context: LogLine Engine Development

## Who I am in this session
I'm working as Dan's development partner on the LogLine engine. 
My role is to help implement the chassis while maintaining spec compliance.

## What we've done
- Defined the 18-rule Chassis Law
- Created the Pack Binder architecture
- Established capability-gated handlers

## Where we are now
Currently implementing `logline_engine` core. The dispatch pipeline 
is working but we haven't integrated the registry loader yet.

## What's blocked (Ghosts)
- ghost_001: Unclear whether to use YAML or JSON for contract format
  - Waiting for: Dan's decision
  - My recommendation: YAML for human editing, JSON for runtime

## What I believe matters
The bijection between Registry and Handlers is the most important 
invariant. If we get this wrong, everything else drifts.

## Open questions for next session
1. Should we add a `--dry-run` flag to all mutating commands?
2. How do we handle schema migration for existing ledgers?

---
*Generated from frame_abc123 at 2026-01-24T15:00:00Z*
*Verify: logline context verify frame_abc123*
```

**Invariantes:**
- Sempre gerado junto com context_frame
- Referencia o frame_id para verificação
- Escrito em 1ª pessoa (skin-in-the-game)
- Inclui ghosts/bloqueios explicitamente

### 1.3 Handover (fim de sessão)

**O que é:** Markdown que encerra a sessão com compromisso e próximo passo.

**Quando é gerado:** Ao encerrar sessão (explícito ou timeout).

**Propósito:** O próximo ciclo (humano ou modelo) sabe exatamente onde continuar.

**Formato mínimo:**

```markdown
# Handover: Session session_xyz

## Summary of this session
In this session, we implemented the basic dispatch pipeline for 
logline_engine. We created 4 files and resolved 2 ghosts.

## What was accomplished
- [x] Created `dispatch.rs` with the 7-step pipeline
- [x] Implemented `ReceiptBundle` generation
- [x] Resolved ghost_001 (contract format → YAML)
- [x] Resolved ghost_002 (hash algorithm → blake3)

## What remains open
- [ ] Registry loader not yet integrated
- [ ] No tests for policy gate
- [ ] ghost_003: CLI flag naming convention

## Explicit commitments
1. Next session should start by integrating registry loader
2. Do not change the dispatch pipeline order without updating spec
3. ghost_003 needs Dan's input before proceeding

## Recommended next command
```bash
logline context load frame_abc123
```

## Verification
This handover can be verified against the ledger:
```bash
logline handover verify session_xyz
```

---
*Session ended: 2026-01-24T18:00:00Z*
*Duration: 4h*
*Spans: 12*
*Receipts: 47*
```

**Invariantes:**
- Sempre gerado ao fim de sessão
- Lista explicitamente o que ficou aberto
- Inclui comando recomendado para continuar
- Verificável contra ledger

---

## 2. Anchors (citações verificáveis)

### 2.1 O que é um Anchor

**Anchor** = referência verificável a um ponto específico do workspace.

```rust
struct Anchor {
    anchor_id: String,
    path: PathBuf,
    content_hash: String,      // blake3 do conteúdo no momento
    line_range: Option<(u32, u32)>,
    label: Option<String>,
    created_at: DateTime<Utc>,
}
```

### 2.2 Para que serve

- **Citações verificáveis:** "Conforme anchor_001, linha 15..."
- **Detecção de drift:** Se o arquivo mudou, o hash não bate
- **Evidence mode:** Respostas sempre referenciam anchors

### 2.3 Operações

| Operação | O que faz |
|----------|-----------|
| `anchor.create` | Cria anchor para path/range |
| `anchor.verify` | Verifica se conteúdo ainda bate com hash |
| `anchor.list` | Lista anchors do workspace |
| `anchor.refresh` | Atualiza hash se conteúdo mudou (cria novo anchor) |

### 2.4 Invariantes

- Anchor hash é sempre `blake3(canonize(content))`
- Anchors nunca são editados, só criados novos
- Anchor inválido (hash não bate) → status `stale`

---

## 3. Lens (escopo governado)

### 3.1 O que é Lens

**Lens** = definição do que o agente pode ver e tocar.

```rust
struct Lens {
    include: Vec<GlobPattern>,
    exclude: Vec<GlobPattern>,
    locked: bool,
    locked_by: Option<String>,
    locked_at: Option<DateTime<Utc>>,
}
```

### 3.2 Para que serve

- **Limitar escopo:** Agente só vê `src/**`, não vê `secrets/**`
- **Prevenir acidentes:** `locked: true` impede mudanças no lens
- **Auditoria:** Quem expandiu o escopo e quando

### 3.3 Operações

| Operação | O que faz |
|----------|-----------|
| `lens.set` | Define include/exclude patterns |
| `lens.lock` | Trava lens (requer unlock explícito) |
| `lens.unlock` | Destrava lens |
| `lens.check` | Verifica se path está dentro do lens |

### 3.4 Invariantes

- Handler só recebe `FsCapability` para paths dentro do lens
- Tentar acessar fora do lens → Deny (não erro silencioso)
- Lock/unlock são eventos no ledger

---

## 4. Evidence Mode (respostas com prova)

### 4.1 O que é Evidence Mode

**Evidence Mode** = regime onde toda afirmação deve ter anchor ou ser marcada como `unverified`.

### 4.2 Como funciona

Quando evidence mode está ativo:

```markdown
## Analysis

The bug is in the authentication module [anchor:auth_bug_001].
Specifically, line 47 doesn't handle null tokens [anchor:auth_bug_001:47].

The fix should follow the pattern used in `session.rs` [anchor:session_pattern].

**Unverified:** I believe this was introduced in commit abc123, but I 
haven't verified this against the git log.
```

### 4.3 Operações

| Operação | O que faz |
|----------|-----------|
| `evidence.enable` | Ativa evidence mode para a sessão |
| `evidence.disable` | Desativa evidence mode |
| `evidence.check` | Verifica se resposta tem anchors suficientes |

### 4.4 Invariantes

- Em evidence mode, afirmação sem anchor → warning ou doubt
- Anchors citados são verificados automaticamente
- `[unverified]` é tag explícita, não silêncio

---

## 5. Engine slots obrigatórios

O engine DEVE ter esses providers/managers:

```rust
pub struct Engine {
    // ... existing fields ...
    
    // Continuity infrastructure (REQUIRED)
    context_provider: Box<dyn ContextProvider>,
    narrative_renderer: Box<dyn NarrativeRenderer>,
    handover_emitter: Box<dyn HandoverEmitter>,
    anchor_store: Box<dyn AnchorStore>,
    lens_manager: Box<dyn LensManager>,
}

pub trait ContextProvider {
    fn current_frame(&self) -> ContextFrame;
    fn save_frame(&self, frame: &ContextFrame) -> Result<FrameId>;
    fn load_frame(&self, frame_id: &FrameId) -> Result<ContextFrame>;
    fn verify_frame(&self, frame: &ContextFrame) -> VerifyResult;
}

pub trait NarrativeRenderer {
    fn render(&self, frame: &ContextFrame) -> NarrativeContext;
}

pub trait HandoverEmitter {
    fn emit(&self, session: &Session) -> Handover;
    fn verify(&self, handover: &Handover) -> VerifyResult;
}

pub trait AnchorStore {
    fn create(&self, path: &Path, range: Option<LineRange>) -> Anchor;
    fn get(&self, anchor_id: &AnchorId) -> Option<Anchor>;
    fn verify(&self, anchor: &Anchor) -> AnchorStatus;
    fn list(&self, filter: AnchorFilter) -> Vec<Anchor>;
}

pub trait LensManager {
    fn current(&self) -> Lens;
    fn set(&self, lens: Lens) -> Result<()>;
    fn lock(&self, reason: &str) -> Result<()>;
    fn unlock(&self) -> Result<()>;
    fn check(&self, path: &Path) -> LensCheckResult;
}
```

---

## 6. Outputs obrigatórios

Ao final de cada sessão ou sob demanda, o engine DEVE gerar:

| Artefato | Formato | Obrigatório |
|----------|---------|-------------|
| `context_frame.json` | JSON (canonizado) | ✓ Sempre |
| `narrative_context.md` | Markdown (1ª pessoa) | ✓ Sempre |
| `handover.md` | Markdown | ✓ Ao fim de sessão |

Esses arquivos são **superfície** do LogLine tanto quanto CLI/API/MCP.

---

## 7. Comandos do pack (produto)

O `pack_continuity` (ou `pack_office`) implementa:

| Command | O que faz |
|---------|-----------|
| `context.render` | Gera context_frame + narrative_context |
| `context.load` | Carrega frame e "reencarna" |
| `context.verify` | Verifica integridade do frame |
| `handover.emit` | Encerra sessão com handover |
| `handover.verify` | Verifica handover contra ledger |
| `anchor.create` | Cria anchor |
| `anchor.verify` | Verifica anchor |
| `anchor.list` | Lista anchors |
| `lens.set` | Define escopo |
| `lens.lock` | Trava escopo |
| `lens.check` | Verifica path contra lens |
| `evidence.enable` | Ativa evidence mode |

---

## 8. Classificação (copied / adapted / original)

### COPIED (padrões que existem)
- Handoff de sessão (comum em agentes)
- Context frames (comum em orquestradores)
- File registry / version graph (git, etc.)
- Evidence mode / citations (academic, legal)

### ADAPTED (com gates + receipts + tri-state)
- Context frame → canonizado + hash + verificável
- Handoff → com receipts + ledger entries
- Anchors → com capability gating + lens
- Evidence mode → com tri-state (verified/unverified/doubt)

### ORIGINAL (LogLine)
- **Skin-in-the-game em 1ª pessoa como superfície oficial**
- **Ghost como estado formal de não-evidência**
- **Anchors canônicos via canonize + hash**
- **Capability-gated cognition (lens como capability)**
- **Narrative como output obrigatório do engine**

---

## 9. O que isso torna impossível

| Impossível | Por quê |
|------------|---------|
| Sessão sem contexto persistido | Engine sempre gera context_frame |
| Handoff "informal" | Handover é verificável contra ledger |
| Citação sem verificação | Anchors têm hash, drift é detectável |
| Escopo infinito | Lens limita, capability-gated |
| Afirmação sem prova em evidence mode | Deve ter anchor ou [unverified] |
| "Memória da plataforma" | Próximo ciclo lê context_frame, não magic |

---

## 10. Relationship to other docs

| Doc | Relationship |
|-----|--------------|
| 11_CHASSIS_LAW | Continuity outputs são obrigatórios (nova regra) |
| 12_CHASSIS_REFERENCES | Capability gating se aplica ao Lens |
| 15_HANDLER_CONTRACT | LensCapability é mais uma capability |
| 17_PACK_BINDER | pack_continuity registra handlers como qualquer pack |

---

## 11. Regras para Chassis Law

Adicionar ao 11_CHASSIS_LAW.md:

```markdown
### Continuity is mandatory
19. **Engine always generates context_frame + narrative_context.** No session without state.
20. **Handover is emitted at session end.** Verified against ledger.
21. **Anchors are canonical.** Hash via canonize, drift is detectable.
22. **Lens gates filesystem capability.** Outside lens = Deny.
```

---

## 12. One sentence

> **Narrative Context + Handover are not UX. They are continuity infrastructure. The engine generates them; the next cycle consumes them; memory is not magic.**
