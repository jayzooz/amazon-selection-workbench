# Amazon 选品工作台（amazon-selection-workbench）

Tauri 2 桌面版 · Amazon 美国站公开榜单（Best Sellers / New Releases）每日快照、潜力评分与选品管理。

- 数据源：Amazon US 40 个一级类目 × 2 榜单（公开页面），USD 报价
- 前端：纯 HTML/CSS/JS + 本地打包 ECharts / SheetJS（无 CDN，离线可用）
- 后端：Rust（reqwest + regex 抓取解析，自包含，不依赖 Python）
- 自动更新：Tauri Updater + GitHub Releases（minisign 签名校验，默认启动后检查）
- 文档：见发布目录 `outbox\选品工作台\` 下《使用说明.md》《发版说明.md》《验收报告.md》

## 开发 / 构建

需要 Rust stable (MSVC) + VS Build Tools + Node 20+ + WebView2。

    npm install
    npm run build          # 产出 NSIS 安装包与 latest.json（需设置 TAURI_SIGNING_PRIVATE_KEY）

签名私钥不随仓库分发；维护者本地持有 `keys\tauri-updater.key`，公钥在 `src-tauri\tauri.conf.json` 的 `plugins.updater.pubkey`。
