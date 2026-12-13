use serde::Deserialize;
use std::{env, fs, io::Write, path::PathBuf, sync::OnceLock};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
const TEMPLATE: &str = include_str!("../config.example.toml");
static CONFIG: OnceLock<Config> = OnceLock::new();

#[derive(Deserialize)]
pub struct Config {
    pub site: Site,
    pub vault: Vault,
    #[serde(default)]
    pub social: Social,
    pub adsense: Option<Ads>,
    #[serde(skip)]
    pub styles: Option<String>,
    #[serde(skip)]
    pub publications: Option<String>,
    #[serde(skip)]
    pub favicon: Option<String>,
}
#[derive(Deserialize)]
pub struct Site {
    pub title: String,
    pub url: String,
    #[serde(default)]
    pub author: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub worker: String,
    pub ga_id: Option<String>,
    #[serde(default)]
    pub domains: Vec<String>,
}
#[derive(Deserialize)]
pub struct Vault {
    pub path: PathBuf,
}
#[derive(Default, Deserialize)]
pub struct Social {
    pub linktree: String,
}
#[derive(Deserialize)]
pub struct Ads {
    pub client: String,
    pub slot: String,
}

pub fn get() -> &'static Config {
    #[cfg(test)]
    CONFIG.get_or_init(|| toml::from_str(TEMPLATE).unwrap());
    CONFIG.get().expect("load config before rendering")
}

fn dir() -> Result<PathBuf> {
    Ok(PathBuf::from(env::var("HOME")?).join(".config/inkvyr"))
}

pub fn init() -> Result<()> {
    let dir = dir()?;
    fs::create_dir_all(&dir)?;
    let path = dir.join("config.toml");
    if !path.try_exists()? {
        fs::File::create_new(&path)?.write_all(TEMPLATE.as_bytes())?;
    }
    println!("Edit {}", path.display());
    Ok(())
}

pub fn load() -> Result<()> {
    let dir = dir()?;
    let path = dir.join("config.toml");
    if !path.try_exists()? {
        return Err("Run `inkvyr init` and edit ~/.config/inkvyr/config.toml first".into());
    }
    let mut c: Config = toml::from_str(&fs::read_to_string(path)?)?;
    if let Ok(rest) = c.vault.path.strip_prefix("~") {
        c.vault.path = PathBuf::from(env::var("HOME")?).join(rest);
    }
    if !c.vault.path.is_absolute() {
        return Err("vault.path must start with / or ~/".into());
    }
    if !regex::Regex::new(r"^https://[a-zA-Z0-9.-]+(:[0-9]+)?$")?
        .is_match(c.site.url.trim_end_matches('/'))
    {
        return Err("site.url must be an HTTPS origin".into());
    }
    if !c.social.linktree.is_empty() && !c.social.linktree.starts_with("https://") {
        return Err("social.linktree must start with https://".into());
    }
    if let Some(id) = &c.site.ga_id {
        if !regex::Regex::new(r"^G-[A-Z0-9]+$")?.is_match(id) {
            return Err("Invalid site.ga_id: expected a GA4 measurement ID (G-...)".into());
        }
    }
    if let Some(ad) = &c.adsense {
        if !regex::Regex::new(r"^ca-pub-[0-9]+$")?.is_match(&ad.client)
            || !regex::Regex::new(r"^[0-9]+$")?.is_match(&ad.slot)
        {
            return Err("Invalid AdSense client or slot".into());
        }
    }
    let asset = |name: &str| -> Result<Option<String>> {
        let path = dir.join(name);
        Ok(if path.try_exists()? {
            Some(fs::read_to_string(path)?)
        } else {
            None
        })
    };
    c.styles = asset("styles.css")?;
    c.publications = asset("publications.html")?;
    c.favicon = asset("favicon.svg")?;
    CONFIG
        .set(c)
        .map_err(|_| "Configuration already loaded".into())
}
