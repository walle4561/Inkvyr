mod common;

use common::Site;

fn structured_data(html: &str) -> serde_json::Value {
    let (_, script) = html
        .split_once(r#"<script type="application/ld+json">"#)
        .unwrap();
    serde_json::from_str(script.split_once("</script>").unwrap().0).unwrap()
}

#[test]
fn links_articles_to_site_and_author_using_safe_json_ld() {
    let mut site = Site::new();
    site.post(
        "note.md",
        "note",
        "blog_description: 'A </script> & B'\n",
        "Body",
    );
    site.build();
    let post = structured_data(&site.read("articles/posts/note/index.html"));
    assert_eq!(post["@type"], "BlogPosting");
    assert_eq!(post["description"], "A </script> & B");
    assert_eq!(post["inLanguage"], "zh-TW");
    assert_eq!(post["datePublished"], "2026-10-18");
    assert_eq!(post["url"], "https://example.org/articles/posts/note/");
    assert!(post.get("author").is_none());
    assert!(!site
        .read("articles/index.html")
        .contains("application/ld+json"));

    site.write(".config/inkvyr/config.toml", "[site]\ntitle='Site'\nlanguage='en'\nauthor='A & B'\nurl='https://example.org/'\n[social]\nlinktree='https://linktr.ee/example'\n[vault]\npath='~/vault'\n");
    site.build();
    let home = structured_data(&site.read("index.html"));
    let post = structured_data(&site.read("articles/posts/note/index.html"));
    assert_eq!(home["@type"], "WebSite");
    assert_eq!(home["@id"], "https://example.org/#website");
    assert_eq!(post["isPartOf"]["@id"], home["@id"]);
    assert_eq!(post["inLanguage"], "en");
    assert_eq!(home["author"], post["author"]);
    assert_eq!(post["author"]["@type"], "Person");
    assert_eq!(post["author"]["name"], "A & B");
    assert_eq!(post["author"]["url"], "https://linktr.ee/example");
    assert_eq!(post["author"]["sameAs"][0], post["author"]["url"]);
}

#[test]
fn discovers_only_custom_pages_and_indexes_rendered_routes() {
    let mut site = Site::new();
    site.post("test.md", "test", "blog_tag: Rust\n", "Body");
    site.write(".config/inkvyr/publications.html", "legacy");
    site.build();
    assert!(!site.exists("publications/index.html"));
    site.write(".config/inkvyr/pages/my-work.html", "<h1>Projects</h1>");
    site.write(".config/inkvyr/pages/sub/draft.html", "private");
    site.write(".config/inkvyr/pages/.hidden.html", "private");
    let config = site
        .vault()
        .parent()
        .unwrap()
        .join(".config/inkvyr/config.toml");
    let toml = std::fs::read_to_string(&config).unwrap();
    std::fs::write(
        config,
        format!("{toml}\n[llms]\nnotes = 'Custom guidance'\n"),
    )
    .unwrap();
    site.build();
    assert!(site
        .read("my-work/index.html")
        .contains("<h1>Projects</h1>"));
    assert!(site
        .read("index.html")
        .contains(r#"href="/my-work/">Projects</a>"#));
    let llms = site.read("llms.txt");
    assert!(llms.contains("Custom guidance") && llms.contains("/my-work/"));
    let sitemap = site.read("sitemap.xml");
    assert_eq!(sitemap.matches("<loc>").count(), 5);
    for route in [
        "/",
        "/articles/",
        "/my-work/",
        "/topics/rust/",
        "/articles/posts/test/",
    ] {
        assert!(sitemap.contains(&format!("<loc>https://example.org{route}</loc>")));
    }
}

#[test]
fn localizes_navigation_and_extracts_plain_text_metadata() {
    let mut site = Site::new();
    site.write(
        ".config/inkvyr/config.toml",
        "[site]\nlanguage='en'\ntitle='Site'\nurl='https://example.org'\n[vault]\npath='~/vault'\n",
    );
    site.write(
        ".config/inkvyr/pages/cv.html",
        "<h1><em>CV</em></h1><p>A &amp; <b>B</b></p>",
    );
    site.write(".config/inkvyr/styles.css", ".custom { color: red; }");
    site.post(
        "test.md",
        "test",
        "blog_tag: [a,b,c,d,e,f]\n",
        "# Heading\n\nFirst **paragraph** & more.\n\nSecond.",
    );
    site.post(
        "other.md",
        "other",
        "blog_description: 'Chosen summary'\n",
        "Ignored",
    );
    site.build();
    let home = site.read("index.html");
    assert!(home.contains(r#"<html lang="en">"#));
    assert!(home.contains(r#"href="/topics/">Topics</a>"#));
    assert!(site.read("topics/index.html").contains("/topics/f/"));
    assert!(home.contains("First paragraph &amp; more."));
    assert!(home.contains("Chosen summary"));
    assert!(home.contains(r#"href="/cv/">CV</a>"#));
    assert!(home.find(".site-nav {").unwrap() < home.find(".custom {").unwrap());
    assert!(site
        .read("cv/index.html")
        .contains(r#"name="description" content="A &amp; B""#));
    assert!(site.read("llms.txt").contains("## Recent posts"));
}

#[test]
fn rejects_reserved_page_names() {
    let site = Site::new();
    site.write(".config/inkvyr/pages/articles.html", "conflict");
    assert!(site.build_fails().contains("Invalid page file name"));
}

#[test]
fn builds_discovered_tags_topics_and_navigation_without_a_mapping() {
    let mut site = Site::new();
    for (slug, metadata) in [
        (
            "both",
            "blog_tag: [DSA, 'Custom & Systems']\nblog_topic: '<new topic>'\n",
        ),
        ("unclassified", ""),
        ("no-topic", "blog_tag: DSA\n"),
        ("topic-only", "blog_topic: 'No tab'\n"),
    ] {
        site.post(&format!("Note/Tech/{slug}.md"), slug, metadata, "Body");
    }
    site.build();
    let custom = site.read("topics/custom-systems/index.html");
    let dsa = site.read("topics/dsa/index.html");
    assert!(custom.contains("<h1>Custom &amp; Systems</h1>"));
    assert!(custom.contains("<h2>&lt;new topic&gt;</h2>"));
    assert!(custom.contains("/articles/posts/both/"));
    assert!(!custom.contains("/articles/posts/unclassified/"));
    assert!(!custom.contains("/articles/posts/topic-only/"));
    assert!(dsa.contains("<h2>一般文章</h2>"));
    assert!(dsa.contains("/articles/posts/no-topic/"));
    let home = site.read("index.html");
    assert_eq!(home.matches("/articles/posts/both/").count(), 1);
    assert!(home.contains("/articles/posts/unclassified/"));
    assert!(site.read("sitemap.xml").contains("/topics/custom-systems/"));
    assert!(site
        .read("articles/posts/both/index.html")
        .contains("href=\"/topics/custom-systems/\""));

    // Removing the last tagged article also removes stale pages and links.
    for slug in ["both", "no-topic"] {
        std::fs::remove_file(site.vault().join(format!("Note/Tech/{slug}.md"))).unwrap();
    }
    site.build();
    assert!(!site.exists("topics/dsa/index.html"));
    assert!(!site.read("sitemap.xml").contains("/topics/"));
}

#[test]
fn rejects_tag_routes_that_are_empty_or_collide() {
    let site = Site::new();
    for tags in ["['A & B', 'A B']", "['!!!']"] {
        site.post("test.md", "test", &format!("blog_tag: {tags}\n"), "Body");
        let stderr = site.build_fails();
        assert!(stderr.contains("empty or conflicting URL slug"), "{stderr}");
    }
}

#[test]
fn keeps_tag_slug_stable_with_unicode() {
    let mut site = Site::new();
    site.post(
        "test.md",
        "test",
        "blog_tag: [My Title, 檔案名稱]\n",
        "Body",
    );
    site.build();
    assert!(site.exists("topics/my-title/index.html"));
    assert!(site.exists("topics/檔案名稱/index.html"));
}

#[test]
fn loads_mermaid_only_for_articles_with_mermaid_fences() {
    let mut site = Site::new();
    site.post(
        "diagram.md",
        "diagram",
        "",
        "```mermaid\nflowchart TD\nA --> B\n```",
    );
    site.post("code.md", "code", "", "```bash\necho hi\n```");
    site.build();
    let page = site.read("articles/posts/diagram/index.html");
    assert!(page.contains("mermaid@12.0.0"));
    assert!(page.contains("securityLevel: 'strict'"));
    assert!(page.contains("<pre lang=\"mermaid\"><code>"));
    assert!(page.contains("data-action=\"full\""));
    assert!(page.contains("data-action=\"in\""));
    assert!(page.contains("data-action=\"out\""));
    assert!(!site
        .read("articles/posts/code/index.html")
        .contains("mermaid@"));
    assert!(!site.read("index.html").contains("mermaid@"));
}

#[test]
fn feed_is_valid_rss_with_a_description_and_publication_date() {
    let mut site = Site::new();
    site.write(
        "vault/test.md",
        "---\nblog: true\nblog_title: 測試 & RSS\nblog_date: '2026-09-24'\nblog_url: https://example.org/articles/posts/test/\n---\nBody\n",
    );
    site.build();
    let feed = site.read("feed.xml");
    let channel = rss::Channel::read_from(feed.as_bytes()).expect("valid RSS XML");
    assert_eq!(channel.items().len(), 1);
    let item = &channel.items()[0];
    assert_eq!(item.title(), Some("測試 & RSS"));
    assert_eq!(item.description(), Some("Body"));
    assert_eq!(item.pub_date(), Some("Thu, 24 Sep 2026 00:00:00 +0000"));
}
