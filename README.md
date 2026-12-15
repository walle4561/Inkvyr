# Inkvyr

**From private ink to public knowledge.**

Inkvyr is a small Rust CLI that turns selected Obsidian notes into a static blog. Build locally or publish to Cloudflare Workers Static Assets.

The name pairs *ink* with *vyr*, a coined ending that evokes lifting a veil. Your notes stay private until you choose what to share.

> Write privately. Publish intentionally.

## Install

### Homebrew (recommended)

Supported on Apple Silicon macOS and x86_64 Linux.

```sh
brew tap walle4561/inkvyr https://github.com/walle4561/Inkvyr
brew install inkvyr
```

To update:

```sh
brew upgrade inkvyr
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

`init` creates [a template](config.example.toml) at `~/.config/inkvyr/config.toml`. It never prompts or overwrites an existing file. Edit it to set your site details, HTTPS origin and absolute vault path (`~/` is supported). Point the path at your vault root.

```sh
inkvyr build
```

Run from any directory. Inkvyr reads only this configuration, not project files or environment overrides. Optional `favicon.svg`, `publications.html` and `styles.css` beside the config replace the built-in assets. Only use trusted files: their contents become public.

## Publishing notes

Any Markdown note in the vault with explicit publication metadata (`blog: true`) is included, regardless of folder. Hidden folders such as `.obsidian` and `.trash` are skipped. Linking to another note does not publish it. The URL must match `site.url` followed by `/articles/posts/<slug>/`.

```yaml
---
blog: true
blog_title: My first note
blog_date: '2026-01-01'
blog_url: https://example.org/articles/posts/first-note/
---
```

Make sure cloud-synced files are available locally. Review the output directory printed by `build` before deploying. To enable Google Analytics 4, set `ga_id = "G-XXXXXXXXXX"` under `[site]` using your measurement ID. Omit it to disable analytics. Site details, embedded media, analytics and advertising IDs appear in the published site. Do not put credentials in the configuration.

## Cloudflare Workers Static Assets (optional)

Set `worker = "my-blog"` under `[site]` to choose a Worker name. Keep `url` set to your public HTTPS origin. Both publication folders and at least one article are required. With a [supported Node.js version](https://developers.cloudflare.com/cf/get-started/):

```sh
npm install -g cf
cf auth login
inkvyr deploy
```

`deploy` rebuilds and runs `cf deploy` on the static output. No Worker script is needed. To bind custom domains, set `domains = ["blog.example.org"]` under `[site]`. Cloudflare manages DNS for these hostnames. When migrating from Pages, first omit `domains` and verify the Worker before switching your existing domain.

## Development

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
```

[MIT License](LICENSE)
