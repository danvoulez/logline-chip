# LogLine — Docs Index

## Lei do chassi (curto, mandatório)
- [docs/11_CHASSIS_LAW.md](./11_CHASSIS_LAW.md) — 22 rules + Lei Fractal, no exceptions

## Referências e justificativas (com fontes)
- [docs/12_CHASSIS_REFERENCES.md](./12_CHASSIS_REFERENCES.md) — why each rule exists
- [docs/13_DOCGEN_SURFACE.md](./13_DOCGEN_SURFACE.md) — docs as fourth surface
- [docs/14_CLI_REFERENCES.md](./14_CLI_REFERENCES.md) — patterns from production CLIs
- [docs/15_HANDLER_CONTRACT.md](./15_HANDLER_CONTRACT.md) — handler interface and capabilities
- [docs/18_CONTINUITY_INFRASTRUCTURE.md](./18_CONTINUITY_INFRASTRUCTURE.md) — Narrative + Handover + Anchors + Lens

## Engine mínimo (sem decidir produto)
- [docs/10_ENGINE_MINIMUM.md](./10_ENGINE_MINIMUM.md) — the inevitable chassis
- [docs/16_ARCHITECTURE_OVERVIEW.md](./16_ARCHITECTURE_OVERVIEW.md) — how all pieces fit together
- [docs/17_PACK_BINDER.md](./17_PACK_BINDER.md) — Registry ↔ Handlers bijection

## Decisões de produto (catálogo e superfícies públicas)
- [docs/20_PRODUCT_DECISIONS.md](./20_PRODUCT_DECISIONS.md) — what we sell
- [docs/21_ADVANCED_COMMANDS.md](./21_ADVANCED_COMMANDS.md) — commands that deliver value
- [docs/19_IMPLEMENTATION_ROADMAP.md](./19_IMPLEMENTATION_ROADMAP.md) — tasklist: now → safe first run

## Proveniência (copiado vs adaptado vs original)
- [docs/30_PROVENANCE.md](./30_PROVENANCE.md) — hub
- [docs/31_COPIED.md](./31_COPIED.md) — patterns we copied
- [docs/32_ADAPTED.md](./32_ADAPTED.md) — patterns we modified
- [docs/33_ORIGINAL.md](./33_ORIGINAL.md) — what's ours

---

## Reading order

1. **11_CHASSIS_LAW** — the law (5 min)
2. **10_ENGINE_MINIMUM** — what the engine must have (10 min)
3. **30_PROVENANCE** → **31/32/33** — intellectual honesty (15 min)
4. **20_PRODUCT_DECISIONS** — what we're building (10 min)
5. **12_CHASSIS_REFERENCES** — deep justification (when needed)

---

## Maintenance rule

| Change type | Update these docs |
|-------------|-------------------|
| Core engine change | 10, 32 or 33 |
| New command/feature | 20 |
| New external inspiration | 31, then 32 if adapted |
| Rule violation discovered | 11 (add to violations table) |
