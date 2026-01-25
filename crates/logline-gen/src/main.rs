use clap::{Parser, Subcommand};
use std::path::PathBuf;

#[derive(Debug, Parser)]
#[command(name = "logline-gen")]
#[command(about = "Generate LogLine registries from commands/*.yml", long_about = None)]
struct Cli {
    #[arg(long, default_value = ".")]
    root: PathBuf,

    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Debug, Subcommand)]
enum Cmd {
    Gen,
}

fn main() -> anyhow::Result<()> {
    let cli = Cli::parse();
    match cli.cmd {
        Cmd::Gen => {
            let idx = logline_gen::generate(&cli.root)?;
            println!("generated registry_version={}", idx.registry_version);
        }
    }
    Ok(())
}
