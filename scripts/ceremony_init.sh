#!/usr/bin/env bash
set -euo pipefail

MODE="${1:-bootstrap}"
NAME="${2:-logline-v0.1.0}"

mkdir -p plans

cat > "plans/release_plan.${MODE}.json" <<JSON
{
  "version": 1,
  "mode": "${MODE}",
  "release_name": "${NAME}",
  "dry_run": true,
  "pins": {
    "logline": "0.1.0",
    "logline_cli": "0.1.0",
    "logline_worker": "0.1.0"
  },
  "targets": [
    {"id": "crates_resolve", "order_key": 10},
    {"id": "github_release", "order_key": 20},
    {"id": "cloudflare_deploy", "order_key": 30},
    {"id": "world_probe", "order_key": 40}
  ]
}
JSON

echo "Wrote plans/release_plan.${MODE}.json"
