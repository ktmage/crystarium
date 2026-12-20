#!/usr/bin/env node
"use strict";

const fs = require("fs");
const path = require("path");
const { Marked } = require("./vendor/marked.cjs");

const ROOT = path.resolve(__dirname, "..");
const DOCS_DIR = path.join(ROOT, "docs");
const OUT_DIR = path.join(ROOT, "site", "docs");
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

function uniqueId(base, used) {
  let candidate = base || "section";
  let index = 1;
  while (used.has(candidate)) {
    candidate = `${base || "section"}-${index}`;
    index += 1;
  }
  used.add(candidate);
  return candidate;
}

function readManifest() {
  const manifest = JSON.parse(fs.readFileSync(path.join(DOCS_DIR, "manifest.json"), "utf8"));
  return manifest.pages
    .slice()
    .sort((a, b) => a.order - b.order)
    .map((page) => ({
      ...page,
      source: path.join(DOCS_DIR, page.file),
    }));
}

function docsUrlFor(page) {
  return `${page.slug}.html`;
}

function githubUrl(relativePath, isDirectory, hash) {
  const encoded = relativePath
    .split("/")
    .filter((part) => part.length > 0)
    .map((part) => encodeURIComponent(part))
    .join("/");
  const kind = isDirectory ? "tree" : "blob";
  return `${REPO_URL}/${kind}/${BRANCH}/${encoded}${hash ? `#${hash}` : ""}`;
}

function resolveHref(href, sourceFile, pagesByFile) {
  if (
    href === "" ||
    href.startsWith("#") ||
    /^(?:https?:|mailto:|tel:|data:|\/\/)/i.test(href)
  ) {
    return href;
  }

  const hashIndex = href.indexOf("#");
  const base = hashIndex >= 0 ? href.slice(0, hashIndex) : href;
  const hash = hashIndex >= 0 ? href.slice(hashIndex + 1) : "";
  if (base === "") return href;

  const absolute = path.resolve(path.dirname(sourceFile), base);
  const relativeToRepo = path.relative(ROOT, absolute).split(path.sep).join("/");
  if (relativeToRepo.startsWith("..")) {
    throw new Error(`ドキュメントのリンクがリポジトリの外を指しています: ${href}`);
  }

  if (base.endsWith(".md")) {
    const relativeToDocs = path.relative(DOCS_DIR, absolute).split(path.sep).join("/");
    const target = pagesByFile.get(relativeToDocs);
    if (target) {
      return `${docsUrlFor(target)}${hash ? `#${hash}` : ""}`;
    }
    if (!fs.existsSync(absolute)) {
      throw new Error(`リンク先の Markdown が見つかりません: ${href}`);
    }
    return githubUrl(relativeToRepo, false, hash);
  }

  if (!fs.existsSync(absolute)) {
    throw new Error(`リンク先が見つかりません: ${href}`);
  }
  const isDirectory = base.endsWith("/") || fs.statSync(absolute).isDirectory();
  return githubUrl(relativeToRepo, isDirectory, hash);
}

