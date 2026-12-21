use std::collections::{BTreeMap, BTreeSet};
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use serde::Serialize;
use sha2::{Digest, Sha256};
use unicode_normalization::UnicodeNormalization;

mod check;
mod config;
mod serve;
use config::{get as settings, text as tr};
mod deploy;
mod renderer;
mod vault;

fn site_url() -> &'static str {
    settings().site.url.trim_end_matches('/')
}
/// Inlined into every page so the stylesheet never blocks the first render.
const STYLES: &str = include_str!("../styles.css");

#[derive(Debug, Clone)]
struct Article {
    source_file: String,
    source_hash: String,
    route: String,
    slug: String,
    title: String,
    date: Option<String>,
    excerpt: String,
    excerpt_html: String,
    body_html: String,
    toc: String,
    blog_topic: Option<String>,
    blog_tags: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
struct ContentManifest {
    source: String,
    selector: String,
    articles: Vec<ContentArticleManifest>,
}

#[derive(Debug, Clone, Serialize)]
struct ContentArticleManifest {
    file: String,
    sha256: String,
    route: String,
}

#[derive(Debug, Clone)]
struct BuilderConfig {
    out_dir: PathBuf,
    manifest_path: PathBuf,
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("inkvyr: {error}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    const USAGE: &str =
        "inkvyr <init|check|build|serve|deploy>\n  inkvyr serve [--port PORT]  (default: 8000)";
    let mut args = env::args().skip(1);
    let command = args.next().unwrap_or_default();
    let mut port = 8000;
    if command == "serve" && args.len() == 2 && args.next().as_deref() == Some("--port") {
        port = args.next().ok_or(USAGE)?.parse::<u16>()?;
    }
    if args.len() != 0 {
        return Err(USAGE.into());
    }
    match command.as_str() {
        "init" => return config::init(),
        "check" | "build" | "serve" | "deploy" => (),
        "--version" | "-V" => {
            println!("inkvyr {}", env!("CARGO_PKG_VERSION"));
            return Ok(());
        }
        "" | "-h" | "--help" => {
            println!("{USAGE}");
            return Ok(());
        }
        _ => return Err(USAGE.into()),
    };
    config::load()?;
    let worker = if command == "deploy" {
        Some(deploy::worker()?)
    } else {
        None
    };
    let vault_dir = &settings().vault.path;
    let root = vault_dir
        .canonicalize()
        .map_err(|error| format!("Cannot open vault {}: {error}", vault_dir.display()))?;
    if !root.is_dir() {
        return Err(format!("Vault is not a directory: {}", root.display()).into());
    }
    let dir = build_root(&root);
    fs::create_dir_all(&dir)?;
    let lock = fs::File::create(dir.join("build.lock"))?;
    lock.try_lock()?;
    // Stage on the same filesystem so publishing the build never copies assets twice.
    let staging = tempfile::tempdir_in(&dir)?;
    let config = BuilderConfig {
        out_dir: staging.path().join("client"),
        manifest_path: staging.path().join("content-manifest.json"),
    };
    let articles = vault::load_articles(&root, &config.out_dir.join("vault-assets"))?;
    build_site(&config, &articles)?;
    if command == "check" {
        return check::run(&config.out_dir);
    }
    let output = dir.join("client");
    if output.exists() {
        fs::remove_dir_all(&output)?;
    }
    fs::rename(&config.out_dir, &output)?;
    fs::rename(&config.manifest_path, dir.join("content-manifest.json"))?;
    staging.close()?;
    println!("{} articles: {}", articles.len(), output.display());
    if command == "serve" {
        drop(lock);
        return serve::run(&output, port);
    }
    if let Some(worker) = worker {
        deploy::publish(worker, &root, &output, articles.len())?;
    }
    Ok(())
}

fn build_root(project: &Path) -> PathBuf {
    let project = project
        .canonicalize()
        .unwrap_or_else(|_| project.to_path_buf());
    let key = sha256_hex(project.to_string_lossy().as_bytes());
    env::temp_dir().join("inkvyr").join(&key[..12])
}

fn sort_articles(articles: &mut [Article]) {
    articles.sort_by(|a, b| {
        match (&a.date, &b.date) {
            (Some(a_date), Some(b_date)) => b_date.cmp(a_date),
            (Some(_), None) => std::cmp::Ordering::Less,
            (None, Some(_)) => std::cmp::Ordering::Greater,
            (None, None) => a.slug.cmp(&b.slug),
        }
        .then_with(|| a.title.cmp(&b.title))
    });
}

fn build_site(config: &BuilderConfig, articles: &[Article]) -> std::io::Result<()> {
    let tags = collect_blog_tags(articles)?;
    let grouped = tags.len() > 5;
    let topics = tr("Topics", "分類");
    let navigation = if grouped {
        render_navigation(&[BlogTag {
            name: topics.into(),
            route: "/topics/".into(),
        }])
    } else {
        render_navigation(&tags)
    };
    let mut sitemap = String::new();
    let mut write_page = |route: &str, html: String| {
        let path = config
            .out_dir
            .join(route.trim_start_matches('/'))
            .join("index.html");
        sitemap.push_str(&format!(
            "<url><loc>{}</loc></url>",
            escape_html(&page_url(route))
        ));
        write_output(&path, &html)
    };
    write_page("/", render_home(articles, &navigation))?;
    write_page("/articles/", render_archive(articles, &navigation))?;
    for page in &settings().pages {
        write_page(
            &page.route,
            render_page(
                &page.title,
                &page.description,
                &page.route,
                &page.html,
                None,
                &navigation,
            ),
        )?;
    }
    if grouped {
        let links = tags
            .iter()
            .map(|tag| {
                format!(
                    r#"<li><a href="{}">{}</a></li>"#,
                    tag.route,
                    escape_html(&tag.name)
                )
            })
            .collect::<String>();
        let body = format!("<h1>{topics}</h1><ul>{links}</ul>");
        write_page(
            "/topics/",
            render_page(topics, topics, "/topics/", &body, None, &navigation),
        )?;
    }
    for tag in &tags {
        write_page(&tag.route, render_tag_page(tag, articles, &navigation))?;
    }
    write_output(
        &config.out_dir.join("404.html"),
        &render_page(
            tr("Not found", "找不到頁面"),
            tr(
                "The requested page could not be found.",
                "找不到你要的頁面。",
            ),
            "/404.html",
            &format!(
                r#"<section class="intro"><div class="eyebrow">404</div><h1>{}</h1><p><a href="/articles/">{}</a></p></section>"#,
                tr("Page not found.", "找不到頁面"),
                tr("Browse the archive", "瀏覽所有文章")
            ),
            None,
            &navigation,
        ),
    )?;

    for article in articles {
        write_page(&article.route, render_post(article, &navigation))?;
    }

    if let Some(ad) = &settings().adsense {
        write_output(
            &config.out_dir.join("ads.txt"),
            &format!(
                "google.com, {}, DIRECT, f08c47fec0942fa0\n",
                ad.client.trim_start_matches("ca-")
            ),
        )?;
    }
    write_output(
        &config.out_dir.join("article.js"),
        include_str!("../public/article.js"),
    )?;
    write_output(&config.out_dir.join("feed.xml"), &render_feed(articles))?;
    write_output(
        &config.out_dir.join("llms.txt"),
        &render_llms(articles, &tags),
    )?;
    write_output(
        &config.out_dir.join("robots.txt"),
        &format!(
            "User-agent: *\nAllow: /\nSitemap: {}/sitemap.xml\n",
            site_url(),
        ),
    )?;
    write_output(
        &config.out_dir.join("sitemap.xml"),
        &format!(
            r#"<?xml version="1.0" encoding="UTF-8"?><urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">{sitemap}</urlset>"#
        ),
    )?;
    fs::write(
        config.out_dir.join("favicon.svg"),
        settings()
            .favicon
            .as_deref()
            .unwrap_or(include_str!("../public/favicon.svg")),
    )?;

    let manifest_articles = articles
        .iter()
        .map(|article| ContentArticleManifest {
            file: article.source_file.clone(),
            sha256: article.source_hash.clone(),
            route: article.route.clone(),
        })
        .collect::<Vec<_>>();

    let manifest = ContentManifest {
        source: "../raw".to_string(),
        selector: "blog: true anywhere in the vault".to_string(),
        articles: manifest_articles,
    };

    let manifest_json =
        serde_json::to_string_pretty(&manifest).unwrap_or_else(|_| "{}".to_string());
    write_output(&config.manifest_path, &(manifest_json + "\n"))?;

    Ok(())
}

fn render_feed(articles: &[Article]) -> String {
    let items = articles
        .iter()
        .take(20)
        .map(|article| {
            let url = page_url(&article.route);
            let pub_date = article.date.as_deref().and_then(|date| {
                chrono::NaiveDate::parse_from_str(date, "%Y-%m-%d")
                    .ok()
                    .map(|value| value.format("%a, %d %b %Y 00:00:00 +0000").to_string())
            });
            rss::ItemBuilder::default()
                .title(Some(article.title.clone()))
                .link(Some(url.clone()))
                .guid(Some(
                    rss::GuidBuilder::default()
                        .value(url)
                        .permalink(true)
                        .build(),
                ))
                .pub_date(pub_date)
                .description(Some(article.excerpt.clone()))
                .build()
        })
        .collect::<Vec<_>>();
    rss::ChannelBuilder::default()
        .language(Some(tr("en", "zh-TW").to_owned()))
        .title(settings().site.title.as_str())
        .link(site_url())
        .description(settings().site.description.as_str())
        .items(items)
        .build()
        .to_string()
}

fn render_llms(articles: &[Article], tags: &[BlogTag]) -> String {
    let mut text = format!("# {}\n\n", settings().site.title);
    if !settings().site.description.is_empty() {
        text.push_str(&format!("> {}\n\n", settings().site.description));
    }
    let notes = settings().llms.notes.trim();
    if !notes.is_empty() {
        text.push_str(notes);
        text.push_str("\n\n");
    }
    text.push_str(tr("## Pages\n\n", "## 網站入口\n\n"));
    text.push_str(&llms_link(tr("Archive", "文章總覽"), "/articles/"));
    for page in &settings().pages {
        text.push_str(&llms_link(&page.title, &page.route));
    }
    if !tags.is_empty() {
        text.push_str(tr("\n## Topics\n\n", "\n## 分類\n\n"));
        for tag in tags {
            text.push_str(&llms_link(&tag.name, &tag.route));
        }
    }
    if !articles.is_empty() {
        text.push_str(tr("\n## Recent posts\n\n", "\n## 近期文章\n\n"));
        for article in articles.iter().take(10) {
            text.push_str(&llms_link(&article.title, &article.route));
        }
    }
    text
}

fn llms_link(title: &str, route: &str) -> String {
    let title = title
        .replace('\\', "\\\\")
        .replace('[', "\\[")
        .replace(']', "\\]")
        .replace(['\r', '\n'], " ");
    format!("- [{title}](<{}>)\n", page_url(route))
}

fn render_home(articles: &[Article], navigation: &str) -> String {
    let list = render_post_list(articles, false);
    let mut body = String::new();
    body.push_str("<section>");
    body.push_str(&format!(
        r#"<div class="section-heading"><h2>{}</h2><a href="/articles/">{}</a></div>"#,
        tr("Recent posts", "近期文章"),
        tr("All posts", "所有文章")
    ));
    body.push_str(&list);
    body.push_str("</section>");
    render_page(
        &settings().site.title,
        &settings().site.description,
        "/",
        &body,
        None,
        navigation,
    )
}

fn render_archive(articles: &[Article], navigation: &str) -> String {
    let list = render_post_list(articles, true);
    render_page(
        tr("Archive", "文章總覽"),
        tr("All published posts.", "所有已發布的文章。"),
        "/articles/",
        &list,
        None,
        navigation,
    )
}

#[derive(Debug)]
struct BlogTag {
    name: String,
    route: String,
}

fn collect_blog_tags(articles: &[Article]) -> std::io::Result<Vec<BlogTag>> {
    let names = articles
        .iter()
        .flat_map(|article| article.blog_tags.iter())
        .collect::<BTreeSet<_>>();
    let mut routes = BTreeSet::new();
    let mut tags = Vec::new();
    for name in names {
        let slug = slug_for(name);
        if slug.is_empty() || !routes.insert(slug.clone()) {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                format!("blog_tag has an empty or conflicting URL slug: {name}"),
            ));
        }
        tags.push(BlogTag {
            name: name.clone(),
            route: format!("/topics/{slug}/"),
        });
    }
    Ok(tags)
}

