/**
 * Draws the images that the README shows, from the built site: the benchmark table in both themes and
 * the moment of the alert at the top of the landing page. Run it after `bun site/build.ts` when the
 * numbers in docs/assets/benchmark.json or the landing page change.
 *
 *   bun site/images.ts
 */
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";
import type { Browser } from "@playwright/test";
import { table } from "./benchmark";

const ROOT = resolve(import.meta.dir, "..");
const SITE = join(ROOT, "target/site");
const OUT = join(ROOT, "docs/assets");

function sheet(theme: "light" | "dark"): string {
  return `<!doctype html><html lang="en" data-theme="${theme}"><meta charset="utf-8">
<link rel="stylesheet" href="../assets/app.css"><link rel="stylesheet" href="../assets/landing.css">
<style>
  body { margin: 0; background: var(--bg-2); }
  .sheet { width: 1640px; padding: 36px 44px 34px; font-size: 17px; }
  .sheet .bench th, .sheet .bench td { padding-block: 17px; }
  .sheet .bench { table-layout: fixed; }
  .sheet .bench th:first-child { width: 300px; }
  .sheet .bench .bench__unit { width: 204px; }
  .sheet .bench thead th { font-size: 21px; }
  .sheet .bench tbody th { font-size: 21px; }
  .sheet .bench tbody th span { font-size: 17px; }
  .sheet .bench td { padding-inline: 6px; font-size: 27px; white-space: nowrap; }
  .sheet .bench .bench__unit { padding-right: 18px; }
  .sheet .bench .bench__unit { font-size: 17px; }
  .sheet .bench td small { display: inline; margin-left: 8px; font-size: 16px; }
  .sheet .bench thead small { font-size: 16px; }
  .sheet p { margin: 26px 0 0; color: var(--fg-muted); }
</style>
<div class="landing sheet">${table()}<p>Methodology: pt-perkasa-pilar-utama.github.io/monita/docs/benchmark</p></div></html>`;
}

async function benchmark(browser: Browser): Promise<void> {
  const dir = mkdtempSync(join(SITE, ".sheet-"));
  try {
    for (const theme of ["light", "dark"] as const) {
      const page = await browser.newPage({ viewport: { width: 1728, height: 900 }, deviceScaleFactor: 2 });
      const file = join(dir, `${theme}.html`);
      writeFileSync(file, sheet(theme));
      await page.goto(`file://${file}`);
      await page.evaluate(() => document.fonts.ready);
      await page.locator(".sheet").screenshot({ path: join(OUT, theme === "dark" ? "benchmark-dark.png" : "benchmark.png") });
      await page.close();
    }
  } finally {
    rmSync(dir, { recursive: true });
  }
}

/** The second step of the outage: the alert has just arrived. */
async function hero(browser: Browser): Promise<void> {
  const page = await browser.newPage({ viewport: { width: 1440, height: 760 }, deviceScaleFactor: 2, reducedMotion: "reduce" });
  await page.goto(`file://${join(SITE, "index.html")}`);
  await page.addStyleTag({ content: ".topbar { display: none !important; }" });
  await page.evaluate(() => {
    const story = document.querySelector<HTMLElement>("[data-story]")!;
    window.scrollTo(0, (story.offsetHeight - window.innerHeight) * (2.5 / 6));
  });
  await page.waitForFunction(() => document.querySelector<HTMLElement>("[data-story]")!.dataset["step"] === "2");
  await page.evaluate(() => document.fonts.ready);
  await page.screenshot({ path: join(OUT, "hero.png") });
  await page.close();
}

const { chromium } = (await import(join(ROOT, "e2e/node_modules/@playwright/test"))) as typeof import("@playwright/test");
const browser = await chromium.launch({ channel: "chrome" });
try {
  await benchmark(browser);
  await hero(browser);
} finally {
  await browser.close();
}
