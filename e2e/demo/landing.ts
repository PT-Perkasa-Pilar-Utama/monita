/**
 * The screenshots of the landing page (site/index.html) and the README, from the live server that
 * snapshot.ts runs with `--screens`: each page in both themes, the status page on a phone in both languages, and the
 * three screens of the outage that plays at the top of the page.
 */
import { Database } from "bun:sqlite";
import { join } from "node:path";
import type { Browser, BrowserContext, Page } from "@playwright/test";

type Theme = "light" | "dark";
type Open = (page: Page, path: string) => Promise<unknown>;
/** A signed-in context, as the desktop screenshots use. */
type SignedIn = (browser: Browser, cookie: string, scale: number, theme: Theme) => Promise<BrowserContext>;

const PHONE = { width: 390, height: 620 };
/** The phone's screen under its status bar (site/landing.css, `.phone__shot`). */
const STORY = { width: 390, height: 794 };
const ZONE = "Asia/Jakarta";
const UTC_OFFSET_S = 7 * 3600;

const DESKTOP = [
  ["projects", "/"],
  ["monitor", "/projects/portal/monitors/2"],
  ["heartbeat", "/projects/portal/heartbeats/1"],
  ["incident", "/projects/payments/incidents/6"],
  ["status", "/status/payments"],
  ["tickets", "/projects/portal/tickets"],
  ["changelog", "/status/portal/changelog"],
  ["monitors", "/projects/portal/monitors"],
] as const;

const file = (name: string, theme: Theme): string => (theme === "dark" ? `${name}-dark.png` : `${name}.png`);

export async function landingShots(browser: Browser, cookie: string, db: string, dir: string, signedIn: SignedIn, visit: Open): Promise<void> {
  const sql = new Database(db);
  sql.run("PRAGMA busy_timeout = 5000");
  sql.run("UPDATE projects SET offer_indonesian = 1 WHERE slug = 'payments'");
  for (const theme of ["light", "dark"] as const) {
    const desk = await signedIn(browser, cookie, 2, theme);
    const page = await desk.newPage();
    for (const [name, path] of DESKTOP) {
      await visit(page, path);
      await page.screenshot({ path: join(dir, file(name, theme)) });
    }
    await desk.close();
    const phone = await browser.newPage({ viewport: PHONE, deviceScaleFactor: 2, colorScheme: theme, timezoneId: ZONE });
    for (const lang of ["en", "id"] as const) {
      await visit(phone, `/status/payments?lang=${lang}`);
      await phone.screenshot({ path: join(dir, file(`phone-${lang}`, theme)) });
    }
    await phone.close();
  }
  sql.run("UPDATE projects SET offer_indonesian = 0 WHERE slug = 'payments'");
  await story(browser, cookie, sql, dir, signedIn, visit);
  sql.close();
}

/** The Checkout API goes down at 02:15 local time today and comes back at 02:21:30. */
async function story(browser: Browser, cookie: string, sql: Database, dir: string, signedIn: SignedIn, visit: Open): Promise<void> {
  const today = Math.floor((Date.now() / 1000 + UTC_OFFSET_S) / 86_400) * 86_400 - UTC_OFFSET_S;
  const down = today + 2 * 3600 + 15 * 60;
  const INCIDENT = 90;
  sql.transaction(() => {
    // The public page shows the admin's time zone, which has to agree with the phone's clock.
    sql.run("INSERT OR REPLACE INTO settings (key, value) VALUES ('utc_offset_min', ?)", [String(UTC_OFFSET_S / 60)]);
    // Everything else in the project is well, so the page tells one story.
    sql.run("DELETE FROM maintenance_windows WHERE project_id = 2");
    sql.run("DELETE FROM incident_sources WHERE open_incident_id IN (SELECT id FROM incidents WHERE project_id = 2)");
    sql.run("DELETE FROM incidents WHERE project_id = 2 AND resolved_at IS NULL");
    sql.run("UPDATE heartbeats SET last_ping_at = unixepoch() - 600, deadline_at = unixepoch() + 80000 WHERE project_id = 2");
    sql.run("INSERT INTO incidents (id, project_id, origin, title, severity, cause, started_at) VALUES (?, 2, 'auto', 'Checkout API is down', 'critical', 'HTTP 503, expected 2xx after 2 checks', ?)", [INCIDENT, down]);
    sql.run("INSERT INTO incident_items (incident_id, source_kind, source_id) VALUES (?, 'monitor', 5)", [INCIDENT]);
    sql.run("INSERT OR REPLACE INTO incident_sources (source_kind, source_id, fail_streak, open_incident_id, down_since) VALUES ('monitor', 5, 2, ?, ?)", [INCIDENT, down]);
    sql.run("INSERT INTO status_updates (incident_id, label, message, author_id, created_at) VALUES (?, 'investigating', 'Detected: HTTP 503, expected 2xx after 2 checks.', NULL, ?)", [INCIDENT, down]);
  })();
  const shot = async (name: string, path: string, at: number): Promise<void> => {
    const context = await signedIn(browser, cookie, 2, "dark");
    const page = await context.newPage();
    await page.setViewportSize(STORY);
    await page.clock.setFixedTime(at * 1000);
    await visit(page, path);
    await page.screenshot({ path: join(dir, name) });
    await context.close();
  };
  await shot("story-incident.png", `/projects/payments/incidents/${INCIDENT}`, down + 60);
  sql.run("INSERT INTO status_updates (incident_id, label, message, author_id, created_at) VALUES (?, 'identified', 'A deploy broke the checkout. We are rolling it back, and card payments work again in a few minutes.', 2, ?)", [INCIDENT, down + 170]);
  await shot("story-down.png", "/status/payments/incidents", down + 180);
  sql.transaction(() => {
    sql.run("UPDATE incidents SET resolved_at = ? WHERE id = ?", [down + 390, INCIDENT]);
    sql.run("INSERT INTO status_updates (incident_id, label, message, author_id, created_at) VALUES (?, 'resolved', 'The earlier version is back and payments go through.', 2, ?)", [INCIDENT, down + 400]);
    sql.run("UPDATE incident_sources SET fail_streak = 0, open_incident_id = NULL, down_since = NULL WHERE source_kind = 'monitor' AND source_id = 5");
  })();
  await shot("story-up.png", "/status/payments", down + 420);
}