/// Custom pages first (by file name), then discovered tags.
fn render_navigation(tags: &[BlogTag]) -> String {
    let pages = settings()
        .pages
        .iter()
        .map(|page| (&page.route, &page.title));
    let tags = tags.iter().map(|tag| (&tag.route, &tag.name));
    pages
        .chain(tags)
        .map(|(route, name)| format!("<a href=\"{route}\">{}</a>", escape_html(name)))
        .collect::<Vec<_>>()
        .join("\n        ")
}

fn render_tag_page(tag: &BlogTag, articles: &[Article], navigation: &str) -> String {
    let mut groups = BTreeMap::<String, Vec<Article>>::new();
    for article in articles
        .iter()
        .filter(|article| article.blog_tags.contains(&tag.name))
    {
        groups
            .entry(article.blog_topic.clone().unwrap_or_default())
            .or_default()
            .push(article.clone());
    }
    let mut body = format!(
        "<section class=\"intro\"><h1>{}</h1></section>",
        escape_html(&tag.name)
    );
    for (topic, posts) in groups {
        let heading = if topic.is_empty() {
            tr("General", "一般文章")
        } else {
            &topic
        };
        body.push_str(&format!(
            "<section><h2>{}</h2>{}</section>",
            escape_html(heading),
            render_post_list(&posts, true)
        ));
    }
    render_page(
        &tag.name,
        &format!("{}{}", tag.name, tr(" articles.", "相關文章。")),
        &tag.route,
        &body,
        None,
        navigation,
    )
}

