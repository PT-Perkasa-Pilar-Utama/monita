/**
 * The comparison with other tools, from docs/assets/benchmark.json: the landing page's table and
 * squares (site/build.ts), and the image that the README shows (site/images.ts). The numbers come
 * from scripts/benchmark/run.ts and the sources in docs/guide/benchmark.md.
 */
import { readFileSync } from "node:fs";
import { join, resolve } from "node:path";

const ROOT = resolve(import.meta.dir, "..");
const US = "monita";

/** `null` when a tool has no such number, such as the memory of a hosted service. */
type Cell = { value: string; note?: string } | null;
type Row = { name: string; about: string; unit: string; better: "lower" | "higher"; cells: Record<string, Cell> };
type Measure = { key: string; label: string; about: string; unit: string; values: Record<string, number> };
type Benchmark = { binary: string; tools: { key: string; name: string; version: string }[]; rows: Row[]; scale: Measure[]; note: string };

const data = JSON.parse(readFileSync(join(ROOT, "docs/assets/benchmark.json"), "utf8")) as Benchmark;
const esc = (s: string): string => s.replaceAll("&", "&amp;").replaceAll("<", "&lt;").replaceAll('"', "&quot;");
const us = (key: string): string => (key === US ? ' class="is-us"' : "");

export const binary = data.binary;

const ARROW = { lower: '<path d="M6 1.5v9M2.5 7 6 10.5 9.5 7"/>', higher: '<path d="M6 10.5v-9M2.5 5 6 1.5 9.5 5"/>' };

function cell(key: string, c: Cell): string {
  if (!c) return `<td${us(key)} aria-label="Not measured">—</td>`;
  return `<td${us(key)}>${esc(c.value)}${c.note ? `<small>${esc(c.note)}</small>` : ""}</td>`;
}

export function table(): string {
  const heads = data.tools.map((t) => `<th scope="col"${us(t.key)}>${esc(t.name)}<small>${esc(t.version)}</small></th>`).join("");
  const rows = data.rows
    .map((r) => {
      const unit = `<td class="bench__unit" title="${r.better === "lower" ? "Lower is better" : "Higher is better"}">${esc(r.unit)}<svg viewBox="0 0 12 12" role="img" aria-label="${r.better} is better">${ARROW[r.better]}</svg></td>`;
      return `<tr><th scope="row">${esc(r.name)}<span>${esc(r.about)}</span></th>${unit}${data.tools.map((t) => cell(t.key, r.cells[t.key] ?? null)).join("")}</tr>`;
    })
    .join("\n");
  return `<table class="bench" style="--tools:${data.tools.length}"><thead><tr><th scope="col">Benchmark</th><td class="bench__unit"></td>${heads}</tr></thead><tbody>\n${rows}\n</tbody></table>`;
}

/** A square for each tool, whose area is its number, with a button per measure (site/landing.js). */
export function scale(): string {
  const first = data.scale[0]!;
  const tools = data.tools.filter((t) => t.key in first.values);
  const side = (m: Measure, key: string): number => Math.sqrt(m.values[key]! / Math.max(...Object.values(m.values)));
  const text = (m: Measure, key: string): string => `${m.values[key]!.toLocaleString("en", { minimumFractionDigits: m.values[key]! < 100 ? 1 : 0 })} ${m.unit}`;
  const buttons = data.scale
    .map((m, i) => `<button type="button" aria-pressed="${i === 0}" data-measure="${m.key}" data-measure-about="${esc(m.about)}">${esc(m.label)}</button>`)
    .join("");
  const figures = tools
    .map((t) => {
      const values = Object.fromEntries(data.scale.map((m) => [m.key, { k: side(m, t.key).toFixed(4), text: text(m, t.key) }]));
      return `<figure class="scale__tool${t.key === US ? " is-us" : ""}" style="--k:${side(first, t.key).toFixed(4)}" data-values="${esc(JSON.stringify(values))}"><div class="scale__box"></div><figcaption><b>${text(first, t.key)}</b>${esc(t.name)}</figcaption></figure>`;
    })
    .join("\n");
  return `<div class="scale" data-scale><div class="scale__stage">${figures}</div>
<div class="scale__foot"><p><span data-about aria-live="polite">${esc(first.about)}</span> The area of each square is the number, drawn to scale.</p><div class="seg" role="group" aria-label="What the squares show">${buttons}</div></div></div>`;
}

export const benchmark = (): string => `${table()}\n<p class="bench__note">${data.note}</p>`;
