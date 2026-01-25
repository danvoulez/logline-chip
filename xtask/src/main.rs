use anyhow::{anyhow, Context, Result};
use clap::{Parser, Subcommand};
use std::path::PathBuf;

#[derive(Debug, Parser)]
#[command(name = "xtask")]
struct Cli {
    #[arg(long, default_value = ".")]
    root: PathBuf,

    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Debug, Subcommand)]
enum Cmd {
    Gen,
    Verify,
    Test,
    Ship { plan: PathBuf },
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    match cli.cmd {
        Cmd::Gen => {
            logline_gen::generate(&cli.root)?;
            println!("ok: generated");
        }
        Cmd::Verify => verify(&cli.root)?,
        Cmd::Test => {
            // Delegate to cargo.
            let status = std::process::Command::new("cargo")
                .arg("test")
                .current_dir(&cli.root)
                .status()
                .context("cargo test")?;
            if !status.success() {
                return Err(anyhow!("tests failed"));
            }
        }
        Cmd::Ship { plan } => {
            let engine = logline_engine::Engine::load_from_root(&cli.root)?;
            let receipt = logline_engine::ship::run_ship_plan(&cli.root, &engine, &plan)?;
            let v = serde_json::to_value(&receipt).unwrap_or(serde_json::Value::Null);
            println!("{}", json_atomic::canon_string(&v));
        }
    }
    Ok(())
}

fn verify(root: &std::path::Path) -> Result<()> {
    // Compare generated output with a fresh generation under target/.
    // This avoids external tempdir deps and keeps writes inside the repo.
    let tmp_root = root.join("target/xtask_verify_tmp");

    if tmp_root.exists() {
        // Best-effort cleanup.
        let _ = std::fs::remove_dir_all(&tmp_root);
    }
    std::fs::create_dir_all(&tmp_root).context("create target/xtask_verify_tmp")?;

    // Copy minimal inputs
    std::fs::create_dir_all(tmp_root.join("commands"))?;
    for entry in std::fs::read_dir(root.join("commands")).context("read commands")? {
        let entry = entry?;
        let p = entry.path();
        if p.extension().and_then(|s| s.to_str()) == Some("yml") {
            let dest = tmp_root.join("commands").join(p.file_name().unwrap());
            std::fs::copy(&p, &dest)?;
        }
    }
    std::fs::copy(
        root.join("commands.lock.json"),
        tmp_root.join("commands.lock.json"),
    )
    .context("copy lock")?;

    // Run generation in tmp_root
    logline_gen::generate(&tmp_root)?;

    // FIX: Verify ALL generated files, not just command_index.json
    let generated_files = [
        "generated/command_index.json",
        "generated/cli_registry.rs",
        "generated/api_routes.rs",
        "generated/mcp_tools.rs",
        "generated/dim_registry.rs",
    ];

    let mut drift_detected = false;
    let mut drift_files = Vec::new();

    for file in generated_files {
        let fresh_path = tmp_root.join(file);
        let current_path = root.join(file);

        let fresh = match std::fs::read_to_string(&fresh_path) {
            Ok(s) => s,
            Err(e) => {
                eprintln!("warn: could not read fresh {}: {}", file, e);
                continue;
            }
        };

        let current = match std::fs::read_to_string(&current_path) {
            Ok(s) => s,
            Err(e) => {
                eprintln!("error: missing {}: {}", file, e);
                drift_detected = true;
                drift_files.push(file.to_string());
                continue;
            }
        };

        if fresh != current {
            drift_detected = true;
            drift_files.push(file.to_string());
            eprintln!("drift: {}", file);
        } else {
            println!("ok: {}", file);
        }
    }

    if drift_detected {
        return Err(anyhow!(
            "generated files out of date: {:?}. Run: cargo xtask gen",
            drift_files
        ));
    }

    println!("ok: all generated files verified");
    Ok(())
}
