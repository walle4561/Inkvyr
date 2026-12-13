# Inkvyr

**From private ink to public knowledge.**

Inkvyr is a small Rust CLI that turns selected Obsidian notes into a static blog. Build locally or publish to Cloudflare Pages.

The name pairs *ink* with *vyr*, a coined ending that evokes lifting a veil. Your notes stay private until you choose what to share.

> Write privately. Publish intentionally.

## Install

### Homebrew (recommended)

Supported on Apple Silicon macOS and x86_64 Linux.

```sh
brew tap walle4561/inkvyr https://github.com/walle4561/Inkvyr.git
brew install walle4561/inkvyr/inkvyr
```

To update:

```sh
brew update && brew upgrade inkvyr
```

### From source

With stable Rust installed:

```sh
git clone https://github.com/walle4561/Inkvyr.git
cd Inkvyr
cargo install --locked --path .
```

## Getting started

```sh
inkvyr init
```

`init` creates [a template](config.example.toml) at `~/.config/inkvyr/config.toml`. It never prompts or overwrites an existing file. Edit it to set your site details, HTTPS origin and absolute vault path (`~/` is supported). Point the path at the folder containing `Note/`.

```sh
inkvyr build
```

Run from any directory. Inkvyr reads only this configuration, not project files or environment overrides. Optional `favicon.svg`, `publications.html` and `styles.css` beside the config replace the built-in assets. Only use trusted files: their contents become public.

## Publishing notes

Only notes under `Note/Research` and `Note/Tech` with explicit publication metadata are included. Linking to another note does not publish it. The URL must match `site.url` followed by `/articles/posts/<slug>/`.

```yaml
---
blog: true
blog_title: My first note
blog_date: '2026-01-01'
blog_url: https://example.org/articles/posts/first-note/
---
```

Make sure cloud-synced files are available locally. Review the output directory printed by `build` before deploying. Site details, embedded media and enabled advertising IDs appear in the published site. Do not put credentials in the configuration.

## Cloudflare Pages (optional)

Set `pages_project` under `[site]` to your Cloudflare Pages project name. Both publication folders and at least one article are required. With Node.js installed:

```sh
npx --yes wrangler@4 login
inkvyr deploy
```

`deploy` rebuilds and uploads directly through Wrangler. No GitHub repository or branch setting is required.

## Development

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
```

[MIT License](LICENSE)
