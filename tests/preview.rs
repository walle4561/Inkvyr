mod common;

use common::Site;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::process::{Command, Stdio};

fn cli(site: &Site) -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_inkvyr"));
    cmd.env("HOME", site.vault().parent().unwrap());
    cmd
}

#[test]
fn check_validates_links_without_replacing_the_build() {
    let mut site = Site::new();
    site.post(
        "note.md",
        "note",
        "",
        "# 目錄\n\n[Here](#目錄) [External](https://example.net/offline)",
    );
    site.build();
    site.write(
        ".config/inkvyr/pages/about.html",
        r#"<a href="../articles/posts/note/?test#%E7%9B%AE%E9%8C%84">OK</a>"#,
    );
    let output = cli(&site).arg("check").output().unwrap();
    assert!(output.status.success(), "{output:?}");
    assert!(!site.exists("about/index.html"));
    site.write(".config/inkvyr/pages/about.html", r#"<a href="https://example.org/articles/posts/note/#missing">bad</a><img src="missing.png">"#);
    let output = cli(&site).arg("check").output().unwrap();
    let error = String::from_utf8(output.stderr).unwrap();
    assert!(!output.status.success());
    assert!(
        error.contains("missing anchor") && error.contains("/about/missing.png"),
        "{error}"
    );
    site.write(
        "vault/note.md",
        common::post("note", "", "test").replace("2026-10-18", "2026-02-30"),
    );
    assert!(site.build_fails().contains("Invalid blog date"));
    assert!(site.exists("articles/posts/note/index.html"));
}

#[test]
fn preview_serves_generated_files_only_and_picks_up_rebuilds() {
    let mut site = Site::new();
    site.post("note.md", "note", "blog_tag: 文章\n", "First");
    site.build();
    let mut child = cli(&site)
        .args(["serve", "--port", "0"])
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let address = BufReader::new(child.stdout.take().unwrap())
        .lines()
        .map_while(Result::ok)
        .find_map(|line| {
            Some(
                line.strip_prefix("Preview: http://")?
                    .split('/')
                    .next()?
                    .to_owned(),
            )
        })
        .unwrap();
    let get = |path: &str| {
        let mut socket = TcpStream::connect(&address).unwrap();
        socket
            .set_read_timeout(Some(std::time::Duration::from_secs(5)))
            .unwrap();
        write!(
            socket,
            "GET {path} HTTP/1.1\r\nHost: {address}\r\nConnection: close\r\n\r\n"
        )
        .unwrap();
        let mut response = String::new();
        socket.read_to_string(&mut response).unwrap();
        response
    };
    let home = get("/");
    let topic = get("/topics/%E6%96%87%E7%AB%A0/?test");
    let missing = get("/content-manifest.json");
    let redirect = get("/articles");
    site.post("note.md", "note", "", "Second");
    site.build();
    let updated = get("/articles/posts/note/");
    child.kill().unwrap();
    child.wait().unwrap();
    assert!(home.contains("First"));
    assert!(topic.contains("<h1>文章</h1>"));
    assert!(missing.starts_with("HTTP/1.1 404"));
    assert!(redirect.starts_with("HTTP/1.1 308"));
    assert!(updated.contains("Second"));
}