fn render_toc(document: &scraper::Html) -> String {
    let selector = scraper::Selector::parse("h2[id], h3[id]").expect("static selector");
    let mut items = String::new();
    let mut count = 0;
    for heading in document.select(&selector) {
        let id = heading.attr("id").unwrap_or_default();
        let title = heading.text().collect::<String>();
        if id.is_empty() || title.trim().is_empty() {
            continue;
        }
        items.push_str(&format!(
            r##"<li class="toc-{}"><a href="#{}">{}</a></li>"##,
            heading.value().name(),
            escape_html(id),
            escape_html(title.trim())
        ));
        count += 1;
    }
    if count < 3 {
        return String::new();
    }
    let label = tr("Table of contents", "文章目錄");
    format!(
        r#"<details class="toc" open><summary>{label}</summary><nav aria-label="{label}"><ul>{items}</ul></nav></details>"#
    )
}

fn render_post(article: &Article, navigation: &str) -> String {
    let back = tr("Back to the archive", "返回文章總覽");
    let body = format!(
        r#"<article class="post">
    <header class="post-header">
      {}
      <h1>{}</h1>
    </header>
    {}
    <div class="prose">{}</div>
    <footer class="post-footer"><a href="/articles/">{back}</a></footer>{}
  </article>
  <script defer src="/article.js"></script>"#,
        post_meta(article),
        escape_html(&article.title),
        article.toc,
        article.body_html,
        settings().adsense.as_ref().map(|ad| format!(r#"<div class="site-ad">
<script async src="https://pagead2.googlesyndication.com/pagead/js/adsbygoogle.js?client={0}" crossorigin="anonymous"></script>
<ins class="adsbygoogle" style="display:block" data-ad-client="{0}" data-ad-slot="{1}" data-ad-format="auto" data-full-width-responsive="true"></ins>
<script>(adsbygoogle = window.adsbygoogle || []).push({{}});</script></div>"#, ad.client, ad.slot)).unwrap_or_default()
    );
    render_page(
        &article.title,
        &article.excerpt,
        &article.route,
        &body,
        Some(article),
        navigation,
    )
}

fn render_post_list(articles: &[Article], compact: bool) -> String {
    let class_name = if compact {
        "post-list compact"
    } else {
        "post-list tex2jax_ignore"
    };
    let mut out = String::new();
    out.push_str(r#"<ol class=""#);
    out.push_str(class_name);
    out.push_str(r#"">"#);
    for article in articles {
        out.push_str(r#"<li class="post-item">"#);
        out.push_str(&post_meta(article));
        out.push_str(&format!(
            r#"<h2><a href="{}">{}</a></h2>"#,
            article.route,
            escape_html(&article.title)
        ));
        if !compact {
            out.push_str(&format!("<p>{}</p>", article.excerpt_html));
        }
        out.push_str("</li>");
    }
    out.push_str("</ol>");
    out
}

fn post_meta(article: &Article) -> String {
    let date = match &article.date {
        Some(value) => format!(r#"<time datetime="{}">{}</time>"#, value, value),
        None => tr("Undated", "無日期").to_string(),
    };
    format!("<div class=\"post-meta\">{date}</div>")
}

fn json_ld(pathname: &str, article: Option<&Article>) -> String {
    use serde_json::json;

    let site = &settings().site;
    let mut data = if let Some(post) = article {
        let mut data = json!({
            "@type": "BlogPosting",
            "headline": post.title,
            "description": post.excerpt,
            "mainEntityOfPage": page_url(pathname),
            "isPartOf": {"@id": page_url("/#website")},
        });
        if let Some(date) = &post.date {
            data["datePublished"] = json!(date);
        }
        data
    } else if pathname == "/" {
        json!({
            "@type": "WebSite",
            "@id": page_url("/#website"),
            "name": site.title,
            "description": site.description,
        })
    } else {
        return String::new();
    };
    data["@context"] = json!("https://schema.org");
    data["url"] = json!(page_url(pathname));
    data["inLanguage"] = json!(tr("en", "zh-TW"));
    if !site.author.trim().is_empty() {
        let mut author =
            json!({"@type": "Person", "@id": page_url("/#author"), "name": site.author});
        let link = settings().social.linktree.trim();
        if !link.is_empty() {
            author["url"] = json!(link);
            author["sameAs"] = json!([link]);
        }
        data["author"] = author;
    }
    // Prevent user content containing </script> from closing the HTML element.
    let json = data.to_string().replace('<', "\\u003c");
    format!(r#"<script type="application/ld+json">{json}</script>"#)
}

fn render_page(
    title: &str,
    description: &str,
    pathname: &str,
    body: &str,
    article: Option<&Article>,
    navigation: &str,
) -> String {
    let page_type = if article.is_some() {
        "article"
    } else {
        "website"
    };
    let structured_data = json_ld(pathname, article);
    let site = &settings().site;
    let analytics = site
        .ga_id
        .as_ref()
        .map(|id| {
            format!(
                r#"<script async src="https://www.googletagmanager.com/gtag/js?id={id}"></script>
    <script>
      window.dataLayer = window.dataLayer || [];
      function gtag() {{ window.dataLayer.push(arguments); }}
      gtag('js', new Date());
      gtag('config', '{id}');
    </script>"#
            )
        })
        .unwrap_or_default();
    let name = escape_html(&site.title);
    let tagline = escape_html(&site.description);
    let author = escape_html(&site.author);
    let styles = settings().styles.as_deref().unwrap_or_default();
    let language = tr("en", "zh-TW");
    let nav_label = tr("Primary navigation", "主選單");
    let home = tr("Home", "首頁");
    let archive = tr("Archive", "文章總覽");
    let link = &settings().social.linktree;
    let social = if link.is_empty() {
        String::new()
    } else {
        format!(
            r#"<a href="{}" target="_blank" rel="noopener noreferrer">Linktree</a>"#,
            escape_html(link)
        )
    };
    let page_title = if title == site.title {
        title.to_string()
    } else {
        format!("{title} | {}", site.title)
    };
    let math_markup = if body.contains("class=\"math-tex")
        || (article.is_some() && body.contains('$'))
    {
        r#"<script>
      window.MathJax = {
        tex: {
          inlineMath: [['$', '$'], ['\\(', '\\)']],
          displayMath: [['$$', '$$'], ['\\[', '\\]']]
        }
      };
    </script>
    <script id="MathJax-script" async src="https://cdn.jsdelivr.net/npm/mathjax@3.2.2/es5/tex-chtml.js"></script>
    <script>
      window.addEventListener('load', () => {
        const prose = document.querySelector('.prose, .post-list');
        if (!prose) return;

        let pending = false;
        const markOverflow = () => {
          pending = false;
          prose.querySelectorAll('.math-tex').forEach((math) => {
            const formula = math.querySelector('mjx-math');
            if (!formula) return;
            const block = math.closest('p, li, h2, h3, h4, h5, h6, blockquote, .prose');
            math.classList.toggle(
              'has-overflow',
              !math.closest('table') && formula.getBoundingClientRect().width > block.clientWidth + 12
            );
          });
        };
        const scheduleCheck = () => {
          if (pending) return;
          pending = true;
          requestAnimationFrame(markOverflow);
        };

        new MutationObserver(scheduleCheck).observe(prose, { childList: true, subtree: true });
        window.addEventListener('resize', scheduleCheck);
        document.fonts.ready.then(scheduleCheck);
        scheduleCheck();
      });
    </script>"#
    } else {
        ""
    };
    let mermaid_markup = if page_type == "article" && body.contains("<pre lang=\"mermaid\">") {
        r#"<script type="module">
      const en = document.documentElement.lang === 'en';
      const diagrams = document.querySelectorAll('.prose pre[lang="mermaid"]');
      const clamp = (value, min, max) => Math.min(max, Math.max(min, value));
      const naturalSize = (svg) => {
        const box = svg.viewBox?.baseVal;
        const rect = svg.getBoundingClientRect();
        return { width: box?.width || rect.width || 1, height: box?.height || rect.height || 1 };
      };

      function setupInline(diagram) {
        const viewport = diagram.querySelector('.mermaid-viewport');
        const svg = viewport.querySelector('svg');
        const zoomIn = diagram.querySelector('[data-action="in"]');
        const zoomOut = diagram.querySelector('[data-action="out"]');
        const size = naturalSize(svg);
        svg.removeAttribute('width');
        svg.removeAttribute('height');
        svg.style.maxWidth = 'none';
        let level = 1;
        // Like GitHub: fill the article width, let the frame follow the diagram's shape up to a
        // height cap, then lock that frame so zooming scrolls inside it instead of growing it.
        let frameWidth = 0;
        const apply = (next) => {
          const centreX = (viewport.scrollLeft + viewport.clientWidth / 2) / viewport.scrollWidth;
          const centreY = (viewport.scrollTop + viewport.clientHeight / 2) / viewport.scrollHeight;
          level = clamp(next, 1, 4);
          const style = getComputedStyle(viewport);
          const padX = parseFloat(style.paddingLeft) + parseFloat(style.paddingRight);
          const padY = parseFloat(style.paddingTop) + parseFloat(style.paddingBottom);
          const innerWidth = viewport.offsetWidth - padX;
          const maxHeight = Math.min(640, window.innerHeight * 0.75) - padY;
          const fit = Math.min(1, innerWidth / size.width, maxHeight / size.height);
          if (viewport.offsetWidth !== frameWidth) {
            frameWidth = viewport.offsetWidth;
            viewport.style.height = `${Math.ceil(size.height * fit + padY)}px`;
          }
          svg.style.width = `${size.width * fit * level}px`;
          svg.style.height = `${size.height * fit * level}px`;
          viewport.scrollLeft = centreX * viewport.scrollWidth - viewport.clientWidth / 2;
          viewport.scrollTop = centreY * viewport.scrollHeight - viewport.clientHeight / 2;
          zoomIn.disabled = level >= 4;
          zoomOut.disabled = level <= 1;
        };
        new ResizeObserver(() => apply(level)).observe(viewport);
        zoomIn.addEventListener('click', () => apply(level * 1.25));
        zoomOut.addEventListener('click', () => apply(level / 1.25));
        diagram.querySelector('[data-action="full"]').addEventListener('click', () => openFullscreen(svg));
        apply(1);
      }

      let lightbox;
      function openFullscreen(source) {
        if (!lightbox) {
          lightbox = document.createElement('dialog');
          lightbox.className = 'mermaid-lightbox';
          lightbox.innerHTML = `<div class="mermaid-stage"></div>
            <div class="mermaid-toolbar mermaid-lightbox-toolbar">
              <button type="button" data-action="in" aria-label="${en ? 'Zoom in' : '放大'}">＋</button>
              <button type="button" data-action="fit">${en ? 'Reset' : '重設'}</button>
              <button type="button" data-action="out" aria-label="${en ? 'Zoom out' : '縮小'}">−</button>
              <button type="button" data-action="close" aria-label="${en ? 'Close' : '關閉'}">✕</button>
            </div>`;
          document.body.append(lightbox);
          setupLightbox(lightbox);
        }
        const clone = source.cloneNode(true);
        clone.removeAttribute('width');
        clone.removeAttribute('height');
        lightbox.querySelector('.mermaid-stage').replaceChildren(clone);
        document.documentElement.style.overflow = 'hidden';
        lightbox.showModal();
        lightbox.fit();
      }

      function setupLightbox(dialog) {
        const stage = dialog.querySelector('.mermaid-stage');
        const pointers = new Map();
        let view = { x: 0, y: 0, scale: 1, fit: 1, fitted: true };
        let size = { width: 1, height: 1 };
        const render = () => {
          const svg = stage.querySelector('svg');
          if (!svg) return;
          // Keep the stage centre over the diagram so it can never be dragged away.
          const w = size.width * view.scale;
          const h = size.height * view.scale;
          view.x = clamp(view.x, stage.clientWidth / 2 - w, stage.clientWidth / 2);
          view.y = clamp(view.y, stage.clientHeight / 2 - h, stage.clientHeight / 2);
          svg.style.transform = `translate(${view.x}px, ${view.y}px) scale(${view.scale})`;
        };
        const zoomAt = (factor, px, py) => {
          const next = clamp(view.scale * factor, view.fit / 2, Math.max(4, view.fit * 8));
          view.x = px - (px - view.x) * (next / view.scale);
          view.y = py - (py - view.y) * (next / view.scale);
          view.scale = next;
          view.fitted = false;
          render();
        };
        const local = (event) => {
          const rect = stage.getBoundingClientRect();
          return [event.clientX - rect.left, event.clientY - rect.top];
        };
        dialog.fit = () => {
          const svg = stage.querySelector('svg');
          if (!svg) return;
          size = naturalSize(svg);
          Object.assign(svg.style, { width: `${size.width}px`, height: `${size.height}px` });
          const fit = 0.95 * Math.min(stage.clientWidth / size.width, stage.clientHeight / size.height);
          view = {
            scale: fit,
            fit,
            fitted: true,
            x: (stage.clientWidth - size.width * fit) / 2,
            y: (stage.clientHeight - size.height * fit) / 2,
          };
          render();
        };

        dialog.querySelector('.mermaid-lightbox-toolbar').addEventListener('click', (event) => {
          const action = event.target.closest('button')?.dataset.action;
          if (action === 'close') dialog.close();
          if (action === 'fit') dialog.fit();
          if (action === 'in') zoomAt(1.25, stage.clientWidth / 2, stage.clientHeight / 2);
          if (action === 'out') zoomAt(1 / 1.25, stage.clientWidth / 2, stage.clientHeight / 2);
        });
        dialog.addEventListener('close', () => {
          stage.replaceChildren();
          pointers.clear();
          document.documentElement.style.overflow = '';
        });
        window.addEventListener('resize', () => { if (dialog.open && view.fitted) dialog.fit(); });

        // Trackpad two-finger scroll and mouse wheel pan; pinch (reported as ctrl+wheel) zooms.
        stage.addEventListener('wheel', (event) => {
          event.preventDefault();
          const unit = event.deltaMode === 1 ? 16 : 1;
          if (event.ctrlKey) {
            // Trackpad pinch sends small deltas; a mouse wheel notch sends ~100, so cap each step.
            zoomAt(Math.exp(-clamp(event.deltaY * unit, -30, 30) * 0.01), ...local(event));
          } else {
            view.x -= event.deltaX * unit;
            view.y -= event.deltaY * unit;
            render();
          }
        }, { passive: false });
        // Safari reports trackpad pinch as gesture events instead of ctrl+wheel.
        let gestureScale = 1;
        stage.addEventListener('gesturestart', (event) => { event.preventDefault(); gestureScale = 1; });
        stage.addEventListener('gesturechange', (event) => {
          event.preventDefault();
          zoomAt(event.scale / gestureScale, ...local(event));
          gestureScale = event.scale;
        });
        stage.addEventListener('dblclick', (event) => {
          if (view.fitted) zoomAt(2, ...local(event));
          else dialog.fit();
        });

        // One pointer drags; two pointers pinch around their midpoint.
        stage.addEventListener('pointerdown', (event) => {
          stage.setPointerCapture(event.pointerId);
          pointers.set(event.pointerId, local(event));
        });
        stage.addEventListener('pointermove', (event) => {
          const previous = pointers.get(event.pointerId);
          if (!previous) return;
          const current = local(event);
          if (pointers.size === 1) {
            view.x += current[0] - previous[0];
            view.y += current[1] - previous[1];
            render();
          } else if (pointers.size === 2) {
            const [other] = [...pointers].filter(([id]) => id !== event.pointerId).map(([, point]) => point);
            const before = Math.hypot(previous[0] - other[0], previous[1] - other[1]);
            const after = Math.hypot(current[0] - other[0], current[1] - other[1]);
            view.x += (current[0] - previous[0]) / 2;
            view.y += (current[1] - previous[1]) / 2;
            if (before > 0) zoomAt(after / before, (current[0] + other[0]) / 2, (current[1] + other[1]) / 2);
          }
          pointers.set(event.pointerId, current);
        });
        for (const type of ['pointerup', 'pointercancel']) {
          stage.addEventListener(type, (event) => pointers.delete(event.pointerId));
        }
      }

      try {
        const { default: mermaid } = await import('https://cdn.jsdelivr.net/npm/mermaid@12.0.0/dist/mermaid.esm.min.mjs');
        mermaid.initialize({ startOnLoad: false, securityLevel: 'strict', theme: 'neutral' });
        await document.fonts.ready;
        for (const [index, source] of diagrams.entries()) {
          try {
            const { svg } = await mermaid.render(`mermaid-diagram-${index}`, source.textContent);
            const diagram = document.createElement('figure');
            diagram.className = 'mermaid-diagram';
            diagram.innerHTML = `<div class="mermaid-toolbar" role="toolbar" aria-label="${en ? 'Diagram viewer' : '圖表檢視'}">
                <button type="button" data-action="in" aria-label="${en ? 'Zoom in' : '放大'}">＋</button>
                <button type="button" data-action="full">⛶ ${en ? 'Fullscreen' : '全螢幕'}</button>
                <button type="button" data-action="out" aria-label="${en ? 'Zoom out' : '縮小'}">−</button>
              </div><div class="mermaid-viewport">${svg}</div>`;
            source.replaceWith(diagram);
            setupInline(diagram);
          } catch (error) {
            console.error('Mermaid diagram rendering failed', error);
          }
        }
      } catch (error) {
        console.error('Mermaid could not load; keeping diagram source visible', error);
      }
    </script>"#
    } else {
        ""
    };
    format!(
        r##"<!doctype html>
<html lang="{language}">
  <head>
    <meta charset="utf-8">
    <meta name="viewport" content="width=device-width, initial-scale=1">
    <title>{}</title>
    <meta name="description" content="{}">
    <meta name="author" content="{author}">
    <link rel="canonical" href="{}">
    <link rel="describedby" href="/llms.txt">
    <link rel="alternate" type="application/rss+xml" title="{name} RSS" href="{}/feed.xml">
    <link rel="icon" href="/favicon.svg" type="image/svg+xml">
    <meta name="color-scheme" content="light">
    <meta name="theme-color" content="#ffffff">
    <style>{STYLES}
{styles}</style>
    <meta property="og:type" content="{}">
    <meta property="og:title" content="{}">
    <meta property="og:description" content="{}">
    <meta property="og:url" content="{}">
    {structured_data}
    {}
    {analytics}
  </head>
  <body>
    <header class="site-header">
      <a class="site-title" href="/">{name}</a>
      <p class="site-description">{tagline}</p>
      <nav class="site-nav" aria-label="{nav_label}">
        <a href="/">{home}</a>
        <a href="/articles/">{archive}</a>
        {navigation}
        {social}
        <a href="/feed.xml">RSS</a>
    </nav>
  </header>
    <main class="site-main">{}</main>
    <footer class="site-footer">{name}</footer>
    {}
  </body>
</html>
"##,
        escape_html(&page_title),
        escape_html(description),
        page_url(pathname),
        site_url(),
        page_type,
        escape_html(title),
        escape_html(description),
        page_url(pathname),
        math_markup,
        body,
        mermaid_markup
    )
}

fn page_url(pathname: &str) -> String {
    format!("{}/{}", site_url(), pathname.trim_start_matches('/'))
}

fn slug_for(name: &str) -> String {
    let normalized = name.nfkc().collect::<String>().to_lowercase();
    let mut slug = String::new();
    let mut last_was_dash = false;
    for ch in normalized.chars() {
        if ch.is_ascii_alphanumeric() || ch.is_alphabetic() || ch.is_numeric() {
            slug.push(ch);
            last_was_dash = false;
        } else {
            if !slug.is_empty() && !last_was_dash {
                slug.push('-');
                last_was_dash = true;
            }
        }
    }
    slug = slug.trim_matches('-').to_string();
    slug
}

fn first_text(document: &scraper::Html, selector: &str) -> Option<String> {
    let selector = scraper::Selector::parse(selector).expect("static selector");
    document
        .select(&selector)
        .map(|element| {
            element
                .text()
                .collect::<String>()
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
        })
        .find(|text| !text.is_empty())
}

fn clip_excerpt(input: &str) -> String {
    let mut chars = input.chars();
    let maybe = chars.by_ref().take(187).collect::<String>();
    if input.chars().count() > 190 {
        format!("{maybe}...")
    } else {
        input.to_string()
    }
}

fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

fn write_output(path: &Path, content: &str) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(path, content)
}

fn escape_html(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('\"', "&quot;")
        .replace('\'', "&#39;")
}
