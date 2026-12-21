use std::{fs, process::Command};

#[test]
fn init_creates_pages_and_template_and_never_overwrites_edits() {
    let home = tempfile::tempdir().unwrap();
    let root = home.path();
    let run = |arg: &str| {
        Command::new(env!("CARGO_BIN_EXE_inkvyr"))
            .env("HOME", root)
            .arg(arg)
            .output()
            .unwrap()
    };
    let dir = root.join(".config/inkvyr");
    let path = dir.join("config.toml");
    assert!(!run("build").status.success());
    assert!(!dir.exists());
    assert!(run("init").status.success());
    assert!(dir.join("pages").is_dir());
    let template = fs::read_to_string(&path).unwrap();
    assert_eq!(template, include_str!("../config.example.toml"));
    let edited = template
        .replace("~/Notes", "~/my notes")
        .replace("Inkvyr", "A & B");
    fs::write(&path, &edited).unwrap();
    let page = dir.join("pages/about.html");
    fs::write(&page, "<h1>About</h1>").unwrap();
    assert!(run("init").status.success());
    assert_eq!(fs::read_to_string(page).unwrap(), "<h1>About</h1>");
    assert_eq!(fs::read_to_string(&path).unwrap(), edited);
    fs::create_dir_all(root.join("my notes/Note/Tech")).unwrap();
    let output = run("build");
    assert!(output.status.success(), "{output:?}");
    let stdout = String::from_utf8(output.stdout).unwrap();
    let client = std::path::Path::new(stdout.trim().rsplit_once("articles: ").unwrap().1);
    let html = fs::read_to_string(client.join("index.html")).unwrap();
    assert!(html.contains("A &amp; B"));
    assert!(html.contains(r#"<html lang="zh-TW">"#));
    assert!(html.contains("首頁"));
    assert!(client.join("about/index.html").is_file());
    assert!(!client.join("ads.txt").exists());
    assert!(!client.join("config.toml").exists());
    assert!(!html.contains("googletagmanager.com"));

    let enabled = edited.replace("[site]", "[site]\nga_id = 'G-TEST123456'");
    fs::write(&path, &enabled).unwrap();
    assert!(run("build").status.success());
    let html = fs::read_to_string(client.join("index.html")).unwrap();
    assert_eq!(html.matches("gtag/js?id=G-TEST123456").count(), 1);
    assert_eq!(html.matches("gtag('config', 'G-TEST123456')").count(), 1);
    fs::write(&path, enabled.replace("G-TEST123456", "G-<script>")).unwrap();
    assert!(!run("build").status.success());
}

#[test]
fn help_and_version_work_without_setup() {
    let run = |arg: &str| {
        Command::new(env!("CARGO_BIN_EXE_inkvyr"))
            .env_remove("HOME")
            .arg(arg)
            .output()
            .unwrap()
    };
    assert_eq!(
        String::from_utf8(run("--version").stdout).unwrap().trim(),
        format!("inkvyr {}", env!("CARGO_PKG_VERSION"))
    );
    assert!(String::from_utf8(run("--help").stdout)
        .unwrap()
        .contains("init|check|build|serve|deploy"));
    assert!(!run("preview").status.success());
}
