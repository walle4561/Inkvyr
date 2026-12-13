#![cfg(unix)]
use std::{fs, os::unix::fs::PermissionsExt, process::Command};

#[test]
fn deployment_requires_explicit_target_and_propagates_failure() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    fs::create_dir_all(root.join("Note/Research")).unwrap();
    fs::create_dir_all(root.join("Note/Tech")).unwrap();
    fs::write(root.join("Note/Tech/test.md"), "---\nblog: true\nblog_title: Test\nblog_date: '2026-10-18'\nblog_url: https://notes.example.net/articles/posts/test/\n---\nBody\n").unwrap();
    let cf = root.join("cf");
    fs::write(
        &cf,
        "#!/bin/sh\nprintf '%s\\n' \"$@\" > \"$LOG\"\nexit 42\n",
    )
    .unwrap();
    fs::set_permissions(cf, fs::Permissions::from_mode(0o755)).unwrap();
    let log = root.join("args");
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_inkvyr"));
    cmd.current_dir(root)
        .env("HOME", root)
        .env("PATH", root)
        .env("LOG", &log);
    let config = root.join(".config/inkvyr/config.toml");
    fs::create_dir_all(config.parent().unwrap()).unwrap();
    let base =
        "[vault]\npath = '~/'\n[site]\ntitle = 'Example'\nurl = 'https://notes.example.net/'\n";
    fs::write(&config, base).unwrap();
    cmd.arg("deploy");
    assert!(!cmd.output().unwrap().status.success());
    assert!(!log.exists());
    fs::write(config, format!("{base}worker = 'example-only'\n")).unwrap();
    assert!(!cmd.output().unwrap().status.success());
    let args = fs::read_to_string(log).unwrap();
    let mut args = args.lines();
    assert_eq!(args.next(), Some("deploy"));
    let client = std::path::Path::new(args.next().unwrap());
    assert!(client.join("index.html").is_file());
    assert!(!client.join("cloudflare.config.ts").exists());
    let config = fs::read_to_string(client.parent().unwrap().join("cloudflare.config.ts")).unwrap();
    assert!(config.contains("example-only"));
    assert!(!config.contains("routes"));
}
