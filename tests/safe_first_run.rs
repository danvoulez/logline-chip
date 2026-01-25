//! SAFE FIRST RUN test
//!
//! Verifies that `demo.ping` works with:
//! - No network
//! - No writes outside artifacts/
//! - Receipt + Context + Narrative + Handoff generated
//! - Status: Allow

use anyhow::Result;
use logline_core::{Invocation, Status};
use logline_engine::Engine;
use std::path::PathBuf;

fn test_root() -> PathBuf {
    // Find the workspace root (where Cargo.toml with [workspace] is)
    let manifest_dir = env!("CARGO_MANIFEST_DIR");
    PathBuf::from(manifest_dir)
        .parent() // crates
        .unwrap()
        .parent() // logline_project
        .unwrap()
        .to_path_buf()
}

#[test]
fn test_safe_first_run_demo_ping() -> Result<()> {
    let root = test_root();
    
    // Load engine
    let engine = Engine::load_from_root(&root)?;
    
    // Verify demo.ping exists in registry
    assert!(
        engine.contract("demo.ping").is_some(),
        "demo.ping must exist in registry"
    );
    
    // Create invocation
    let input = serde_json::json!({"message": "hello from test"});
    let inv = Invocation::new("demo.ping".to_string(), input);
    
    // Execute
    let res = engine.execute(inv)?;
    
    // Verify status is Allow (SAFE FIRST RUN must pass)
    assert_eq!(
        res.receipt.status,
        Status::Allow,
        "demo.ping should return Allow, got {:?}. Reasons: {:?}",
        res.receipt.status,
        res.receipt.policy.as_ref().map(|p| &p.reasons)
    );
    
    // Verify badge
    assert_eq!(res.receipt.badge, "ALLOW");
    
    // Verify output contains echo
    assert!(
        res.output.get("echo").is_some(),
        "output should contain echo field"
    );
    
    // Verify continuity artifacts are generated (not empty)
    assert!(
        !res.narrative_context_md.is_empty(),
        "narrative_context should not be empty"
    );
    assert!(
        !res.handoff_md.is_empty(),
        "handoff should not be empty"
    );
    
    // Verify context_frame has required fields
    assert!(!res.context_frame.trace_id.is_empty());
    assert!(!res.context_frame.invocation_id.is_empty());
    assert!(!res.context_frame.registry_version.is_empty());
    
    // Verify canonical hashes are present
    assert!(!res.receipt.input.cid.is_empty());
    assert!(!res.receipt.output.cid.is_empty());
    
    // Verify verify report has expected checks
    let verify = &res.receipt.verify;
    assert!(
        verify.checks.iter().any(|c| c.name == "canon.input.stable" && c.pass),
        "canon.input.stable should pass"
    );
    assert!(
        verify.checks.iter().any(|c| c.name == "canon.output.stable" && c.pass),
        "canon.output.stable should pass"
    );
    
    Ok(())
}

#[test]
fn test_demo_ping_effects_are_empty() -> Result<()> {
    let root = test_root();
    let engine = Engine::load_from_root(&root)?;
    
    let contract = engine.contract("demo.ping").expect("demo.ping must exist");
    
    // SAFE FIRST RUN: demo.ping must have no dangerous effects
    assert!(
        contract.effects.is_empty(),
        "demo.ping must have empty effects for SAFE FIRST RUN, got {:?}",
        contract.effects
    );
    
    Ok(())
}

#[test]
fn test_unknown_command_returns_error() {
    let root = test_root();
    let engine = Engine::load_from_root(&root).expect("engine should load");
    
    let inv = Invocation::new("nonexistent.command".to_string(), serde_json::json!({}));
    let res = engine.execute(inv);
    
    assert!(res.is_err(), "unknown command should return error");
}
