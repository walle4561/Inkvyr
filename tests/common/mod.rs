#![allow(dead_code)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use tempfile::TempDir;

pub const SITE_URL: &str = "https://example.org";

/// Smallest valid 1x1 PNG.
pub const PNG: &[u8] = &[
    0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44, 0x52,
    0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1F, 0x15, 0xC4,
    0x89, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x44, 0x41, 0x54, 0x78, 0xDA, 0x63, 0xF8, 0xCF, 0xC0, 0xF0,
    0x1F, 0x00, 0x05, 0x00, 0x02, 0x01, 0xA5, 0xB2, 0xD8, 0xB5, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45,
    0x4E, 0x44, 0xAE, 0x42, 0x60, 0x82,
];

/// A temporary HOME with an Inkvyr config pointing at `~/vault`.
pub struct Site {
    home: TempDir,
    client: Option<PathBuf>,
}

impl Site {
    pub fn new() -> Self {
        let site = Self {
            home: tempfile::tempdir().unwrap(),
            client: None,
        };
        site.write(
            ".config/inkvyr/config.toml",
            format!("[site]\ntitle = 'Inkvyr'\nurl = '{SITE_URL}'\n[vault]\npath = '~/vault'\n"),
        );
        fs::create_dir_all(site.vault()).unwrap();
        site
    }

    pub fn vault(&self) -> PathBuf {
        self.home.path().join("vault")
    }

    pub fn write(&self, relative: &str, content: impl AsRef<[u8]>) {
        let path = self.home.path().join(relative);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, content).unwrap();
    }

    /// Writes `vault/<relative>` as a published note with the given extra metadata.
    pub fn post(&self, relative: &str, slug: &str, metadata: &str, body: &str) {
        self.write(&format!("vault/{relative}"), post(slug, metadata, body));
    }

    pub fn run_build(&self) -> Output {
        Command::new(env!("CARGO_BIN_EXE_inkvyr"))
            .env("HOME", self.home.path())
            .arg("build")
            .output()
            .unwrap()
    }

    /// Builds the site, panicking on failure, and returns the client directory.
    pub fn build(&mut self) -> PathBuf {
        let output = self.run_build();
        assert!(
            output.status.success(),
            "stdout: {}\nstderr: {}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        let stdout = String::from_utf8(output.stdout).unwrap();
        let client = PathBuf::from(stdout.trim().rsplit_once("articles: ").unwrap().1);
        self.client = Some(client.clone());
        client
    }

    /// Asserts that the build fails and returns stderr.
    pub fn build_fails(&self) -> String {
        let output = self.run_build();
        assert!(!output.status.success(), "build unexpectedly succeeded");
        String::from_utf8_lossy(&output.stderr).into_owned()
    }

    pub fn read(&self, relative: &str) -> String {
        let client = self.client.as_ref().expect("build first");
        fs::read_to_string(client.join(relative))
            .unwrap_or_else(|error| panic!("{relative}: {error}"))
    }

    /// Returns only the rendered note body of an article page.
    pub fn prose(&self, slug: &str) -> String {
        let page = self.read(&format!("articles/posts/{slug}/index.html"));
        let start = page.find("<div class=\"prose\">").unwrap() + "<div class=\"prose\">".len();
        let end = page.find("<footer class=\"post-footer\">").unwrap();
        page[start..end].to_string()
    }

    pub fn exists(&self, relative: &str) -> bool {
        self.client
            .as_ref()
            .expect("build first")
            .join(relative)
            .exists()
    }
}

impl Drop for Site {
    fn drop(&mut self) {
        if let Some(build_root) = self.client.as_deref().and_then(Path::parent) {
            let _ = fs::remove_dir_all(build_root);
        }
    }
}

pub fn post(slug: &str, metadata: &str, body: &str) -> String {
    format!(
        "---\nblog: true\nblog_title: {slug}\nblog_date: '2026-10-18'\nblog_url: {SITE_URL}/articles/posts/{slug}/\n{metadata}---\n{body}\n"
    )
}
