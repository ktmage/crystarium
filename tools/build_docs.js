#!/usr/bin/env node
"use strict";

const fs = require("fs");
const path = require("path");
const crypto = require("crypto");
const { Marked } = require("./vendor/marked.cjs");

const ROOT = path.resolve(__dirname, "..");
const DOCS_DIR = path.join(ROOT, "docs");
const OUT_DIR = path.join(ROOT, "site", "docs");
const SPEC = path.join(DOCS_DIR, "external-spec.md");
const LOCAL_SPEC = path.join(ROOT, ".docs/crystarium/local/外部仕様書_Crystarium.md");
const REPO_URL = "https://github.com/ktmage/crystarium";
const BRANCH = "main";

function escapeHtml(value) {
  return String(value)
    .replace(/&/g, "&amp;")
    .replace(/</g, "&lt;")
    .replace(/>/g, "&gt;")
    .replace(/"/g, "&quot;");
}

function slugify(text) {
  return String(text)
    .replace(/<[^>]*>/g, "")
    .replace(/[`*~]/g, "")
    .normalize("NFKC")
    .trim()
    .toLowerCase()
    .replace(/[^\p{L}\p{N}_-]+/gu, "-")
    .replace(/^-+|-+$/g, "");
}

function docsUrlFor(page) {
  return `${page.slug}.html`;
}

function assetUrl(file) {
  const hash = crypto
    .createHash("sha256")
    .update(fs.readFileSync(path.join(ROOT, "site/assets", file)))
    .digest("hex")
    .slice(0, 10);
  return `../assets/${file}?v=${hash}`;
}

// Lex once so that examples, reference links and nested Markdown survive pagination.
const marked = new Marked({
  gfm: true,
  renderer: {
    heading(token) {
      const level = token.depth - 1;
      const id = slugify(token.text);
      return `<h${level} id="${id}">${this.parser.parseInline(token.tokens)}</h${level}>\n`;
    },
    code(token) {
      if (token.lang !== "mermaid") return false;
      return `<pre class="mermaid">${escapeHtml(token.text)}</pre>\n`;
    },
  },
});

function splitSpec(tokens, layout) {
  const pages = [];
  const slugs = new Set();
  const anchors = new Map();
  if (tokens[0]?.type !== "heading" || tokens[0].depth !== 1 || tokens[0].text !== "外部仕様書_Crystarium") {
    throw new Error("Crystarium の外部仕様書を指定してください。");
  }
  for (const token of tokens.slice(1)) {
    if (token.type === "heading" && token.depth === 1) throw new Error("文書タイトルが複数あります。");
    if (token.type === "heading" && token.depth === 2) {
      const entry = layout[pages.length];
      if (entry?.section !== token.text || Object.keys(entry).some(k => !["slug", "section", "group"].includes(k))) {
        throw new Error(`外部仕様書の節と manifest.json が一致しません: ${token.text}`);
      }
      const { slug, group } = entry;
      if (!/^[a-z0-9-]+$/.test(slug) || slugs.has(slug) || (!pages.length && slug !== "index")) {
        throw new Error(`出力先が不正または重複しています: ${slug}`);
      }
      slugs.add(slug);
      pages.push({ slug, group, title: token.text, tokens: [], headings: [] });
    }
    if (pages.length) pages.at(-1).tokens.push(token);
    else if (token.type !== "space") throw new Error("本文は ## の節の中に置いてください。");
  }
  if (!pages.length || pages.length !== layout.length) throw new Error("公開する節の数が一致しません。");

  for (const page of pages) {
    function register(id) {
      if (!id || anchors.has(id)) throw new Error(`外部仕様書の見出し・id が不正または重複しています: ${id}`);
      anchors.set(id, page);
    }
    marked.walkTokens(page.tokens, token => {
      if (token.type === "heading") {
        const id = slugify(token.text);
        register(id);
        if (token.depth === 3 || token.depth === 4) {
          page.headings.push({ level: token.depth - 1, id, text: token.text });
        }
      } else if (token.type === "html") {
        for (const match of token.text.matchAll(/<a id="([^"]+)"/g)) register(match[1]);
        if (/\s(?:href|src)\s*=/i.test(token.text)) throw new Error("リンクは Markdown で指定してください。");
      }
    });
    const lead = page.tokens.find(t => t.type === "paragraph" && !t.text.startsWith("<a id="));
    if (!lead) throw new Error(`節に説明がありません: ${page.title}`);
    page.description = lead.text.replace(/\[([^\]]+)\]\([^)]+\)/g, "$1").replace(/`/g, "");
  }
  return { pages, anchors };
}

function renderMarkdown(page, anchors) {
  marked.walkTokens(page.tokens, token => {
    if (token.type !== "link" && token.type !== "image") return;
    const href = decodeFragment(token.href);
    if (href.startsWith("#")) {
      const target = anchors.get(href.slice(1));
      if (!target) throw new Error(`${page.title}: 参照する節がありません: ${href}`);
      token.href = (target === page ? "" : docsUrlFor(target)) + href;
    } else if (!/^https?:\/\//i.test(href) || /\/(?:requirements|internal-spec|design-decisions)\.(?:md|html)\b/i.test(href)) {
      throw new Error(`${page.title}: 公開対象外のリンクです: ${href}`);
    }
  });
  return marked.parser(page.tokens);
}

function sidebarHtml(page, pages) {
  let html = '<nav class="docs-nav" aria-label="ドキュメント">\n';
  const index = pages.find((entry) => entry.slug === "index");
  if (index) {
    html += `<a class="docs-nav-home${page.slug === "index" ? " is-active" : ""}" href="${docsUrlFor(index)}"${page.slug === "index" ? ' aria-current="page"' : ""}>${escapeHtml(index.title)}</a>\n`;
  }
  let currentGroup = null;
  for (const entry of pages) {
    if (entry.slug === "index") continue;
    if (entry.group && entry.group !== currentGroup) {
      if (currentGroup !== null) html += "</div>\n";
      html += `<div class="docs-nav-group">\n<p class="docs-nav-group-title">${escapeHtml(entry.group)}</p>\n`;
      currentGroup = entry.group;
    } else if (!entry.group && currentGroup !== null) {
      html += "</div>\n";
      currentGroup = null;
    }
    const active = entry.slug === page.slug;
    html += `<a class="docs-nav-link${active ? " is-active" : ""}" href="${docsUrlFor(entry)}"${active ? ' aria-current="page"' : ""}>${escapeHtml(entry.title)}</a>\n`;
  }
  if (currentGroup !== null) html += "</div>\n";
  html += "</nav>\n";
  return html;
}

function tocHtml(headings) {
  if (headings.length === 0) return "";
  let html = '<aside class="docs-toc" aria-label="このページの目次">\n<nav class="docs-toc-nav" aria-label="このページの目次">\n<p class="docs-toc-title">このページの目次</p>\n';
  for (const heading of headings) {
    html += `<a class="docs-toc-link docs-toc-link--h${heading.level}" href="#${escapeHtml(heading.id)}">${escapeHtml(heading.text)}</a>\n`;
  }
  html += "</nav>\n</aside>\n";
  return html;
}

function pagerHtml(page, pages) {
  const index = pages.findIndex((entry) => entry.slug === page.slug);
  const previous = index > 0 ? pages[index - 1] : null;
  const next = index >= 0 && index < pages.length - 1 ? pages[index + 1] : null;
  if (!previous && !next) return "";
  let html = '<nav class="docs-pager" aria-label="ドキュメントの移動">\n';
  if (previous) {
    html += `<a class="docs-pager-link" href="${docsUrlFor(previous)}"><span class="docs-pager-label">前へ</span><span class="docs-pager-title">${escapeHtml(previous.title)}</span></a>\n`;
  } else {
    html += '<span class="docs-pager-spacer"></span>\n';
  }
  if (next) {
    html += `<a class="docs-pager-link docs-pager-link--next" href="${docsUrlFor(next)}"><span class="docs-pager-label">次へ</span><span class="docs-pager-title">${escapeHtml(next.title)}</span></a>\n`;
  }
  html += "</nav>\n";
  return html;
}

function pageHtml(page, pages, article) {
  const title = page.slug === "index" ? "ドキュメント — Crystarium" : `${page.title} — Crystarium Docs`;
  const description = page.description || "Crystarium のドキュメント";
  const hasMermaid = article.includes('class="mermaid"');
  const canonical = page.slug === "index"
    ? "https://ktmage.github.io/crystarium/docs/"
    : `https://ktmage.github.io/crystarium/docs/${page.slug}.html`;
  const toc = tocHtml(page.headings);
  const shellClass = toc ? "docs-shell" : "docs-shell docs-shell--no-toc";
  const sourceUrl = `${REPO_URL}/blob/${BRANCH}/docs/external-spec.md#${slugify(page.title)}`;

  return `<!DOCTYPE html>
<html lang="ja">
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width, initial-scale=1">
  <title>${escapeHtml(title)}</title>
  <meta name="description" content="${escapeHtml(description)}">
  <meta name="theme-color" content="#050505">
  <meta name="color-scheme" content="dark">
  <link rel="canonical" href="${canonical}">
  <link rel="icon" href="../assets/favicon.svg" type="image/svg+xml">
  <link rel="stylesheet" href="${assetUrl("style.css")}">
  <link rel="stylesheet" href="${assetUrl("docs.css")}">
</head>
<body class="docs-page">
  <a class="skip-link" href="#main">本文へスキップ</a>
  <header class="docs-topbar">
    <div class="docs-topbar-inner">
      <a class="docs-brand" href="../#top" aria-label="Crystarium ホーム">
        <img src="../assets/logo-mark-dark.svg" width="28" height="28" alt="">
        <span class="docs-brand-name">CRYSTARIUM</span>
        <span class="docs-brand-sub">Docs</span>
      </a>
      <nav class="docs-topnav" aria-label="サイト">
        <a href="getting-started.html">はじめる</a>
        <a href="index.html">ドキュメント</a>
        <a href="${REPO_URL}" target="_blank" rel="noopener noreferrer">GitHub</a>
      </nav>
    </div>
  </header>
  <div class="${shellClass}">
    <aside class="docs-sidebar" aria-label="ドキュメント一覧">
      <details class="docs-menu" open>
        <summary>ドキュメント一覧</summary>
        ${sidebarHtml(page, pages)}
      </details>
    </aside>
    <main class="docs-main" id="main">
      <article class="docs-article">
${article}
      </article>
      <p class="docs-source-link"><a href="${sourceUrl}" target="_blank" rel="noopener noreferrer">外部仕様書の該当箇所を GitHub で見る</a></p>
      ${pagerHtml(page, pages)}
    </main>
    ${toc}  </div>
  <footer class="docs-footer">
    <div class="docs-footer-inner">
      <p>© 2026 ktmage · MIT License</p>
      <p><a href="../">Crystarium サイトへ</a></p>
    </div>
  </footer>
${hasMermaid ? '  <script src="../assets/vendor/mermaid.min.js"></script>\n' : ""}  <script src="${assetUrl("docs.js")}"></script>
</body>
</html>
`;
}

function decodeFragment(fragment) {
  try {
    return decodeURIComponent(fragment);
  } catch (error) {
    return fragment;
  }
}

function validate(renderedPages) {
  const idsByPage = new Map();
  for (const [slug, html] of renderedPages) {
    const ids = new Set();
    const duplicates = new Set();
    for (const match of html.matchAll(/\sid="([^"]+)"/g)) {
      if (ids.has(match[1])) duplicates.add(match[1]);
      ids.add(match[1]);
    }
    if (duplicates.size > 0) {
      throw new Error(`${slug}.html に重複した id があります: ${Array.from(duplicates).join(", ")}`);
    }
    idsByPage.set(slug, ids);
  }

  for (const [slug, html] of renderedPages) {
    const ids = idsByPage.get(slug);
    for (const match of html.matchAll(/<a\s[^>]*href="([^"]*)"/g)) {
      const href = match[1].replace(/&amp;/g, "&");
      if (href.startsWith("#")) {
        const target = decodeFragment(href.slice(1));
        if (!ids.has(target)) {
          throw new Error(`${slug}.html: ページ内リンク先がありません: ${href}`);
        }
        continue;
      }
      const local = href.match(/^([a-z0-9-]+)\.html(?:#(.*))?$/);
      if (local) {
        const targetSlug = local[1];
        if (!renderedPages.has(targetSlug)) {
          throw new Error(`${slug}.html: ドキュメントのリンク先がありません: ${href}`);
        }
        if (local[2] && !idsByPage.get(targetSlug).has(decodeFragment(local[2]))) {
          throw new Error(`${slug}.html: リンク先の見出しがありません: ${href}`);
        }
        continue;
      }
      if (href === "../" || href === "../#top" || /^https?:/i.test(href)) continue;
      throw new Error(`${slug}.html: 解決できないリンクです: ${href}`);
    }
  }
  const home = fs.readFileSync(path.join(ROOT, "site/index.html"), "utf8");
  for (const [, slug, hash] of home.matchAll(/href="docs\/([^"#]+)\.html(?:#([^"]+))?"/g)) {
    if (!idsByPage.has(slug) || (hash && !idsByPage.get(slug).has(decodeFragment(hash)))) {
      throw new Error(`トップページからのリンク先がありません: ${slug}.html`);
    }
  }
}

// These files are checks on the specification, never sources of page content.
function verifyExamplesAndApi(tokens) {
  const code = tokens.filter(t => t.type === "code");
  for (const file of ["examples/clock/moon.pkg", "examples/clock/main.mbt", "examples/reload/main.mbt"]) {
    const example = fs.readFileSync(path.join(ROOT, file), "utf8").trimEnd();
    if (!code.some(t => t.text === example)) throw new Error(`外部仕様書の実行例と一致しません: ${file}`);
  }

  const declarations = code.filter(t => t.lang === "mbti").flatMap(t => t.text.split("\n"));
  const documented = new Set(declarations);
  if (documented.size !== declarations.length) throw new Error("API 宣言が外部仕様書内で重複しています。");
  const readApi = pkg => fs.readFileSync(path.join(ROOT, pkg, "pkg.generated.mbti"), "utf8");
  const rootApi = readApi(".");
  const exports = new Map();
  for (const [, pkg, type] of rootApi.matchAll(/^pub using @(\w+) \{type (\w+)\}/gm)) {
    const dir = pkg === "engine" ? "internal/engine" : `core/${pkg}`;
    if (!exports.has(dir)) exports.set(dir, new Set());
    exports.get(dir).add(type);
  }
  const missing = [];
  for (const pkg of [".", "loader", "extensions/commands", "adapters/async_driver", ...exports.keys()]) {
    const api = pkg === "." ? rootApi : readApi(pkg);
    for (const [signature, owner, name] of api.matchAll(/^pub (?:async )?fn(?:\[.*?\])? (?:(\w+)::)?(\w+)\(.*$/gm)) {
      if (exports.has(pkg) && !exports.get(pkg).has(owner)) continue;
      // Derived traits and operations requiring the non-exported dispatcher are not host/plugin APIs.
      if (/^(?:to_repr|equal|not_equal|compare|lt|le|gt|ge|op_[gl][et]|hash|hash_combine)$/.test(name)) continue;
      if (signature.includes("EventDispatcher")) continue;
      const publicSignature = signature.replace(/@\w+\./g, "");
      if (!documented.delete(publicSignature)) missing.push(publicSignature);
    }
  }
  if (missing.length || documented.size) {
    throw new Error(`外部仕様書と公開 API の差分:\n${missing.map(s => `+ ${s}`).join("\n")}\n${[...documented].map(s => `- ${s}`).join("\n")}`);
  }
}

function main() {
  const args = process.argv.slice(2);
  const check = args.includes("--check");
  const fromLocal = args.includes("--from-local");
  if (args.length > 1 || (args.length && !check && !fromLocal)) {
    throw new Error("Usage: node tools/build_docs.js [--check | --from-local]");
  }
  const spec = fs.readFileSync(fromLocal ? LOCAL_SPEC : SPEC, "utf8");
  if (!fromLocal && fs.existsSync(LOCAL_SPEC) && fs.readFileSync(LOCAL_SPEC, "utf8") !== spec) {
    throw new Error("ローカルの外部仕様書と docs/external-spec.md が異なります。差分を確認してから --from-local で反映してください。");
  }
  const manifest = JSON.parse(fs.readFileSync(path.join(DOCS_DIR, "manifest.json"), "utf8"));
  const tokens = marked.lexer(spec);
  const { pages, anchors } = splitSpec(tokens, manifest.pages);
  verifyExamplesAndApi(tokens);
  const renderedPages = new Map();
  for (const page of pages) {
    renderedPages.set(page.slug, pageHtml(page, pages, renderMarkdown(page, anchors)));
  }
  validate(renderedPages);
  const output = new Map(pages.map(page => [docsUrlFor(page), renderedPages.get(page.slug)]));

  if (check) {
    const problems = [];
    for (const [file, html] of output) {
      const target = path.join(OUT_DIR, file);
      if (!fs.existsSync(target)) {
        problems.push(`未生成: site/docs/${file}`);
      } else if (fs.readFileSync(target, "utf8") !== html) {
        problems.push(`最新ではありません: site/docs/${file}`);
      }
    }
    for (const file of fs.readdirSync(OUT_DIR, { withFileTypes: true })) {
      if (!file.isFile() || !output.has(file.name)) {
        problems.push(`生成対象外のファイル: site/docs/${file.name}`);
      }
    }
    if (problems.length > 0) {
      throw new Error(`ドキュメントの生成結果が最新ではありません。\n  ${problems.join("\n  ")}`);
    }
    console.log(`ドキュメントは最新です（${pages.length}ページ）。`);
    return;
  }

  if (fromLocal) fs.writeFileSync(SPEC, spec);
  fs.mkdirSync(OUT_DIR, { recursive: true });
  for (const [file, html] of output) {
    fs.writeFileSync(path.join(OUT_DIR, file), html);
  }
  console.log(`ドキュメントを生成しました: site/docs（${pages.length}ページ）。`);
}

main();
