import { afterEach, expect, test } from "bun:test";
import { langOf, percent, said, setLang, t, withLang } from "@/lib/i18n";
import { ID } from "@/lib/i18n.id";
import { headline, incidentTitle, span, updateText, windowLabel } from "@/lib/status";
import { ago, duration, setOffset } from "@/lib/time";
import type { PublicIncident } from "@/lib/types";

afterEach(() => setLang("en"));

const auto: PublicIncident = { title: "API is down", origin: "auto", severity: "critical", started_at: 1_790_000_000, resolved_at: null, items: ["API"], updates: [] };

test("every Indonesian text fills the same places as its English", () => {
  const places = (text: string): string[] => (text.match(/\{\w+\}/g) ?? []).sort();
  for (const [en, id] of Object.entries(ID)) expect([en, places(id)]).toEqual([en, places(en)]);
});

test("a page reads in the language that is set, and in English again after", () => {
  setOffset(420);
  setLang("id");
  expect(t("{n} systems are down", { n: 3 })).toBe("3 sistem tidak berfungsi");
  expect(headline("up", [])).toBe("Semua sistem berjalan normal");
  expect(windowLabel(["2026-08", "2026-10"])).toBe("Agustus 2026 sampai Oktober 2026");
  expect(span(auto)).toBe("Sejak 21 Sep, 21:13 UTC+7");
  expect(duration(378)).toBe("6 mnt 18 dtk");
  expect(ago(100, 100 + 7200)).toBe("2 jam lalu");
  expect(percent(99.8)).toBe("99,80%");
  setLang("en");
  expect(span(auto)).toBe("Since Sep 21, 21:13 UTC+7");
  expect(percent(99.8)).toBe("99.80%");
});

test("a value with a brace or a dollar sign is shown as it is", () => {
  expect(t("{name} is down", { name: "$& {name}" })).toBe("$& {name} is down");
});

test("Monita's own incident titles are translated, and what the team wrote is not", () => {
  setLang("id");
  expect(incidentTitle(auto)).toBe("API tidak berfungsi");
  expect(incidentTitle({ ...auto, origin: "manual" })).toBe("API is down");
  expect(incidentTitle({ ...auto, title: "Card payments declined" })).toBe("Card payments declined");
  expect(updateText("Detected.")).toBe("Terdeteksi.");
  expect(updateText("Fixed")).toBe("Fixed");
});

test("a sentence of the server with no Indonesian stays in English", () => {
  setLang("id");
  expect(said("Enter your ref ID.")).toBe("Isi ref ID Anda.");
  expect(said("Something new.")).toBe("Something new.");
  expect(said("constructor")).toBe("constructor");
});

test("the URL picks the language and keeps its other parts", () => {
  expect(langOf(new URLSearchParams("lang=id"))).toBe("id");
  expect(langOf(new URLSearchParams("lang=fr"))).toBeNull();
  expect(langOf(new URLSearchParams("before=9"))).toBeNull();
  expect(withLang(new URLSearchParams("before=9&lang=en"), "id").toString()).toBe("before=9&lang=id");
});
