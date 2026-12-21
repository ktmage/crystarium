#!/usr/bin/env node
"use strict";

const fs = require("fs");
const path = require("path");
const crypto = require("crypto");
const { isDeepStrictEqual } = require("node:util");
const { Marked } = require("./vendor/marked.cjs");

const ROOT = path.resolve(__dirname, "..");
const DOCS_DIR = path.join(ROOT, "docs");
const OUT_DIR = path.join(ROOT, "site", "docs");
const LOCAL_SPEC = path.join(ROOT, ".docs/crystarium/local/外部仕様書_Crystarium.md");
const REPO_URL = "https://github.com/ktmage/crystarium";
const BRANCH = "main";
const DOCS_URL = "https://ktmage.github.io/crystarium/docs/";

const JA = {
  lang: "ja", label: "日本語", dir: "", root: "../",
  source: "external-spec.md", title: "外部仕様書_Crystarium",
  groups: { intro: "はじめに", api: "公開 API", integrations: "拡張と連携", behavior: "動作と制約" },
  skip: "本文へスキップ", home: "Crystarium ホーム", nav: "サイト", start: "はじめる",
  docs: "ドキュメント", menu: "ドキュメント一覧", toc: "このページの目次",
  pager: "ドキュメントの移動", prev: "前へ", next: "次へ",
  viewSource: "外部仕様書の該当箇所を GitHub で見る", site: "Crystarium サイトへ",
};
const EN = {
  lang: "en", label: "English", dir: "en/", root: "../../",
  source: "external-spec.en.md", title: "Crystarium external specification",
  groups: { intro: "Introduction", api: "Public API", integrations: "Extensions and integrations", behavior: "Behavior and limits" },
  skip: "Skip to content", home: "Crystarium home", nav: "Site", start: "Get started",
  docs: "Documentation", menu: "Browse documentation", toc: "On this page",
  pager: "Documentation navigation", prev: "Previous", next: "Next",
  viewSource: "View this section on GitHub", site: "Back to the Crystarium website",
};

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

