use std::{env, path::Path, process::Command};

pub fn project() -> Result<String, String> {
    let name = env::var("INKVYR_PROJECT").unwrap_or_default();
    if name.is_empty()
        || name.len() > 58
        || name.starts_with('-')
        || name.ends_with('-')
        || !name
            .bytes()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
    {
        return Err("Set INKVYR_PROJECT to a valid Cloudflare Pages project name".into());
    }
    Ok(name)
}

pub fn publish(project: &str, vault: &Path, output: &Path, count: usize) -> Result<(), String> {
    if count == 0 || !vault.join("Note/Research").is_dir() || !vault.join("Note/Tech").is_dir() {
        return Err("Refusing to deploy an empty site or incomplete vault".into());
    }
    let status = Command::new("npx")
        .current_dir(output.parent().ok_or("Missing build directory")?)
        .args(["--yes", "wrangler@4", "pages", "deploy"])
        .arg(output)
        .arg(format!("--project-name={project}"))
        .arg("--branch=main")
        .status()
        .map_err(|e| format!("Cannot start npx: {e}"))?;
    if !status.success() {
        return Err("Wrangler deployment failed".into());
    }
    Ok(())
}
