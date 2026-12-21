mod common;

use common::Site;

fn render(body: &str) -> String {
    let mut site = Site::new();
    site.post("note.md", "note", "", body);
    site.build();
    site.prose("note")
}

#[test]
fn builds_markdown_to_html() {
    let html = render("# Heading\n\n`code`");
    // The page title owns H1, so note headings start at H2.
    assert!(html.contains("<h2 id=\"heading\">Heading"), "{html}");
    assert!(!html.contains("<h1"), "{html}");
    assert!(html.contains("<code>code</code>"));
}

#[test]
fn toc_uses_rendered_heading_ids_and_escapes_labels() {
    let mut site = Site::new();
    site.post(
        "long.md",
        "long",
        "",
        "# Intro\n\n## A & **B**\n\n# Intro\n\n```rust\nfn main() {}\n```",
    );
    site.post("short.md", "short", "", "# Intro\n\n## Details");
    site.build();
    let page = site.read("articles/posts/long/index.html");
    assert!(page.contains("<summary>文章目錄</summary>"));
    assert!(page.contains(r##"href="#intro-1">Intro</a>"##));
    assert!(page.contains(">A &amp; B</a>"));
    assert!(page.contains(r#"src="/article.js""#));
    assert!(site.exists("article.js"));
    assert!(!site
        .read("articles/posts/short/index.html")
        .contains("<summary>"));
    assert!(!site.read("index.html").contains("/article.js"));
}

#[test]
fn math_in_summaries_is_rendered_only_in_html() {
    let mut site = Site::new();
    site.post("plain.md", "plain", "", "Costs $5 and $10.");
    site.build();
    assert!(!site.read("index.html").contains("MathJax-script"));
    site.post("kmp.md", "kmp", "", "在文字 $T$ 裡找出模式 $P$。");
    site.post(
        "custom.md",
        "custom",
        "blog_description: 'Compare $x < y$ and \\(a \\le b\\)'\n",
        "Body",
    );
    site.post(
        "long.md",
        "long",
        "",
        &format!("{} $a+b+c$ more", "文".repeat(184)),
    );
    site.build();
    let home = site.read("index.html");
    assert!(home.contains("MathJax-script"));
    assert!(home.contains(r#"class="math-tex tex2jax_process">\(T\)</span>"#));
    assert!(home.contains(r"\(x &lt; y\)"));
    assert!(home.contains(r"\(a+b+c\)</span>..."));
    assert!(site
        .read("articles/posts/kmp/index.html")
        .contains(r#"name="description" content="在文字 T 裡找出模式 P。""#));
    assert!(site.read("feed.xml").contains("在文字 T 裡找出模式 P。"));
    assert!(site
        .read("articles/posts/custom/index.html")
        .contains("Compare x &lt; y and a ≤ b"));
}

#[test]
fn preserves_latex_and_display_math() {
    let html = render("Inline $O(n^2)$\n\n$$\n\\begin{bmatrix}\na&b\\\\\nc&d\n\\end{bmatrix}\n$$");
    assert!(html.contains(r"\(O(n^2)\)"), "{html}");
    assert!(html.contains(r"\["), "{html}");
    assert!(html.contains(r"b\\"), "{html}");
    assert!(!html.contains("data-math-style"), "{html}");
    assert!(
        html.contains("<div class=\"math-tex math-display\">"),
        "{html}"
    );
}

#[test]
fn protects_multiline_math_with_subscripts() {
    let html = render(
        "$$\n\\begin{aligned}\n&= \\sum_{i=1}^{n} \\operatorname{depth}_T(k_i) \\\\\n\\end{aligned}\n$$",
    );
    assert!(html.contains("\\sum_{i=1}^{n}"), "{html}");
    assert!(html.contains("\\operatorname{depth}_T(k_i)"), "{html}");
    assert!(!html.contains("<sup>"), "{html}");
}

#[test]
fn display_math_preserves_nested_list_explanations() {
    // Hashing uses tabs plus spaces; Heap uses tabs at both list levels.
    for (indent, child_indent) in [("\t", "\t    "), ("\t", "\t\t"), ("    ", "        ")] {
        let html = render(&format!(
            "- 範例\n\n{indent}- 計算：\n{child_indent}$$\n{child_indent}\\frac{{n}}{{m}} = 0.6\n{child_indent}$$\n\n{indent}- 解讀：填滿 $60\\%$。\n\n- 下一節"
        ));
        assert!(!html.contains("<pre"), "{html}");
        assert!(
            html.contains("<p>解讀：填滿 <span class=\"math-tex\">"),
            "{html}"
        );
        let formula = html.find("math-display").unwrap();
        let explanation = html.find("<p>解讀").unwrap();
        assert!(
            html[formula..explanation].contains("</div>\n</li>"),
            "{html}"
        );
        assert_eq!(html.matches("<ul>").count(), 2, "{html}");
    }
}

#[test]
fn display_math_after_list_text_keeps_proof_and_following_item() {
    let html = render(
        "- 定理\n\n    - **證明：** $$\\begin{aligned}\n        a &= b \\\\\n\n        c &= d\n        \\end{aligned}$$\n\n    - 性質：成立。",
    );
    assert!(!html.contains("<pre"), "{html}");
    assert!(html.contains("<li>\n<p>性質：成立。</p>\n</li>"), "{html}");
    assert!(html.contains("\\begin{aligned}"), "{html}");
    assert!(html.contains("\\end{aligned}"), "{html}");
    assert!(!html.contains("$$"), "{html}");
    let formula = html.find("math-display").unwrap();
    let property = html.find("<p>性質").unwrap();
    assert!(html[formula..property].contains("</div>\n</li>"), "{html}");
}