function assetUrl(ui, file) {
  const hash = crypto
    .createHash("sha256")
    .update(fs.readFileSync(path.join(ROOT, "site/assets", file)))
    .digest("hex")
    .slice(0, 10);
  return `${ui.root}assets/${file}?v=${hash}`;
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

function splitSpec(tokens, layout, ui) {
  const pages = [];
  const slugs = new Set();
  const anchors = new Map();
  if (tokens[0]?.type !== "heading" || tokens[0].depth !== 1 || tokens[0].text !== ui.title) {
    throw new Error(`${ui.source}: Crystarium の外部仕様書を指定してください。`);
  }
  for (const token of tokens.slice(1)) {
    if (token.type === "heading" && token.depth === 1) throw new Error("文書タイトルが複数あります。");
    if (token.type === "heading" && token.depth === 2) {
      const entry = layout[pages.length];
      if (entry?.section?.[ui.lang] !== token.text || Object.keys(entry).some(k => !["slug", "section", "group"].includes(k))) {
        throw new Error(`${ui.source} の節と manifest.json が一致しません: ${token.text}`);
      }
      const { slug, group } = entry;
      if (!/^[a-z0-9-]+$/.test(slug) || slugs.has(slug) || (!pages.length && slug !== "index")) {
        throw new Error(`出力先が不正または重複しています: ${slug}`);
      }
      if (group && !Object.hasOwn(ui.groups, group)) throw new Error(`不明なナビゲーション分類: ${group}`);
      slugs.add(slug);
      pages.push({ slug, group: ui.groups[group], title: token.text, tokens: [], headings: [], ids: [], links: [] });
    }
    if (pages.length) pages.at(-1).tokens.push(token);
    else if (token.type !== "space") throw new Error("本文は ## の節の中に置いてください。");
  }
  if (!pages.length || pages.length !== layout.length) throw new Error("公開する節の数が一致しません。");

  for (const page of pages) {
    function register(id, depth = 0) {
      if (!id || anchors.has(id)) throw new Error(`外部仕様書の見出し・id が不正または重複しています: ${id}`);
      anchors.set(id, { page, index: page.ids.length });
      page.ids.push({ id, depth });
    }
    marked.walkTokens(page.tokens, token => {
      if (token.type === "heading") {
        const id = slugify(token.text);
        register(id, token.depth);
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
  for (const page of pages) page.article = renderMarkdown(page, anchors);
  return { ui, pages };
}

function renderMarkdown(page, anchors) {
  marked.walkTokens(page.tokens, token => {
    if (token.type !== "link" && token.type !== "image") return;
    const href = decodeFragment(token.href);
    if (href.startsWith("#")) {
      const target = anchors.get(href.slice(1));
      if (!target) throw new Error(`${page.title}: 参照する節がありません: ${href}`);
      page.links.push(`${target.page.slug}#${target.index}`);
      token.href = (target.page === page ? "" : docsUrlFor(target.page)) + href;
    } else if (!/^https?:\/\//i.test(href) || /\/(?:requirements|internal-spec|design-decisions)\.(?:md|html)\b/i.test(href)) {
      throw new Error(`${page.title}: 公開対象外のリンクです: ${href}`);
    } else {
      page.links.push(href);
    }
  });
  return marked.parser(page.tokens);
}

function sidebarHtml(page, pages, ui) {
  let html = `<nav class="docs-nav" aria-label="${ui.docs}">\n`;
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

function tocHtml(headings, ui) {
  if (headings.length === 0) return "";
  let html = `<aside class="docs-toc" aria-label="${ui.toc}">\n<nav class="docs-toc-nav" aria-label="${ui.toc}">\n<p class="docs-toc-title">${ui.toc}</p>\n`;
  for (const heading of headings) {
    html += `<a class="docs-toc-link docs-toc-link--h${heading.level}" href="#${escapeHtml(heading.id)}">${escapeHtml(heading.text)}</a>\n`;
  }
  html += "</nav>\n</aside>\n";
  return html;
}

function pagerHtml(page, pages, ui) {
  const index = pages.findIndex((entry) => entry.slug === page.slug);
  const previous = index > 0 ? pages[index - 1] : null;
  const next = index >= 0 && index < pages.length - 1 ? pages[index + 1] : null;
  if (!previous && !next) return "";
  let html = `<nav class="docs-pager" aria-label="${ui.pager}">\n`;
  if (previous) {
    html += `<a class="docs-pager-link" href="${docsUrlFor(previous)}"><span class="docs-pager-label">${ui.prev}</span><span class="docs-pager-title">${escapeHtml(previous.title)}</span></a>\n`;
  } else {
    html += '<span class="docs-pager-spacer"></span>\n';
  }
  if (next) {
    html += `<a class="docs-pager-link docs-pager-link--next" href="${docsUrlFor(next)}"><span class="docs-pager-label">${ui.next}</span><span class="docs-pager-title">${escapeHtml(next.title)}</span></a>\n`;
  }
  html += "</nav>\n";
  return html;
}

function pageHtml(index, { ui, pages }, alternate) {
  const page = pages[index];
  const article = page.article;
  const title = page.slug === "index" ? `${ui.docs} — Crystarium` : `${page.title} — Crystarium Docs`;
  const hasMermaid = article.includes('class="mermaid"');
  const file = page.slug === "index" ? "" : docsUrlFor(page);
  const home = `${ui.root}index.html?lang=${ui.lang}`;
  const toc = tocHtml(page.headings, ui);
  const shellClass = toc ? "docs-shell" : "docs-shell docs-shell--no-toc";
  const sourceUrl = `${REPO_URL}/blob/${BRANCH}/docs/${ui.source}#${slugify(page.title)}`;
  const alt = alternate.ui;
  const altHref = path.posix.relative(ui.dir || ".", alt.dir + docsUrlFor(page));
  const altIds = alternate.pages[index].ids;
  const fragments = page.ids.map(({ id }, i) => [id, altIds[i].id]);

  return `<!DOCTYPE html>
<html lang="${ui.lang}">
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width, initial-scale=1">
  <title>${escapeHtml(title)}</title>
  <meta name="description" content="${escapeHtml(page.description)}">
  <meta name="theme-color" content="#050505">
  <meta name="color-scheme" content="dark">
  <link rel="canonical" href="${DOCS_URL}${ui.dir}${file}">
  <link rel="alternate" hreflang="ja" href="${DOCS_URL}${JA.dir}${file}">
  <link rel="alternate" hreflang="en" href="${DOCS_URL}${EN.dir}${file}">
  <link rel="icon" href="${ui.root}assets/favicon.svg" type="image/svg+xml">
  <link rel="stylesheet" href="${assetUrl(ui, "style.css")}">
  <link rel="stylesheet" href="${assetUrl(ui, "docs.css")}">
</head>
<body class="docs-page">
  <a class="skip-link" href="#main">${ui.skip}</a>
  <header class="docs-topbar">
    <div class="docs-topbar-inner">
      <a class="docs-brand" href="${home}#top" aria-label="${ui.home}">
        <img src="${ui.root}assets/logo-mark-dark.svg" width="28" height="28" alt="">
        <span class="docs-brand-name">CRYSTARIUM</span>
        <span class="docs-brand-sub">Docs</span>
      </a>
      <nav class="docs-topnav" aria-label="${ui.nav}">
        <a href="getting-started.html">${ui.start}</a>
        <a href="index.html">${ui.docs}</a>
        <a href="${REPO_URL}" target="_blank" rel="noopener noreferrer">GitHub</a>
        <a class="docs-language" href="${altHref}" lang="${alt.lang}" hreflang="${alt.lang}" data-fragments="${escapeHtml(JSON.stringify(fragments))}">
          <svg class="icon" viewBox="0 0 24 24" aria-hidden="true">
            <circle cx="12" cy="12" r="9"/><path d="M3 12h18"/>
            <path d="M12 3c2.5 2.6 3.8 5.6 3.8 9s-1.3 6.4-3.8 9c-2.5-2.6-3.8-5.6-3.8-9S9.5 5.6 12 3z"/>
          </svg>
          ${alt.label}
        </a>
      </nav>
    </div>
  </header>
  <div class="${shellClass}">
    <aside class="docs-sidebar" aria-label="${ui.menu}">
      <details class="docs-menu" open>
        <summary>${ui.menu}</summary>
        ${sidebarHtml(page, pages, ui)}
      </details>
    </aside>
    <main class="docs-main" id="main">
      <article class="docs-article">
${article}
      </article>
      <p class="docs-source-link"><a href="${sourceUrl}" target="_blank" rel="noopener noreferrer">${ui.viewSource}</a></p>
      ${pagerHtml(page, pages, ui)}
    </main>
    ${toc}  </div>
  <footer class="docs-footer">
    <div class="docs-footer-inner">
      <p>© 2026 ktmage · MIT License</p>
      <p><a href="${home}">${ui.site}</a></p>
    </div>
  </footer>
${hasMermaid ? `  <script src="${ui.root}assets/vendor/mermaid.min.js"></script>\n` : ""}  <script src="${assetUrl(ui, "docs.js")}"></script>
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

function validate(output) {
  const idsByPage = new Map();
  for (const [file, html] of output) {
    const ids = new Set();
    const duplicates = new Set();
    for (const match of html.matchAll(/\sid="([^"]+)"/g)) {
      if (ids.has(match[1])) duplicates.add(match[1]);
      ids.add(match[1]);
    }
    if (duplicates.size > 0) {
      throw new Error(`${file} に重複した id があります: ${Array.from(duplicates).join(", ")}`);
    }
    idsByPage.set(file, ids);
  }

  function checkLink(from, target, hash) {
    const ids = idsByPage.get(target);
    if (!ids) throw new Error(`${from}: ドキュメントのリンク先がありません: ${target}`);
    if (hash && !ids.has(decodeFragment(hash))) {
      throw new Error(`${from}: リンク先の見出しがありません: ${target}#${hash}`);
    }
  }

  for (const [file, html] of output) {
    const dir = path.posix.dirname(file);
    const ui = dir === "." ? JA : EN;
    for (const match of html.matchAll(/<a\s[^>]*href="([^"]*)"/g)) {
      const href = match[1].replace(/&amp;/g, "&");
      const home = `${ui.root}index.html?lang=${ui.lang}`;
      if (href === home || href === `${home}#top` || /^https?:/i.test(href)) continue;
      const [target, hash] = href.split("#");
      checkLink(file, target ? path.posix.join(dir, target) : file, hash);
    }
  }
  const home = fs.readFileSync(path.join(ROOT, "site/index.html"), "utf8");
  for (const [tag, file, hash] of home.matchAll(/<a\b[^>]*\shref="docs\/([^"#]+)(?:#([^"]+))?"[^>]*>/g)) {
    const en = tag.match(/data-href-en="docs\/([^"#]+)(?:#([^"]+))?"/);
    if (!en || en[1] !== EN.dir + file || Boolean(en[2]) !== Boolean(hash)) {
      throw new Error(`トップページから英語版へのリンクが一致しません: ${file}`);
    }
    checkLink("site/index.html", file, hash);
    checkLink("site/index.html", en[1], en[2]);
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

// Keep heading/anchor order in sync so switching languages preserves deep links.
function structure(page) {
  return page.tokens.filter(t => t.type !== "space").map(t => {
    if (t.type === "heading") return [t.type, t.depth];
    if (t.type === "table") return [t.type, t.header.length, t.rows.length];
    if (t.type === "list") return [t.type, t.items.length];
    if (t.type === "code") {
      if (t.lang === "mermaid") return [t.type, t.lang];
      const text = t.lang === "moonbit" ? t.text.replace(/^[ \t]*\/\/.*$/gm, "") : t.text;
      return [t.type, t.lang, text];
    }
    return t.type;
  });
}

function build(manifest, spec, translation) {
  function parse(ui, text) {
    const tokens = marked.lexer(text);
    const book = splitSpec(tokens, manifest.pages, ui);
    verifyExamplesAndApi(tokens);
    return book;
  }
  const ja = parse(JA, spec);
  const en = parse(EN, translation);
  const output = new Map();
  for (const [i, page] of ja.pages.entries()) {
    const translated = en.pages[i];
    if (!isDeepStrictEqual(page.ids.map(a => a.depth), translated.ids.map(a => a.depth)) ||
        !isDeepStrictEqual(structure(page), structure(translated))) {
      throw new Error(`${page.slug}: 日英の見出し・アンカー・本文構造・コード例が一致しません。`);
    }
    if (!isDeepStrictEqual(page.links.sort(), translated.links.sort())) {
      throw new Error(`${page.slug}: 日英のリンク先が一致しません。`);
    }
    output.set(JA.dir + docsUrlFor(page), pageHtml(i, ja, en));
    output.set(EN.dir + docsUrlFor(page), pageHtml(i, en, ja));
  }
  validate(output);
  return output;
}

function main() {
  const args = process.argv.slice(2);
  const check = args.includes("--check");
  const fromLocal = args.includes("--from-local");
  if (args.length > 1 || (args.length && !check && !fromLocal)) {
    throw new Error("Usage: node tools/build_docs.js [--check | --from-local]");
  }
  const snapshot = path.join(DOCS_DIR, JA.source);
  const spec = fs.readFileSync(fromLocal ? LOCAL_SPEC : snapshot, "utf8");
  if (!fromLocal && fs.existsSync(LOCAL_SPEC) && fs.readFileSync(LOCAL_SPEC, "utf8") !== spec) {
    throw new Error("ローカルの外部仕様書と docs/external-spec.md が異なります。差分を確認してから --from-local で反映してください。");
  }
  const manifest = JSON.parse(fs.readFileSync(path.join(DOCS_DIR, "manifest.json"), "utf8"));
  const translation = fs.readFileSync(path.join(DOCS_DIR, EN.source), "utf8");
  const output = build(manifest, spec, translation);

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
    for (const file of fs.readdirSync(OUT_DIR, { recursive: true, withFileTypes: true })) {
      const name = path.relative(OUT_DIR, path.join(file.parentPath, file.name)).split(path.sep).join("/");
      if (file.isDirectory() && `${name}/` === EN.dir) continue;
      if (!file.isFile() || !output.has(name)) {
        problems.push(`生成対象外のファイル: site/docs/${name}`);
      }
    }
    if (problems.length > 0) {
      throw new Error(`ドキュメントの生成結果が最新ではありません。\n  ${problems.join("\n  ")}`);
    }
    console.log(`ドキュメントは最新です（日英計${output.size}ページ）。`);
    return;
  }

  if (fromLocal) fs.writeFileSync(snapshot, spec);
  fs.mkdirSync(path.join(OUT_DIR, EN.dir), { recursive: true });
  for (const [file, html] of output) {
    fs.writeFileSync(path.join(OUT_DIR, file), html);
  }
  console.log(`ドキュメントを生成しました: site/docs（日英計${output.size}ページ）。`);
}

main();