function renderMarkdown(source, page, pagesByFile) {
  const usedIds = new Set();
  const sourceText = fs.readFileSync(source, "utf8");
  for (const match of sourceText.matchAll(/<a\s+id="([^"]+)"/g)) {
    usedIds.add(match[1]);
  }

  const headings = [];
  const marked = new Marked({ gfm: true });
  marked.use({
    walkTokens(token) {
      if (token.type === "link") {
        token.href = resolveHref(token.href, source, pagesByFile);
      }
    },
    renderer: {
      heading(token) {
        const text = token.text;
        const id = uniqueId(slugify(text), usedIds);
        if (token.depth >= 2 && token.depth <= 3) {
          headings.push({
            level: token.depth,
            id,
            text: text.replace(/<[^>]*>/g, "").replace(/[`*~]/g, ""),
          });
        }
        let inner = text;
        try {
          inner = this.parser.parseInline(token.tokens);
        } catch (error) {
          inner = escapeHtml(text);
        }
        return `<h${token.depth} id="${escapeHtml(id)}">${inner}</h${token.depth}>\n`;
      },
      code(token) {
        if (token.lang === "mermaid") {
          return `<pre class="mermaid">${escapeHtml(token.text)}</pre>\n`;
        }
        return false;
      },
    },
  });

  return { html: marked.parse(sourceText), headings };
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

function pageHtml(page, pages, rendered) {
  const title = page.slug === "index" ? "ドキュメント — Crystarium" : `${page.title} — Crystarium Docs`;
  const description = page.description || "Crystarium のドキュメント";
  const hasMermaid = rendered.html.includes('class="mermaid"');
  const canonical = page.slug === "index"
    ? "https://ktmage.github.io/crystarium/docs/"
    : `https://ktmage.github.io/crystarium/docs/${page.slug}.html`;
  const toc = tocHtml(rendered.headings);
  const shellClass = toc ? "docs-shell" : "docs-shell docs-shell--no-toc";
  const sourceUrl = `${REPO_URL}/blob/${BRANCH}/docs/${page.file}`;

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
  <link rel="stylesheet" href="../assets/style.css">
  <link rel="stylesheet" href="../assets/docs.css">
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
        <a href="../#start">はじめる</a>
        <a href="index.html">ドキュメント</a>
        <a href="${REPO_URL}" target="_blank" rel="noopener noreferrer">GitHub</a>
      </nav>
    </div>
  </header>
  <div class="${shellClass}">
    <aside class="docs-sidebar" aria-label="ドキュメント一覧">
      ${sidebarHtml(page, pages)}
    </aside>
    <main class="docs-main" id="main">
      <article class="docs-article">
${rendered.html}
      </article>
      <p class="docs-source-link"><a href="${sourceUrl}" target="_blank" rel="noopener noreferrer">このページの Markdown を GitHub で見る</a></p>
      ${pagerHtml(page, pages)}
    </main>
    ${toc}  </div>
  <footer class="docs-footer">
    <div class="docs-footer-inner">
      <p>© 2026 ktmage · MIT License</p>
      <p><a href="../">Crystarium サイトへ</a></p>
    </div>
  </footer>
${hasMermaid ? '  <script src="../assets/vendor/mermaid.min.js"></script>\n  <script src="../assets/docs.js"></script>\n' : ""}</body>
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
  for (const [slug, page] of renderedPages) {
    const ids = new Set();
    const duplicates = new Set();
    for (const match of page.html.matchAll(/\sid="([^"]+)"/g)) {
      if (ids.has(match[1])) duplicates.add(match[1]);
      ids.add(match[1]);
    }
    if (duplicates.size > 0) {
      throw new Error(`${slug}.html に重複した id があります: ${Array.from(duplicates).join(", ")}`);
    }
    idsByPage.set(slug, ids);
  }

  for (const [slug, page] of renderedPages) {
    const ids = idsByPage.get(slug);
    for (const match of page.html.matchAll(/<a\s[^>]*href="([^"]*)"/g)) {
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
      if (/^(?:https?:|mailto:|tel:|\/\/)/i.test(href)) continue;
      throw new Error(`${slug}.html: 解決できないリンクです: ${href}`);
    }
  }
}

function main() {
  const check = process.argv.includes("--check");
  const pages = readManifest();
  const pagesByFile = new Map(pages.map((page) => [page.file, page]));

  const renderedPages = new Map();
  const headings = new Map();
  for (const page of pages) {
    const rendered = renderMarkdown(page.source, page, pagesByFile);
    renderedPages.set(page.slug, rendered);
    headings.set(page.slug, rendered.headings);
  }
  validate(renderedPages);

  const output = new Map();
  for (const page of pages) {
    const rendered = renderedPages.get(page.slug);
    output.set(`${page.slug}.html`, pageHtml(page, pages, rendered));
  }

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
      if (file.isFile() && file.name.endsWith(".html") && !output.has(file.name)) {
        problems.push(`生成対象外のファイル: site/docs/${file.name}`);
      }
    }
    if (problems.length > 0) {
      throw new Error(`ドキュメントの生成結果が最新ではありません。\n  ${problems.join("\n  ")}`);
    }
    console.log(`ドキュメントは最新です（${pages.length}ページ）。`);
    return;
  }

  fs.mkdirSync(OUT_DIR, { recursive: true });
  for (const file of fs.readdirSync(OUT_DIR, { withFileTypes: true })) {
    if (file.isFile() && file.name.endsWith(".html")) {
      fs.rmSync(path.join(OUT_DIR, file.name));
    }
  }
  for (const [file, html] of output) {
    fs.writeFileSync(path.join(OUT_DIR, file), html);
  }
  console.log(`ドキュメントを生成しました: site/docs（${pages.length}ページ）。`);
}

main();
