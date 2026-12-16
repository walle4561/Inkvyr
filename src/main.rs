use std::collections::{BTreeMap, BTreeSet};
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use serde::Serialize;
use sha2::{Digest, Sha256};
use unicode_normalization::UnicodeNormalization;

mod config;
use config::get as settings;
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
    body_html: String,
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
    vault_assets_dir: PathBuf,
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
    const USAGE: &str = "inkvyr <init|build|deploy>";
    let mut args = env::args().skip(1);
    if args.len() > 1 {
        return Err(USAGE.into());
    }
    let deploy = match args.next().as_deref() {
        Some("init") => return config::init(),
        Some("build") => false,
        Some("deploy") => true,
        Some("--version" | "-V") => {
            println!("inkvyr {}", env!("CARGO_PKG_VERSION"));
            return Ok(());
        }
        None | Some("-h" | "--help") => {
            println!("{USAGE}");
            return Ok(());
        }
        _ => return Err(USAGE.into()),
    };
    config::load()?;
    let worker = if deploy {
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
    let config = BuilderConfig {
        vault_assets_dir: dir.join("vault-assets"),
        out_dir: dir.join("client"),
        manifest_path: dir.join("content-manifest.json"),
    };
    if config.vault_assets_dir.exists() {
        fs::remove_dir_all(&config.vault_assets_dir)?;
    }
    let articles = vault::load_articles(&root, &config.vault_assets_dir)?;
    build_site(&config, &articles)?;
    println!("{} articles: {}", articles.len(), config.out_dir.display());
    if let Some(worker) = worker {
        deploy::publish(worker, &root, &config.out_dir, articles.len())?;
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
    let navigation = render_tag_navigation(&tags);
    if config.out_dir.exists() {
        fs::remove_dir_all(&config.out_dir)?;
    }
    fs::create_dir_all(&config.out_dir)?;

    write_output(
        &config.out_dir.join("index.html"),
        &render_home(articles, &navigation),
    )?;
    write_output(
        &config.out_dir.join("articles/index.html"),
        &render_archive(articles, &navigation),
    )?;
    write_output(
        &config.out_dir.join("publications/index.html"),
        &render_publications(&navigation),
    )?;
    for tag in &tags {
        write_output(
            &config
                .out_dir
                .join(tag.route.trim_start_matches('/'))
                .join("index.html"),
            &render_tag_page(tag, articles, &navigation),
        )?;
    }
    write_output(
        &config.out_dir.join("404.html"),
        &render_page(
            "Not found",
            "The requested page could not be found.",
            "/404.html",
            r#"<section class="intro"><div class="eyebrow">404</div><h1>Page not found.</h1><p><a href="/articles/">Browse the archive</a></p></section>"#,
            "website",
            &navigation,
        ),
    )?;

    for article in articles {
        let article_page = render_post(article, &navigation);
        write_output(
            &config
                .out_dir
                .join(format!("articles/posts/{}/index.html", article.slug)),
            &article_page,
        )?;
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
        &render_sitemap(articles),
    )?;
    fs::write(
        config.out_dir.join("favicon.svg"),
        settings()
            .favicon
            .as_deref()
            .unwrap_or(include_str!("../public/favicon.svg")),
    )?;
    if config.vault_assets_dir.exists() {
        copy_tree(
            &config.vault_assets_dir,
            &config.out_dir.join("vault-assets"),
        )?;
    }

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

fn copy_tree(source: &Path, destination: &Path) -> std::io::Result<()> {
    fs::create_dir_all(destination)?;
    for entry in fs::read_dir(source)? {
        let entry = entry?;
        let path = entry.path();
        let target = destination.join(entry.file_name());
        if path.is_dir() {
            copy_tree(&path, &target)?;
        } else if path.is_file() {
            fs::copy(path, target)?;
        }
    }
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
        .title(settings().site.title.as_str())
        .link(site_url())
        .description(settings().site.description.as_str())
        .items(items)
        .build()
        .to_string()
}

fn render_llms(articles: &[Article], tags: &[BlogTag]) -> String {
    let mut text = format!(
        "# {}\n\n\
> {}\n\n\
內容以繁體中文為主，包含英文術語與程式碼。這些是學習筆記與實作紀錄；涉及指令、套件或部署設定時，請對照文章日期、版本與文中引用的原始來源。論文狀態以 Publications 頁的標示為準。\n\n\
以下連結指向公開 HTML 頁面。\n\n\
## 網站入口\n\n", settings().site.title, settings().site.description,
    );
    text.push_str(&llms_link("文章總覽", "/articles/"));
    text.push_str(&llms_link("Publications：論文與投稿狀態", "/publications/"));
    if !tags.is_empty() {
        text.push_str("\n## 分類\n\n");
        for tag in tags {
            text.push_str(&llms_link(&tag.name, &tag.route));
        }
    }
    if !articles.is_empty() {
        text.push_str("\n## 近期文章\n\n");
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

fn render_sitemap(articles: &[Article]) -> String {
    let mut urls = vec![
        "/".to_string(),
        "/articles/".to_string(),
        "/publications/".to_string(),
    ];
    // The same validated metadata generates pages, navigation, and sitemap entries.
    urls.extend(
        collect_blog_tags(articles)
            .expect("validated blog tags")
            .into_iter()
            .map(|tag| tag.route),
    );
    urls.extend(articles.iter().map(|a| a.route.clone()));
    let entries = urls
        .into_iter()
        .map(|pathname| format!("<url><loc>{}</loc></url>", page_url(&pathname)))
        .collect::<String>();
    format!(
        "{}<urlset xmlns=\"http://www.sitemaps.org/schemas/sitemap/0.9\">{}</urlset>",
        r#"<?xml version="1.0" encoding="UTF-8"?>"#, entries
    )
}

fn render_home(articles: &[Article], navigation: &str) -> String {
    let list = render_post_list(articles, false);
    let mut body = String::new();
    body.push_str("<section>");
    body.push_str(r#"<div class="section-heading"><h2>Recent posts</h2><a href="/articles/">All posts</a></div>"#);
    body.push_str(&list);
    body.push_str("</section>");
    render_page(
        &settings().site.title,
        &settings().site.description,
        "/",
        &body,
        "website",
        navigation,
    )
}

fn render_publications(navigation: &str) -> String {
    render_page(
        "Publications",
        "Journal and conference papers.",
        "/publications/",
        settings()
            .publications
            .as_deref()
            .unwrap_or(include_str!("../publications.html")),
        "website",
        navigation,
    )
}

fn render_archive(articles: &[Article], navigation: &str) -> String {
    let list = render_post_list(articles, true);
    render_page(
        "Archive",
        "All published posts.",
        "/articles/",
        &list,
        "website",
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

fn render_tag_navigation(tags: &[BlogTag]) -> String {
    tags.iter()
        .map(|tag| format!("<a href=\"{}\">{}</a>", tag.route, escape_html(&tag.name)))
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
            "一般文章"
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
        &format!("{} articles.", tag.name),
        &tag.route,
        &body,
        "website",
        navigation,
    )
}

fn render_post(article: &Article, navigation: &str) -> String {
    let deck = format!(
        r#"<p class="post-deck">{}</p>"#,
        escape_html(&article.excerpt)
    );
    let body = format!(
        r#"<article class="post" lang="zh-Hant">
    <header class="post-header">
      {}
      <h1>{}</h1>
      {}
    </header>
    <div class="prose">{}</div>
    <footer class="post-footer"><a href="/articles/">Back to the archive</a></footer>{}
  </article>"#,
        post_meta(article),
        escape_html(&article.title),
        deck,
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
        "article",
        navigation,
    )
}

fn render_post_list(articles: &[Article], compact: bool) -> String {
    let class_name = if compact {
        "post-list compact"
    } else {
        "post-list"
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
            out.push_str(&format!(r#"<p>{}</p>"#, escape_html(&article.excerpt)));
        }
        out.push_str("</li>");
    }
    out.push_str("</ol>");
    out
}

fn post_meta(article: &Article) -> String {
    let date = match &article.date {
        Some(value) => format!(r#"<time datetime="{}">{}</time>"#, value, value),
        None => "<span>Undated</span>".to_string(),
    };
    format!("<div class=\"post-meta\">{date} · Post</div>")
}

fn render_page(
    title: &str,
    description: &str,
    pathname: &str,
    body: &str,
    page_type: &str,
    navigation: &str,
) -> String {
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
    let styles = settings().styles.as_deref().unwrap_or(STYLES);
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
    let math_markup = if page_type == "article" && (body.contains("math-tex") || body.contains('$'))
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
        const prose = document.querySelector('.prose');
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
              <button type="button" data-action="in" aria-label="放大">＋</button>
              <button type="button" data-action="fit">重設</button>
              <button type="button" data-action="out" aria-label="縮小">−</button>
              <button type="button" data-action="close" aria-label="關閉">✕</button>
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
            diagram.innerHTML = `<div class="mermaid-toolbar" role="toolbar" aria-label="圖表檢視">
                <button type="button" data-action="in" aria-label="放大">＋</button>
                <button type="button" data-action="full">⛶ 全螢幕</button>
                <button type="button" data-action="out" aria-label="縮小">−</button>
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
<html lang="en">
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
    <style>{styles}</style>
    <meta property="og:type" content="{}">
    <meta property="og:title" content="{}">
    <meta property="og:description" content="{}">
    <meta property="og:url" content="{}">
    {}
    {analytics}
  </head>
  <body>
    <header class="site-header">
      <a class="site-title" href="/">{name}</a>
      <p class="site-description">{tagline}</p>
      <nav class="site-nav" aria-label="Primary navigation">
        <a href="/">Home</a>
        <a href="/articles/">Archive</a>
        <a href="/publications/">Publications</a>
        {navigation}
        {social}
        <a href="/feed.xml">RSS</a>
    </nav>
  </header>
    <main class="site-main">{}</main>
    <footer class="site-footer">{name} · Notes for later.</footer>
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
