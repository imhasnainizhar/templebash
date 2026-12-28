// contact sheets: node sheet.mjs <out.png> <render-theme|own> <filter: theme name|all> [scale] [ids comma list]
// Renders pieces/*.json in the preview's palette and font stack (JetBrains Mono first, like the preview).
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { createRequire } from "node:module";
const require = createRequire("/opt/node-tools/node_modules/");
let chromium;
try { ({ chromium } = require("playwright")); } catch { ({ chromium } = await import("playwright")); }
const here = path.dirname(fileURLToPath(import.meta.url));
const [out, renderTheme = "own", filter = "all", scaleArg = "1", idsArg = ""] = process.argv.slice(2);
const PAL = JSON.parse(fs.readFileSync(path.join(here, "..", "palettes.json"), "utf8"));
const idx = JSON.parse(fs.readFileSync(path.join(here, "..", "index.json"), "utf8"));
let pieces = idx.pieces.map((p) => JSON.parse(fs.readFileSync(path.join(here, "..", p.file), "utf8")));
if (filter !== "all") pieces = pieces.filter((p) => p.theme === filter);
if (idsArg) pieces = pieces.filter((p) => idsArg.split(",").includes(p.id));
const ROLE = { t: "fg", d: "dim", f: "faint", a: "acc", r: "red", g: "green", y: "yellow", b: "blue", m: "magenta", c: "cyan" };
const esc = (c) => (c === "&" ? "&amp;" : c === "<" ? "&lt;" : c === ">" ? "&gt;" : c);
function body(p) {
  let h = "";
  p.lines.forEach((ln, y) => {
    const rl = p.roles[y];
    let cur = null, run = "";
    const flush = () => { if (run) h += cur ? `<span style="color:var(--${ROLE[cur]})">${run}</span>` : run; run = ""; };
    for (let x = 0; x < ln.length; x++) {
      const ch = ln[x], r = rl[x] === "." ? null : rl[x];
      if (r !== cur) { flush(); cur = r; }
      const cp = ch.codePointAt(0);
      run += cp >= 0x2800 && cp <= 0x28ff ? `<i>${ch}</i>` : esc(ch);
    }
    flush();
    h += "\n";
  });
  return h;
}
const themeOf = (p) => (renderTheme === "own" ? (PAL[p.theme] ? p.theme : "midnight") : renderTheme);
const vars = (t) => Object.entries(PAL[t]).filter(([k]) => k !== "light" && k !== "name").map(([k, v]) => `--${k}:${v}`).join(";");
const cards = pieces.map((p) => {
  const t = themeOf(p);
  return `<section style="${vars(t)};background:var(--bg);color:var(--fg)"><div class="lab">${p.id}  ·  ${p.size} ${p.columns}x${p.rows}  ·  ${p.technique}  ·  ${t}</div><pre>${body(p)}</pre></section>`;
}).join("");
const page = `<!doctype html><meta charset=utf-8><style>
body{margin:0;background:#202020;padding:10px;display:flex;flex-wrap:wrap;gap:10px;align-items:flex-start}
section{padding:8px 10px;border:1px solid #444}
.lab{font:11px/14px "JetBrains Mono",monospace;opacity:.7;margin-bottom:6px;white-space:pre}
pre{margin:0;font:14px/16px "JetBrains Mono",ui-monospace,"DejaVu Sans Mono",monospace;white-space:pre;font-variant-ligatures:none;letter-spacing:0;tab-size:1}
pre i{font-style:normal;display:inline-block;width:1ch;overflow:hidden;vertical-align:top;height:16px}
</style><body style="zoom:${scaleArg}">${cards}</body>`;
const browser = await chromium.launch();
const pg = await browser.newPage({ viewport: { width: 1900, height: 900 } });
await pg.setContent(page);
await pg.evaluate(() => document.fonts.ready);
await pg.screenshot({ path: out, fullPage: true });
const fam = await pg.evaluate(() => { const c = document.createElement("canvas").getContext("2d"); c.font = '14px "JetBrains Mono"'; return document.fonts.check('14px "JetBrains Mono"'); });
console.log("font JetBrains Mono available:", fam, "pieces:", pieces.length);
await browser.close();
