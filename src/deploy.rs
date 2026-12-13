use std::{fs, path::Path, process::Command};

pub fn worker() -> Result<&'static str, String> {
    let name = &crate::settings().site.worker;
    if !regex::Regex::new(r"^[a-z0-9]([a-z0-9-]{0,61}[a-z0-9])?$")
        .unwrap()
        .is_match(name)
    {
        return Err("Set site.worker to a valid Cloudflare Worker name".into());
    }
    Ok(name)
}

pub fn publish(
    name: &str,
    vault: &Path,
    output: &Path,
    count: usize,
) -> Result<(), Box<dyn std::error::Error>> {
    if count == 0 || !vault.join("Note/Research").is_dir() || !vault.join("Note/Tech").is_dir() {
        return Err("Refusing to deploy an empty site or incomplete vault".into());
    }
    // Keep Cloudflare configuration outside the published directory.
    let dir = output.parent().ok_or("Missing build directory")?;
    let mut config = serde_json::json!({"worker": {
        "name": name,
        "compatibilityDate": "2026-01-01",
        "assets": {"notFoundHandling": "404-page", "htmlHandling": "force-trailing-slash"}
    }});
    let domains = &crate::settings().site.domains;
    if !domains.is_empty() {
        config["worker"]["domains"] = serde_json::json!(domains);
    }
    fs::write(
        dir.join("cloudflare.config.ts"),
        format!("export default {config};\n"),
    )?;
    let status = Command::new("cf")
        .current_dir(dir)
        .arg("deploy")
        .arg(output)
        .status()
        .map_err(|e| format!("Cannot start Cloudflare CLI (cf): {e}"))?;
    if !status.success() {
        return Err("Cloudflare Workers deployment failed".into());
    }
    Ok(())
}
