use anyhow::{anyhow, Context, Result};
use clap::{Parser, Subcommand};
use std::{
    fs,
    path::PathBuf,
    process::{Command, Stdio},
};

#[derive(Debug, Parser)]
#[command(name = "dan")]
#[command(about = "Dan: terminal voice control helper", long_about = None)]
struct Cli {
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Debug, Subcommand)]
enum Cmd {
    Install,
    Doctor,
    RecStart,
    RecStop,
    Intent { text: String },
}

fn dan_dir() -> Result<PathBuf> {
    let home = std::env::var("HOME").context("HOME not set")?;
    Ok(PathBuf::from(home).join(".dan"))
}

fn tmp_dir() -> Result<PathBuf> {
    Ok(dan_dir()?.join("tmp"))
}

fn scripts_dir() -> Result<PathBuf> {
    Ok(dan_dir()?.join("scripts"))
}

fn ensure_layout() -> Result<()> {
    fs::create_dir_all(tmp_dir()?).context("create tmp")?;
    fs::create_dir_all(scripts_dir()?).context("create scripts")?;
    Ok(())
}

fn write_default_scripts() -> Result<()> {
    let scripts = scripts_dir()?;
    let transcribe = scripts.join("transcribe.sh");
    let route = scripts.join("route.sh");

    if !transcribe.exists() {
        fs::write(
            &transcribe,
            "#!/usr/bin/env bash\n\nset -euo pipefail\n\nWAV=\"$1\"\n\necho \"[dan] transcribe stub: $WAV\"\n# Replace with whisper.cpp / cloud ASR of your choice.\n# Must print transcript to stdout.\n\n# For now, just echo a placeholder transcript:\necho \"(transcript placeholder)\"\n",
        )?;
        make_executable(&transcribe)?;
    }

    if !route.exists() {
        fs::write(
            &route,
            "#!/usr/bin/env bash\n\nset -euo pipefail\n\nTRANSCRIPT=\"$1\"\n\necho \"[dan] route stub: $TRANSCRIPT\"\n# Replace this with: logline tdln translate ... or call your webhook.\n# Example:\n#   cargo run -p logline-cli -- tdln translate --kv text=\"$TRANSCRIPT\" --kv format=dsl\n\n",
        )?;
        make_executable(&route)?;
    }

    Ok(())
}

#[cfg(unix)]
fn make_executable(path: &PathBuf) -> Result<()> {
    use std::os::unix::fs::PermissionsExt;
    let mut perms = fs::metadata(path)?.permissions();
    perms.set_mode(0o755);
    fs::set_permissions(path, perms)?;
    Ok(())
}

#[cfg(not(unix))]
fn make_executable(_path: &PathBuf) -> Result<()> {
    Ok(())
}

fn check_cmd(name: &str) -> bool {
    Command::new(name)
        .arg("--version")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok()
}

fn rec_paths() -> Result<(PathBuf, PathBuf)> {
    let tmp = tmp_dir()?;
    Ok((tmp.join("rec.wav"), tmp.join("rec.pid")))
}

fn rec_start() -> Result<()> {
    ensure_layout()?;
    let (wav, pidf) = rec_paths()?;

    if pidf.exists() {
        return Err(anyhow!(
            "recording already running (pid file exists): {pidf:?}"
        ));
    }

    if !check_cmd("sox") {
        return Err(anyhow!("sox not found. Install it (brew install sox)"));
    }

    // sox -d -r 16000 -c 1 rec.wav
    let child = Command::new("sox")
        .arg("-d")
        .arg("-r")
        .arg("16000")
        .arg("-c")
        .arg("1")
        .arg(wav.to_string_lossy().as_ref())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .context("start sox")?;

    let pid = child.id();
    fs::write(&pidf, pid.to_string()).context("write pid file")?;

    // Detach: we don't wait.
    std::mem::forget(child);

    eprintln!("[dan] recording... (pid={pid})");
    Ok(())
}

fn rec_stop() -> Result<()> {
    ensure_layout()?;
    let scripts = scripts_dir()?;
    let (wav, pidf) = rec_paths()?;

    let pid_s = fs::read_to_string(&pidf).context("read pid")?;
    let pid: i32 = pid_s.trim().parse().context("parse pid")?;

    // best-effort kill
    #[cfg(unix)]
    {
        Command::new("kill")
            .arg("-INT")
            .arg(pid.to_string())
            .status()
            .ok();
    }

    // remove pid file
    fs::remove_file(&pidf).ok();

    if !wav.exists() {
        return Err(anyhow!("recorded wav not found: {wav:?}"));
    }

    let transcribe = scripts.join("transcribe.sh");
    let route = scripts.join("route.sh");

    let transcript = Command::new(&transcribe)
        .arg(wav.to_string_lossy().as_ref())
        .output()
        .with_context(|| format!("run transcribe: {transcribe:?}"))?;

    if !transcript.status.success() {
        return Err(anyhow!("transcribe failed"));
    }

    let text = String::from_utf8_lossy(&transcript.stdout)
        .trim()
        .to_string();
    eprintln!("[dan] transcript: {text}");

    let routed = Command::new(&route)
        .arg(&text)
        .status()
        .with_context(|| format!("run route: {route:?}"))?;

    if !routed.success() {
        return Err(anyhow!("route failed"));
    }

    Ok(())
}

fn main() -> Result<()> {
    let cli = Cli::parse();

    match cli.cmd {
        Cmd::Install => {
            ensure_layout()?;
            write_default_scripts()?;
            let path = dan_dir()?;
            println!("Installed to {path:?}");
        }
        Cmd::Doctor => {
            println!("sox: {}", if check_cmd("sox") { "ok" } else { "missing" });
            let path = dan_dir()?;
            println!("layout: {path:?}");
        }
        Cmd::RecStart => rec_start()?,
        Cmd::RecStop => rec_stop()?,
        Cmd::Intent { text } => {
            println!("[dan] intent: {text}");
            // Hook point: call logline engine or API.
        }
    }

    Ok(())
}
