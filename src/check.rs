use percent_encoding::percent_decode_str;
use scraper::{Html, Selector};
use std::collections::{BTreeSet, HashMap, HashSet};
use std::{fs, path::Path};
use url::Url;

/// Inspect only the generated files. No external requests or private vault lookups.
pub fn run(root: &Path) -> Result<(), Box<dyn std::error::Error>> {
    let site = Url::parse(crate::site_url())?;
    let selector = Selector::parse("[id], a[href], img[src], script[src], link[href]")?;
    let mut files = HashMap::new();
    let mut links = BTreeSet::new();
    let mut errors = BTreeSet::new();
    let mut pages = 0;
    for entry in walkdir::WalkDir::new(root) {
        let entry = entry?;
        if !entry.file_type().is_file() {
            continue;
        }
        let path = format!(
            "/{}",
            entry
                .path()
                .strip_prefix(root)?
                .to_string_lossy()
                .replace('\\', "/")
        );
        let ids = files.entry(path.clone()).or_insert_with(HashSet::new);
        if !path.ends_with(".html") {
            continue;
        }
        pages += 1;
        let route = path
            .strip_suffix("/index.html")
            .map_or_else(|| path.clone(), |dir| format!("{dir}/"));
        let base = site.join(&route)?;
        let html = Html::parse_document(&fs::read_to_string(entry.path())?);
        for element in html.select(&selector) {
            if let Some(id) = element.attr("id") {
                ids.insert(id.to_owned());
            }
            let Some(raw) = element.attr("href").or_else(|| element.attr("src")) else {
                continue;
            };
            match base.join(raw) {
                Ok(url) if url.origin() == site.origin() => {
                    links.insert((route.clone(), url));
                }
                Ok(_) => (),
                Err(_) => {
                    errors.insert(format!("{route}: invalid URL {raw}"));
                }
            }
        }
    }
    for (source, url) in &links {
        let path = percent_decode_str(url.path()).decode_utf8_lossy();
        let index = format!("{}/index.html", path.trim_end_matches('/'));
        let Some(ids) = files.get(path.as_ref()).or_else(|| files.get(&index)) else {
            errors.insert(format!("{source}: missing target {url}"));
            continue;
        };
        if let Some(fragment) = url.fragment() {
            let id = percent_decode_str(fragment).decode_utf8_lossy();
            if !id.is_empty() && !id.eq_ignore_ascii_case("top") && !ids.contains(id.as_ref()) {
                errors.insert(format!("{source}: missing anchor {url}"));
            }
        }
    }
    if !errors.is_empty() {
        for error in &errors {
            eprintln!("{error}");
        }
        return Err(format!("{} link errors", errors.len()).into());
    }
    println!(
        "Checked {pages} HTML pages and {} internal links",
        links.len()
    );
    Ok(())
}
