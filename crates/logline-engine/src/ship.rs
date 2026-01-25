use anyhow::{anyhow, Context, Result};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value as Json;
use std::fs;
use std::path::{Path, PathBuf};

use crate::Engine;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReleasePlan {
    pub version: i64,
    pub mode: String,
    pub release_name: String,
    #[serde(default)]
    pub dry_run: bool,
    #[serde(default)]
    pub pins: serde_json::Map<String, Json>,
    pub targets: Vec<Target>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Target {
    pub id: String,
    #[serde(default)]
    pub order_key: i64,
    #[serde(default)]
    pub depends_on: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TargetReceipt {
    pub id: String,
    pub ok: bool,
    pub started_at: DateTime<Utc>,
    pub ended_at: DateTime<Utc>,
    #[serde(default)]
    pub notes: Vec<String>,
    #[serde(default)]
    pub artifacts: serde_json::Map<String, Json>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ShipReceiptBundle {
    pub run_id: String,
    pub release_name: String,
    pub mode: String,
    pub dry_run: bool,
    pub ok: bool,
    pub started_at: DateTime<Utc>,
    pub ended_at: DateTime<Utc>,
    pub targets: Vec<TargetReceipt>,
}

pub fn run_ship_plan(
    root: &std::path::Path,
    _engine: &Engine,
    plan_path: &PathBuf,
) -> Result<ShipReceiptBundle> {
    let plan_s =
        fs::read_to_string(plan_path).with_context(|| format!("read plan {plan_path:?}"))?;
    let plan: ReleasePlan = serde_json::from_str(&plan_s).context("parse plan")?;

    verify_plan(&plan)?;

    let started_at = Utc::now();
    let run_id = format!("ship-{}", started_at.timestamp());

    let mut targets = plan.targets.clone();
    targets.sort_by_key(|t| t.order_key);

    let mut receipts = Vec::new();
    let mut overall_ok = true;

    for t in targets {
        let (ok, receipt) = run_target(root, &plan, &t)?;
        overall_ok &= ok;
        receipts.push(receipt);
        if !ok {
            break;
        }
    }

    let ended_at = Utc::now();

    let bundle = ShipReceiptBundle {
        run_id,
        release_name: plan.release_name.clone(),
        mode: plan.mode.clone(),
        dry_run: plan.dry_run,
        ok: overall_ok,
        started_at,
        ended_at,
        targets: receipts,
    };

    // Write ship bundle
    let gen_dir = root.join("generated");
    fs::create_dir_all(&gen_dir).ok();
    let out_path = gen_dir.join("ship_receipt_bundle.json");
    let out_json = serde_json::to_value(&bundle).unwrap_or(Json::Null);
    fs::write(out_path, json_atomic::canon_string(&out_json)).ok();

    Ok(bundle)
}

fn verify_plan(plan: &ReleasePlan) -> Result<()> {
    if plan.version != 1 {
        return Err(anyhow!("unsupported plan version"));
    }

    let ids: std::collections::HashSet<String> =
        plan.targets.iter().map(|t| t.id.clone()).collect();

    let require = |id: &str| {
        if !ids.contains(id) {
            return Err(anyhow!("plan missing required target: {id}"));
        }
        Ok(())
    };

    match plan.mode.as_str() {
        "bootstrap" => {
            require("crates_resolve")?;
            require("github_release")?;
            require("cloudflare_deploy")?;
            require("world_probe")?;
            if ids.contains("crates_publish") {
                return Err(anyhow!("bootstrap must not include crates_publish"));
            }
        }
        "irradiation" => {
            require("crates_resolve")?;
            require("crates_publish")?;
            require("github_release")?;
            require("cloudflare_deploy")?;
            require("world_probe")?;
        }
        other => return Err(anyhow!("unknown mode: {other}")),
    }

    Ok(())
}

fn run_target(root: &Path, plan: &ReleasePlan, target: &Target) -> Result<(bool, TargetReceipt)> {
    let started_at = Utc::now();
    let mut notes = Vec::new();
    let mut artifacts = serde_json::Map::new();

    let ok = match target.id.as_str() {
        "crates_resolve" => {
            let lock_path = root.join("generated/crate_world.lock.json");
            let lock = serde_json::json!({
                "version": 1,
                "locked_at": Utc::now().to_rfc3339(),
                "pins": plan.pins
            });
            fs::create_dir_all(root.join("generated")).ok();
            fs::write(&lock_path, json_atomic::canon_string(&lock))
                .context("write crate_world.lock.json")?;
            artifacts.insert(
                "lock_path".into(),
                Json::String(lock_path.to_string_lossy().to_string()),
            );
            true
        }
        "crates_publish" => {
            if plan.dry_run {
                notes.push("dry_run: simulate crates publish".into());
                true
            } else {
                notes.push("real crates_publish not implemented in this skeleton".into());
                false
            }
        }
        "github_release" => {
            if plan.dry_run {
                notes.push("dry_run: simulate github release".into());
                true
            } else {
                notes.push("real github_release not implemented in this skeleton".into());
                false
            }
        }
        "homebrew_update" => {
            if plan.dry_run {
                notes.push("dry_run: simulate homebrew update".into());
                true
            } else {
                notes.push("real homebrew_update not implemented in this skeleton".into());
                false
            }
        }
        "cloudflare_deploy" => {
            if plan.dry_run {
                notes.push("dry_run: simulate cloudflare deploy".into());
                true
            } else {
                notes.push("real cloudflare_deploy not implemented in this skeleton".into());
                false
            }
        }
        "world_probe" => {
            if plan.dry_run {
                notes.push("dry_run: simulate world probe".into());
                true
            } else {
                notes.push("real world_probe not implemented in this skeleton".into());
                false
            }
        }
        other => {
            notes.push(format!("unknown target: {other}"));
            false
        }
    };

    let ended_at = Utc::now();
    let receipt = TargetReceipt {
        id: target.id.clone(),
        ok,
        started_at,
        ended_at,
        notes,
        artifacts,
    };
    Ok((ok, receipt))
}
