use comrak::{markdown_to_html, Options};
use regex::Regex;
use std::sync::LazyLock;

/// Keep math intact for the homepage, but never put TeX delimiters in metadata.
pub fn excerpt(input: &str) -> (String, String) {
    static MATH: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?s)\\\((.+?)\\\)|\\\[(.+?)\\\]|\$\$(.+?)\$\$|\$([^\s$](?:[^$]*?[^\s$])?)\$")
            .unwrap()
    });
    let mut end = if input.chars().nth(190).is_some() {
        input.char_indices().nth(187).unwrap().0
    } else {
        input.len()
    };
    let mut plain = String::new();
    let mut html = String::new();
    let mut start = 0;
    for captures in MATH.captures_iter(input) {
        let span = captures.get(0).unwrap();
        if span.start() >= end {
            break;
        }
        // End on a complete formula, even when the length limit falls inside it.
        end = end.max(span.end());
        let before = &input[start..span.start()];
        let tex = captures.iter().skip(1).flatten().next().unwrap().as_str();
        plain.push_str(before);
        plain.push_str(&plain_math(tex));
        html.push_str(&crate::escape_html(before));
        html.push_str(&format!(
            r#"<span class="math-tex tex2jax_process">\({}\)</span>"#,
            crate::escape_html(tex)
        ));
        start = span.end();
    }
    plain.push_str(&input[start..end]);
    html.push_str(&crate::escape_html(&input[start..end]));
    if end < input.len() {
        plain.push_str("...");
        html.push_str("...");
    }
    (crate::clip_excerpt(&plain), html)
}

fn plain_math(tex: &str) -> String {
    static COMMAND: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\\([a-zA-Z]+|.)").unwrap());
    static FRACTION: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"\\frac\{([^{}]*)\}\{([^{}]*)\}").unwrap());
    let tex = FRACTION.replace_all(tex, "($1)/($2)");
    COMMAND
        .replace_all(&tex, |c: &regex::Captures| {
            match &c[1] {
                "dots" | "ldots" | "cdots" => "…",
                "langle" => "⟨",
                "rangle" => "⟩",
                "ge" | "geq" => "≥",
                "le" | "leq" => "≤",
                "to" | "rightarrow" => "→",
                "times" => "×",
                "cdot" => "·",
                "text" | "mathrm" | "left" | "right" => "",
                ";" | "," | " " => " ",
                other => other,
            }
            .to_owned()
        })
        .replace(['{', '}'], "")
}

pub fn render_markdown_to_html(markdown: &str) -> String {
    let protected = protect_display_math(markdown);
    let html = markdown_to_html(&protected, &comrak_options());
    restore_math_delimiters(&html)
}

fn protect_display_math(markdown: &str) -> String {
    let mut out = String::with_capacity(markdown.len());
    let mut lines = markdown.lines().peekable();
    let mut fence = false;
    while let Some(line) = lines.next() {
        let trimmed = line.trim_start();
        if trimmed.starts_with("```") || trimmed.starts_with("~~~") {
            fence = !fence;
        }
        if !fence && line.trim() == "$$" {
            let indent = &line[..line.len() - line.trim_start().len()];
            let mut math = Vec::new();
            let mut closed = false;
            while let Some(next) = lines.peek() {
                if next.trim() == "$$" {
                    lines.next();
                    closed = true;
                    break;
                }
                math.push(lines.next().unwrap_or_default());
            }
            if !closed {
                out.push_str("$$\n");
                for math_line in math {
                    out.push_str(math_line);
                    out.push('\n');
                }
                break;
            }
            out.push('\n');
            out.push_str(indent);
            out.push_str("<div class=\"math-tex math-display\">\\[\n");
            for math_line in math {
                if math_line.trim().is_empty() {
                    continue;
                }
                out.push_str(indent);
                out.push_str(
                    &math_line
                        .trim_start()
                        .replace('&', "&amp;")
                        .replace('<', "&lt;")
                        .replace('>', "&gt;"),
                );
                out.push('\n');
            }
            out.push_str(indent);
            out.push_str("\\]</div>\n\n");
        } else {
            out.push_str(line);
            out.push('\n');
        }
    }
    out
}

fn restore_math_delimiters(html: &str) -> String {
    let mut out = String::with_capacity(html.len());
    let mut rest = html;
    while let Some(start) = rest.find("<span data-math-style=\"") {
        out.push_str(&rest[..start]);
        rest = &rest[start..];
        let (opening, left, right) = if rest.starts_with("<span data-math-style=\"display\">") {
            ("<span data-math-style=\"display\">", r"\[", r"\]")
        } else if rest.starts_with("<span data-math-style=\"inline\">") {
            ("<span data-math-style=\"inline\">", r"\(", r"\)")
        } else {
            const PREFIX: &str = "<span data-math-style=\"";
            out.push_str(PREFIX);
            rest = &rest[PREFIX.len()..];
            continue;
        };
        if let Some(end) = rest[opening.len()..].find("</span>") {
            let content = &rest[opening.len()..opening.len() + end];
            out.push_str("<span class=\"math-tex\">");
            out.push_str(left);
            out.push_str(content);
            out.push_str(right);
            out.push_str("</span>");
            rest = &rest[opening.len() + end + "</span>".len()..];
        } else {
            out.push_str(rest);
            return out;
        }
    }
    out.push_str(rest);
    out
}

fn comrak_options() -> Options<'static> {
    let mut options = Options::default();
    options.extension.strikethrough = true;
    options.extension.table = true;
    options.extension.tasklist = true;
    options.extension.autolink = true;
    options.extension.superscript = true;
    options.extension.header_id_prefix = Some("".to_string());
    options.parse.smart = true;
    options.render.r#unsafe = true;
    options.render.github_pre_lang = true;
    options.extension.footnotes = true;
    options.extension.math_dollars = true;
    options
}
