#!/usr/bin/env node
/** Render one or many execution-plan HTML pages from JSON. */
import fs from "node:fs";
import path from "node:path";

const ROOT = path.dirname(new URL(import.meta.url).pathname);

function esc(s) {
  return String(s ?? "")
    .replaceAll("&", "&amp;")
    .replaceAll("<", "&lt;")
    .replaceAll(">", "&gt;")
    .replaceAll('"', "&quot;");
}

function list(items) {
  if (!items?.length) return "<p>—</p>";
  return `<ul>${items.map((x) => `<li>${esc(x)}</li>`).join("")}</ul>`;
}

function page(item, indexMeta) {
  const prev = indexMeta.prev;
  const next = indexMeta.next;
  const verdictClass =
    item.designer?.verdict === "GO"
      ? "go"
      : item.designer?.verdict === "CUT"
        ? "cut"
        : "hold";
  return `<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="utf-8" />
<meta name="viewport" content="width=device-width, initial-scale=1" />
<title>${esc(item.id)} · ${esc(item.title)} — Strivon execution plan</title>
<link rel="stylesheet" href="./_shared.css" />
</head>
<body>
<div class="wrap">
  <div class="topnav">
    <a href="./index.html">← All plans</a>
    <span>
      ${prev ? `<a href="./${prev}">← prev</a>` : `<span></span>`}
      ·
      ${next ? `<a href="./${next}">next →</a>` : `<span></span>`}
    </span>
  </div>

  <p class="eyebrow">Strivon · execution plan · ${esc(item.id)}</p>
  <h1>${esc(item.title)}</h1>
  <p class="lede">${esc(item.oneLiner)}</p>
  <div class="meta">
    <span class="tag ${esc(item.priority)}">${esc(item.priority)}</span>
    <span class="pill">${esc(item.section)}</span>
    <span class="tag ${verdictClass}">${esc(item.designer?.verdict ?? "?")}</span>
    <span class="pill">PoC plan</span>
  </div>

  <section class="role">
    <h2><span class="who">01 · Researcher</span> What is true today</h2>
    <p>${esc(item.research?.today)}</p>
    ${list(item.research?.refs)}
    <p><strong>Prior art:</strong> ${esc(item.research?.competitors)}</p>
  </section>

  <section class="role">
    <h2><span class="who">02 · Architect</span> Approach</h2>
    <p>${esc(item.architect?.approach)}</p>
    <div class="grid2" style="margin-top:0.75rem">
      <div class="pro"><h3>Pros</h3>${list(item.architect?.pros)}</div>
      <div class="con"><h3>Cons</h3>${list(item.architect?.cons)}</div>
    </div>
    <p style="margin-top:0.75rem"><strong>Likely files:</strong></p>
    ${list(item.architect?.files)}
  </section>

  <section class="role">
    <h2><span class="who">03 · Product designer</span> Judgment</h2>
    <div class="verdict">
      <strong>Verdict: ${esc(item.designer?.verdict)}</strong> — ${esc(item.designer?.why)}
    </div>
    <p><strong>PoC scope:</strong> ${esc(item.designer?.scope)}</p>
    <p><strong>Risks:</strong></p>
    ${list(item.designer?.risks)}
  </section>

  <section class="role">
    <h2><span class="who">04 · Brand</span> Strivon-shaped change</h2>
    <p><strong>Eyebrow:</strong> ${esc(item.brand?.uiCopy?.eyebrow)}</p>
    <p><strong>Headline:</strong> ${esc(item.brand?.uiCopy?.headline)}</p>
    <p><strong>Support:</strong> ${esc(item.brand?.uiCopy?.support)}</p>
    <p><strong>CTA:</strong> ${esc(item.brand?.uiCopy?.cta)}</p>
    <p><strong>Visual:</strong> ${esc(item.brand?.visualNotes)}</p>
    <div class="poc"><span class="label">PoC sketch</span>${esc(item.brand?.pocSketch)}</div>
  </section>

  <section class="role">
    <h2><span class="who">05 · Execution</span> Plan + done-when</h2>
    <p><strong>PoC proves:</strong> ${esc(item.execution?.pocDefinition)}</p>
    <ol class="steps">
      ${(item.execution?.steps ?? [])
        .map(
          (s, i) =>
            `<li><span class="n">${String(i + 1).padStart(2, "0")}</span><p>${esc(s)}</p></li>`,
        )
        .join("")}
    </ol>
    <div class="verdict" style="margin-top:0.85rem">
      <strong>Done when:</strong> ${esc(item.execution?.doneWhen)}
    </div>
  </section>

  <footer>
    Strivon execution plan · cream/copper · serial review pipeline<br />
    Source one-liner list: ../strivon-coolify-improvements.html
  </footer>
</div>
</body>
</html>
`;
}

function hub(items) {
  const rows = items
    .map(
      (it) => `      <li><a href="./${it.id}-${it.slug}.html">
        <span class="n">${esc(it.id)}</span>
        <span class="t">${esc(it.title)} — ${esc(it.oneLiner)}</span>
        <span class="tag ${esc(it.priority)}">${esc(it.priority)}</span>
      </a></li>`,
    )
    .join("\n");
  return `<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="utf-8" />
<meta name="viewport" content="width=device-width, initial-scale=1" />
<title>Strivon — 60 execution plans</title>
<link rel="stylesheet" href="./_shared.css" />
</head>
<body>
<div class="wrap">
  <p class="eyebrow">Strivon · plans &amp; PoCs</p>
  <h1>Sixty execution plans</h1>
  <p class="lede">Each page ran Researcher → Architect (pros/cons) → Product designer verdict → Brand alignment. Coolify-first self-host path.</p>
  <div class="meta">
    <span class="pill">${items.length} plans</span>
    <span class="pill">serial pipeline</span>
    <span class="pill">cream / copper</span>
  </div>
  <ul class="hub-grid">
${rows}
  </ul>
  <footer>output/execution-plans · from strivon-coolify-improvements.html</footer>
</div>
</body>
</html>
`;
}

const inputPath = process.argv[2];
if (!inputPath) {
  console.error("Usage: node _render.mjs <items.json>");
  process.exit(1);
}

const allPath = path.resolve(inputPath);
const items = JSON.parse(fs.readFileSync(allPath, "utf8"));
if (!Array.isArray(items)) throw new Error("JSON must be an array");

items.sort((a, b) => String(a.id).localeCompare(String(b.id)));

for (let i = 0; i < items.length; i++) {
  const it = items[i];
  const file = `${it.id}-${it.slug}.html`;
  const prev = i > 0 ? `${items[i - 1].id}-${items[i - 1].slug}.html` : null;
  const next =
    i < items.length - 1
      ? `${items[i + 1].id}-${items[i + 1].slug}.html`
      : null;
  fs.writeFileSync(path.join(ROOT, file), page(it, { prev, next }));
  console.log("wrote", file);
}

fs.writeFileSync(path.join(ROOT, "index.html"), hub(items));
console.log("wrote index.html", items.length);
