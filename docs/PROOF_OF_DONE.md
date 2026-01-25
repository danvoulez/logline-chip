# Proof of Done

Paste the output of these commands in a PR description or release note.

```bash
./RUN_SAFE.sh
```

Artifacts expected:
- `artifacts/receipt.json`
- `artifacts/context_frame.json`

If you want a minimal “stamp”:
```bash
sha256sum artifacts/receipt.json 2>/dev/null || shasum -a 256 artifacts/receipt.json
```
