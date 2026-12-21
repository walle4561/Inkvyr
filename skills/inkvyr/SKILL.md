---
name: inkvyr
description: "Build, verify, and publish an Obsidian blog with Inkvyr. Use for Inkvyr setup, edits to notes marked `blog: true`, blog metadata checks, and Cloudflare deployment. Skip ordinary private notes."
---

# Inkvyr

## Check the source

- [Inkvyr](https://github.com/walle4561/Inkvyr) is the upstream for the CLI. To check a version, an install method or how the program behaves, read the README and source for that version on GitHub. Never push the vault to the tool's source repository.
- Run `command -v inkvyr` to confirm the CLI is installed. The config file is `~/.config/inkvyr/config.toml`. For first-time setup, `inkvyr init` creates a template. Check `vault.path` (the vault root), `site.url` and the deploy target. Don't print the full config or any credentials.

## Check the note

- Only work on the source notes the user names. Any Markdown note in the vault can be published when its frontmatter has `blog: true`, whatever folder it's in. Hidden folders such as `.obsidian`, `.trash` and `.git` are skipped. Keep existing metadata, references and attachments. Linking to a note never publishes it, so don't turn on other notes just because they're linked.
- Check the YAML frontmatter for these fields:
  - `blog: true`, as a YAML boolean, not a string.
  - A non-empty `blog_title`.
  - `blog_date` in `YYYY-MM-DD` format.
  - A unique `blog_url`: the site's HTTPS URL followed by `/articles/posts/<slug>/`.
- Never turn on publishing for a private note unless the user asks for it to be public.
- `blog_tag` is optional and accepts a string or a list of strings. `blog_topic` is optional and accepts a string. Don't guess categories from ordinary `tags` or from Maps.

## Build and publish

1. Run `inkvyr check` to validate metadata, internal links, anchors and images. For local browser previews use `inkvyr serve` (loopback only). After you edit a published note, run `inkvyr build`. Make sure synced files are available locally. Use the build output to check the article, images, links and site indexes. If something is wrong, fix the source note and rebuild. Never edit the build output directly.
2. `inkvyr deploy` rebuilds and deploys the whole site to Cloudflare. Only deploy when the user asks to publish or when the project already authorizes automatic sync. Stop before deploying and explain why if the user only wants a preview, the build fails, the target is unclear, or the build would publish content you didn't expect.
3. After deploying, open the live article URL and check the updated content and assets. Report the local build, the deploy and the live check separately. Say which steps you skipped or couldn't verify.
