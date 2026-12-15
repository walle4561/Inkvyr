---
name: inkvyr
description: "Build, verify, and publish an Obsidian blog with Inkvyr. Use for Inkvyr setup, edits to notes marked `blog: true`, blog metadata checks, and Cloudflare deployment. Skip ordinary private notes."
---

# Inkvyr

## 確認來源

- 以 [Inkvyr](https://github.com/walle4561/Inkvyr) 為 CLI 上游。需要核對版本、安裝方式或程式行為時，用 GitHub 查看對應版本的 README 和原始碼。不要把 Vault 推到工具的原始碼倉庫。
- 用 `command -v inkvyr` 確認 CLI。設定檔為 `~/.config/inkvyr/config.toml`。首次設定可用 `inkvyr init` 建立範本。核對 `vault.path`、`site.url` 與部署目標，勿輸出完整設定或憑證。

## 檢查文章

- 只處理指定的來源筆記。可發布範圍為 Vault 下的 `Note/Research/` 和 `Note/Tech/`。保留既有 metadata、引用與附件，勿因內部連結而啟用其他文章。
- 核對 YAML 的 `blog: true`、非空白的 `blog_title`、日期 `blog_date`（YYYY-MM-DD）及唯一的 `blog_url`（站點 HTTPS 網址加 `/articles/posts/<slug>/`）。未要求公開時，不替私人筆記開啟發布。
- 選填的 `blog_tag` 接受字串或字串清單，`blog_topic` 接受字串。不要從一般 tags 或 Maps 推定分類。

## 建置與發布

1. 修改已發布文章後執行 `inkvyr build`。確認同步檔案已在本機，依建置輸出檢查文章、圖片、連結和站點索引。修正來源後重新建置，勿直接改產物。
2. `inkvyr deploy` 會重新建置並透過 Cloudflare 部署整站。依使用者的發布要求或專案既有的自動同步授權執行。若只要求預覽、建置失敗、目標不明或發現非預期公開內容，停在部署前並說明原因。
3. 部署後開啟實際文章網址，核對更新內容與資源。分別回報本機建置、部署及線上驗證結果，標明未執行或未能驗證的步驟。
