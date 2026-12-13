# Inkvyr

**From private ink to public knowledge.**

Inkvyr is a small Rust CLI that turns selected Obsidian notes into a static blog. Build locally or publish to Cloudflare Pages.

The name pairs *ink* with *vyr*, a coined ending that evokes lifting a veil. Your notes stay private until you choose what to share.

> Write privately. Publish intentionally.

## Install

With stable Rust installed, run from the source directory:

```sh
cargo install --locked --path .
inkvyr --version
```

## Build

```sh
export INKVYR_URL=https://notes.example.net
inkvyr build --vault /path/to/notes
```

Point `--vault` at the directory containing `Note/`. You can also set `INKVYR_VAULT` or run the command from that directory. Make sure cloud-synced files are available locally.

Only notes under `Note/Research` and `Note/Tech` with `blog: true` and valid `blog_title`, `blog_date`, and `blog_url` properties are published. Linking to a note does not publish it.

Set `INKVYR_URL` to your HTTPS origin (default: `https://example.org`). Each `blog_url` must match that origin and follow `/articles/posts/<slug>/`.

```yaml
---
blog: true
blog_title: My first note
blog_date: '2026-01-01'
blog_url: https://notes.example.net/articles/posts/first-note/
---
```

Review the generated pages and attachments in the printed output directory before deploying. Both publication folders must exist for deployment.

## Deploy

Requires Node.js and access to a Cloudflare Pages project. This rebuilds the site and publishes directly to the project's `main` branch.

```sh
npx --yes wrangler@4 login
INKVYR_PROJECT=your-project inkvyr deploy --vault /path/to/notes
```

## Development

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
```

[MIT License](LICENSE)
