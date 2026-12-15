mod common;

use common::{Site, PNG};

#[test]
fn classification_uses_only_blog_metadata_and_validates_types() {
    let mut site = Site::new();
    site.post("plain.md", "plain", "tags: [網路與作業系統]\n", "Text");
    site.post(
        "tagged.md",
        "tagged",
        "blog_tag: [' New Tab ', DSA, DSA, '']\nblog_topic: ' 自訂主題 '\n",
        "Text",
    );
    let client = site.build();
    let mut topics = std::fs::read_dir(client.join("topics"))
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect::<Vec<_>>();
    topics.sort();
    assert_eq!(topics, ["dsa", "new-tab"]);
    let page = site.read("topics/new-tab/index.html");
    assert!(page.contains("<h1>New Tab</h1>"));
    assert!(page.contains("<h2>自訂主題</h2>"));
    assert!(page.contains("/articles/posts/tagged/"));
    assert!(!page.contains("/articles/posts/plain/"));
    assert!(!site.read("index.html").contains("網路與作業系統"));

    for field in ["blog_tag: 42", "blog_tag: [DSA, 42]", "blog_topic: [OS]"] {
        site.post("tagged.md", "tagged", &format!("{field}\n"), "Text");
        let stderr = site.build_fails();
        assert!(stderr.contains("must be"), "{field}: {stderr}");
    }
}

#[test]
fn image_alt_preserves_captions_without_using_size_hints_as_text() {
    let mut site = Site::new();
    site.write("vault/Assets/External/imgur/example.png", PNG);
    site.write("vault/example.png", PNG);
    site.post(
        "images.md",
        "images",
        "",
        "![[Assets/External/imgur/example.png|圖 1：<caption> \"quoted\"]]\n\n![[example.png|800]]\n\n![[example.png|800x600]]\n\n![[example.png]]",
    );
    site.build();
    let prose = site.prose("images");
    assert!(
        prose.contains("alt=\"圖 1：&lt;caption&gt; &quot;quoted&quot;\""),
        "{prose}"
    );
    assert_eq!(prose.matches("alt=\"example\"").count(), 3, "{prose}");
    assert!(prose.contains("width=\"1\" height=\"1\""), "{prose}");
}

#[test]
fn dashboard_links_render_as_text_without_publishing_dashboard() {
    let mut site = Site::new();
    site.write("vault/Maps/DevOps Technology Overview.md", "[[Slurm]]\n");
    site.post(
        "Note/Tech/Slurm.md",
        "slurm",
        "",
        "Back to [[DevOps Technology Overview]].",
    );
    let client = site.build();
    assert_eq!(
        std::fs::read_dir(client.join("articles/posts"))
            .unwrap()
            .count(),
        1
    );
    let prose = site.prose("slurm");
    assert!(prose.contains("Back to DevOps Technology Overview."));
    assert!(!prose.contains("[["));
}
