use std::{env, path::PathBuf};

const USAGE: &str = "inkvyr <build|deploy> [--vault DIR]
Vault: --vault, INKVYR_VAULT, or the current directory.
Deployment requires INKVYR_PROJECT (Cloudflare Pages).";

pub struct Options {
    pub vault: PathBuf,
    pub project: Option<String>,
}

pub fn parse() -> Result<Option<Options>, String> {
    let mut args = env::args().skip(1);
    let project = match args.next().as_deref() {
        Some("build") => None,
        Some("deploy") => Some(crate::deploy::project()?),
        Some("--version" | "-V") => {
            println!("inkvyr {}", env!("CARGO_PKG_VERSION"));
            return Ok(None);
        }
        None | Some("--help" | "-h") => {
            println!("{USAGE}");
            return Ok(None);
        }
        _ => return Err(USAGE.into()),
    };
    let vault = match args.next().as_deref() {
        Some("--vault") => PathBuf::from(args.next().filter(|v| !v.is_empty()).ok_or(USAGE)?),
        None => env::var_os("INKVYR_VAULT")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(".")),
        _ => return Err(USAGE.into()),
    };
    if args.next().is_some() {
        return Err(USAGE.into());
    }
    Ok(Some(Options { vault, project }))
}
