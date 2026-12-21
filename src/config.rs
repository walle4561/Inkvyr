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
    #[serde(default)]
    pub llms: Llms,
    #[serde(skip)]
    pub styles: Option<String>,
    #[serde(skip)]
    pub pages: Vec<Page>,
    #[serde(skip)]
    pub favicon: Option<String>,
}
#[derive(Deserialize)]
pub struct Site {
    #[serde(default)]
    pub language: Language,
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
#[derive(Clone, Copy, Default, Deserialize)]
pub enum Language {
    #[serde(rename = "en")]
    English,
    #[default]
    #[serde(rename = "zh-TW", alias = "zh-Hant")]
    Traditional,
}

pub fn text(en: &'static str, tw: &'static str) -> &'static str {
    match get().site.language {
        Language::English => en,
        Language::Traditional => tw,
    }
}

/// A hand-written HTML page from `~/.config/inkvyr/pages/<slug>.html`.
pub struct Page {
    pub route: String,
    pub title: String,
    pub description: String,
    pub html: String,
}
#[derive(Deserialize)]
pub struct Vault {
    pub path: PathBuf,
}
#[derive(Default, Deserialize)]
pub struct Social {
    pub linktree: String,
}
/// Free-form guidance placed at the top of `llms.txt`, before the generated links.
#[derive(Default, Deserialize)]
pub struct Llms {
    #[serde(default)]
    pub notes: String,
}
#[derive(Deserialize)]
pub struct Ads {
    pub client: String,
    pub slot: String,
}

pub fn get() -> &'static Config {
    CONFIG.get().expect("load config before rendering")
}

fn dir() -> Result<PathBuf> {
    Ok(PathBuf::from(env::var("HOME")?).join(".config/inkvyr"))
}

pub fn init() -> Result<()> {
    let dir = dir()?;
    fs::create_dir_all(dir.join("pages"))?;
    let path = dir.join("config.toml");
    if !path.try_exists()? {
        fs::File::create_new(&path)?.write_all(TEMPLATE.as_bytes())?;
    }
    println!("Edit {}", path.display());
    println!("Optional public HTML pages: {}/pages/", dir.display());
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
    c.favicon = asset("favicon.svg")?;
    c.pages = load_pages(&dir.join("pages"))?;
    CONFIG
        .set(c)
        .map_err(|_| "Configuration already loaded".into())
}

/// Routes owned by the generator; a page with one of these slugs would overwrite them.
const RESERVED: &[&str] = &["articles", "topics", "vault-assets"];

/// Every `*.html` directly inside `pages/` becomes `/<file stem>/`, sorted by file name.
fn load_pages(dir: &std::path::Path) -> Result<Vec<Page>> {
    if !dir.try_exists()? {
        return Ok(Vec::new());
    }

    let valid = regex::Regex::new(r"^[a-z0-9]+(-[a-z0-9]+)*$")?;
    let mut pages = Vec::new();
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        if !entry.file_type()?.is_file() || path.extension().is_none_or(|ext| ext != "html") {
            continue;
        }
        let slug = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or_default();
        if slug.starts_with('.') {
            continue;
        }
        if !valid.is_match(slug) || RESERVED.contains(&slug) {
            return Err(format!(
                "Invalid page file name {}: use lowercase letters, digits and hyphens, not {}",
                path.display(),
                RESERVED.join("/")
            )
            .into());
        }
        let html = fs::read_to_string(&path)?;
        let document = scraper::Html::parse_fragment(&html);
        let title = crate::first_text(&document, "h1").unwrap_or_else(|| {
            slug.split('-')
                .map(|word| format!("{}{}", word[..1].to_ascii_uppercase(), &word[1..]))
                .collect::<Vec<_>>()
                .join(" ")
        });
        let description = crate::first_text(&document, "p").unwrap_or_else(|| title.clone());
        pages.push(Page {
            route: format!("/{slug}/"),
            title,
            description: crate::clip_excerpt(&description),
            html,
        });
    }
    pages.sort_by(|a, b| a.route.cmp(&b.route));
    Ok(pages)
}
