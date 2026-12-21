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

`init` creates `~/.config/inkvyr/pages/` and [a template](config.example.toml) at `~/.config/inkvyr/config.toml`. It never prompts or overwrites an existing file. Edit it to set your site details, HTTPS origin and absolute vault path (`~/` is supported). Point the path at your vault root.

```sh
inkvyr build
```

Run from any directory. Inkvyr reads only this configuration, not project files or environment overrides. Under `[site]`, set `language` to `zh-TW` (default) or `en` for the site interface. This does not translate your content. An optional `favicon.svg` beside the config replaces the default icon. Rules in `styles.css` are appended after the built-in styles.

## Check and preview

```sh
inkvyr check
inkvyr serve                  # http://127.0.0.1:8000/
inkvyr serve --port 8080
```

`check` builds in a temporary directory without replacing your last build. It validates publication metadata, routes and embedded assets, then checks same-origin links, HTML anchors and images. It exits nonzero on errors. External URLs are not fetched. This is a separate audit, not a deployment prerequisite.

`serve` builds first, then serves only the generated site on the loopback interface. Run `inkvyr build` in another terminal and refresh to see edits. Stop with Ctrl+C. Neither command deploys.

## Custom pages and indexes

Place trusted HTML fragments directly in `~/.config/inkvyr/pages/`. Each visible regular `.html` file becomes public inside the site layout. For example, `my-work.html` adds **My Work** at `/my-work/`. The first nonempty `<h1>` overrides the filename-based title; the first nonempty `<p>` supplies the page description. Pages appear before tags in the navigation, sorted by filename. More than five tags are grouped under `/topics/`. Use lowercase ASCII letters and digits separated by single hyphens. `articles`, `topics` and `vault-assets` are reserved.

Move any old `~/.config/inkvyr/publications.html` into `pages/`; there is no default Publications page. Rebuild after adding or removing files. Inkvyr generates `sitemap.xml` and the links in `llms.txt` automatically. To add public guidance before those links, set `notes` under `[llms]` in `config.toml`.

Inkvyr embeds Schema.org JSON-LD on the homepage (`WebSite`) and article pages (`BlogPosting`). Set `site.author` to include a `Person` on both. If supplied, `social.linktree` is the author's public profile URL. No separate About page is required.

## Publishing notes

Any Markdown note in the vault with explicit publication metadata (`blog: true`) is included, regardless of folder. Hidden folders such as `.obsidian` and `.trash` are skipped. Linking to another note does not publish it. The URL must match `site.url` followed by `/articles/posts/<slug>/`.

```yaml
---
blog: true
blog_title: Debugging DNS in Docker
blog_description: Compare DNS lookups on the host and inside a container to isolate a resolver failure.
blog_date: '2026-01-01'
blog_url: https://example.org/articles/posts/debugging-dns-in-docker/
---
```

`blog_description` is optional. Write a distinct summary of what the reader can learn or do. Inkvyr uses it for previews, RSS and page metadata, falling back to the first nonempty paragraph and then the title. The homepage renders math in summaries with MathJax; RSS and search metadata use a plain-text approximation. For technical guides, include the tested environment, expected results and original sources in the article itself.

Articles with at least three H2/H3 headings get a collapsible table of contents. Code blocks (except Mermaid) have a copy button on HTTPS or localhost. Select an unlinked image to enlarge it, then select it again to zoom or press Escape to close. No configuration is required.

Make sure cloud-synced files are available locally. Review the output directory printed by `build` before deploying. To enable Google Analytics 4, set `ga_id = "G-XXXXXXXXXX"` under `[site]` using your measurement ID. Omit it to disable analytics. Site details, embedded media, analytics and advertising IDs appear in the published site. Do not put credentials in the configuration.

## Cloudflare Workers Static Assets (optional)

Set `worker = "my-blog"` under `[site]` to choose a Worker name. Keep `url` set to your public HTTPS origin. Deployment requires a readable vault and at least one published article. With a [supported Node.js version](https://developers.cloudflare.com/cf/get-started/):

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
