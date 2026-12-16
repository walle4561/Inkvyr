mod common;

use common::Site;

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
    assert_eq!(item.description(), Some("測試 & RSS的重點整理。"));
    assert_eq!(item.pub_date(), Some("Thu, 24 Sep 2026 00:00:00 +0000"));
}
