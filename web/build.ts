import { readdir } from "node:fs/promises";

// Builds the frontend into web/dist: hashed files under assets/, index.html for the team app and
// status.html for the public pages, which share the core in a chunk. Monita embeds the folder
// (src/platform/spa.rs): /status/ paths get status.html, every other page path index.html.

// MONITA_BASE builds the online demo instead: the same app under a path such as /monita/demo, in
// dist-demo, for e2e/demo/build.ts. Monita itself serves the app at the root from dist.
const BASE = (process.env["MONITA_BASE"] ?? "").replace(/\/$/, "");
const OUT = BASE ? "./dist-demo" : "./dist";
await Bun.$`rm -rf ${OUT}`;

// Every Phosphor icon carries six weights and the pages draw two (web/src/mount.tsx sets the default),
// so the other four are cut out of each icon's file. A new weight needs its name taken off this list.
const UNUSED_WEIGHTS = ["bold", "duotone", "light", "thin"];
const weightEntry = new RegExp(`^  \\[\\n    "(?:${UNUSED_WEIGHTS.join("|")})",\\n[\\s\\S]*?^  \\],?\\n`, "gm");
const twoWeights: Bun.BunPlugin = {
  name: "two-icon-weights",
  setup(build) {
    build.onLoad({ filter: /@phosphor-icons[\\/]react[\\/]dist[\\/]defs[\\/][^\\/]+\.js$/ }, async ({ path }) => {
      const text = await Bun.file(path).text();
      const found = text.match(weightEntry)?.length ?? 0;
      if (found !== UNUSED_WEIGHTS.length) throw new Error(`${path}: found ${found} unused weights, expected ${UNUSED_WEIGHTS.length}`);
      return { contents: text.replace(weightEntry, ""), loader: "js" };
    });
  },
};

const result = await Bun.build({
  entrypoints: ["./src/main.tsx", "./src/public.tsx"],
  outdir: OUT,
  target: "browser",
  splitting: true,
  minify: true,
  plugins: [twoWeights],
  naming: { entry: "assets/[name]-[hash].[ext]", chunk: "assets/[name]-[hash].[ext]", asset: "assets/[name]-[hash].[ext]" },
  define: { "process.env.NODE_ENV": JSON.stringify("production"), "process.env.MONITA_BASE": JSON.stringify(BASE) },
});
if (!result.success) {
  for (const log of result.logs) console.error(log);
  process.exit(1);
}

// Windows reports output paths with backslashes; every path below is matched with forward ones.
const slash = (path: string): string => path.replaceAll("\\", "/");
const rel = (path: string): string => `${BASE}/${path.slice(path.indexOf("assets/"))}`;
const entryOf = (name: string): string => {
  const path = result.outputs.map((o) => (o.kind === "entry-point" ? slash(o.path) : "")).find((p) => p.includes(`/assets/${name}-`) && p.endsWith(".js"));
  if (!path) {
    console.error(`build: no ${name} entry point in the output`);
    process.exit(1);
  }
  return path;
};

/** The chunks a file imports, followed through, so the page can ask for them all at once. */
async function chunksOf(path: string, seen = new Set<string>()): Promise<Set<string>> {
  const dir = path.slice(0, path.lastIndexOf("/") + 1);
  const text = await Bun.file(path).text();
  for (const m of text.matchAll(/(?:from|import)\s*["']\.\/([^"']+\.js)["']/g)) {
    const chunk = dir + m[1];
    if (seen.has(chunk)) continue;
    seen.add(chunk);
    await chunksOf(chunk, seen);
  }
  return seen;
}
// Tailwind's output is linked as its own file: its font URLs point at /static, which the
// bundler would try to resolve.
const cssText = (await Bun.file("./src/globals.css").text()).replace(/url\("?\/static\//g, (m) => m.replace("/static/", `${BASE}/static/`));
const cssHash = new Bun.CryptoHasher("sha256").update(cssText).digest("hex").slice(0, 10);
const cssPath = `${OUT}/assets/app-${cssHash}.css`;
await Bun.write(cssPath, cssText);
const css = [{ path: cssPath }];

// theme.js runs before the first paint, so the page never flashes the wrong theme. Its URL
// carries a content hash: /static files are cached for a year in a release build.
const themeText = await Bun.file("../static/theme.js").text();
const themeHash = new Bun.CryptoHasher("sha256").update(themeText).digest("hex").slice(0, 8);
const page = async (entry: string): Promise<string> => {
  const preload = [...(await chunksOf(entry))].map((c) => `<link rel="modulepreload" href="${rel(c)}">`);
  return `<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1, viewport-fit=cover">
<title>Monita</title>
<link rel="icon" href="${BASE}/static/favicon.svg" type="image/svg+xml">
<link rel="preload" href="${BASE}/static/fonts/inter-latin-wght.woff2" as="font" type="font/woff2" crossorigin>
<script src="${BASE}/static/theme.js?v=${themeHash}"></script>
${css.map((c) => `<link rel="stylesheet" href="${rel(c.path)}">`).join("\n")}
${preload.join("\n")}
<script type="module" src="${rel(entry)}"></script>
</head>
<body>
<div id="root"></div>
</body>
</html>
`;
};
await Bun.write(`${OUT}/index.html`, await page(entryOf("main")));
await Bun.write(`${OUT}/status.html`, await page(entryOf("public")));

// Monita embeds each file once, as gzip, and sends it as it is (src/platform/spa.rs): every browser
// takes gzip, over plain HTTP too, and the JS goes from 1 MB to about 290 KB. A raw copy would add
// 1 MB to the binary and a brotli copy 250 KB, to save a first visit about 40 KB.
for (const name of BASE ? [] : await readdir(`${OUT}/assets`)) {
  if (!/\.(js|css)$/.test(name)) continue;
  const path = `${OUT}/assets/${name}`;
  const raw = new Uint8Array(await Bun.file(path).arrayBuffer());
  await Bun.write(`${path}.gz`, Bun.gzipSync(raw, { level: 12, library: "libdeflate" }));
  await Bun.file(path).delete();
}
console.log(`web: ${result.outputs.length} files, entries ${rel(entryOf("main"))} and ${rel(entryOf("public"))}`);
