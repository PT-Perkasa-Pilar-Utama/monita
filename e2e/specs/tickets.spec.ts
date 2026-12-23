import { expect, type Locator, type Page, test } from "@playwright/test";
import { apiProject, apiSend } from "../lib/api";
import { createProject } from "../lib/project";
import { authFile } from "../lib/roles";

test.use({ storageState: authFile("tl") });


/** Drags in small mouse steps, as a person does: a one-jump drag can end before the board has
 * taken the drag start. */
async function drag(page: Page, from: Locator, to: Locator): Promise<void> {
  const a = (await from.boundingBox())!;
  const b = (await to.boundingBox())!;
  await page.mouse.move(a.x + a.width / 2, a.y + a.height / 2);
  await page.mouse.down();
  await page.mouse.move(a.x + a.width / 2 + 10, a.y + a.height / 2, { steps: 5 });
  await page.mouse.move(b.x + b.width / 2, b.y + 120, { steps: 15 });
  await page.mouse.up();
}

test("@US-23 @US-24 @US-25 @US-26 @US-28 @US-29 a reported bug goes public only after the TL triages it", async ({ page, browser }) => {
  const slug = await createProject(page, "Shop");
  await page.goto(`/projects/${slug}/settings/keys`);
  await page.getByRole("button", { name: "New API key" }).click();
  await page.getByLabel("Key name").fill("backend");
  await page.getByRole("button", { name: "Create key" }).click();
  const key = (await page.locator("#new-key").textContent())!.trim();

  // The project's backend issues a ref ID; the reporter submits from the project's own UI.
  const issued = await page.request.post("/api/v1/ref-ids", { headers: { authorization: `Bearer ${key}` }, data: {} });
  const refId = (await issued.json()).data.ref_id as string;
  const visitor = await browser.newContext({ storageState: { cookies: [], origins: [] } });
  const v = await visitor.newPage();
  const created = await v.request.post("/api/v1/tickets", {
    data: { ref_id: refId, title: "Card of Budi declined", description: "Card 4111 declined at the last step" },
  });
  expect(created.status()).toBe(201);

  await v.goto(`/status/${slug}/issues`);
  await expect(v.getByText("Card of Budi declined")).toHaveCount(0);

  await page.goto(`/projects/${slug}/tickets`);
  for (const column of ["Triage", "Backlog", "In progress", "Done"]) await expect(page.getByRole("heading", { name: column, level: 2 })).toBeVisible();
  await page.getByRole("link", { name: /Card of Budi declined/ }).click();
  await expect(page.getByText("Card 4111 declined at the last step")).toBeVisible();
  await page.getByRole("button", { name: "Edit the public title" }).click();
  await page.getByLabel("Public title").fill("A card is declined at checkout");
  await page.getByRole("button", { name: "Save public title" }).click();
  await expect(page.getByText("Public title saved.")).toBeVisible();
  await page.getByRole("combobox", { name: "Column" }).click();
  await page.getByRole("option", { name: "Done" }).click();
  await expect(page.getByLabel("Close reason")).toBeVisible();
  await page.getByRole("combobox", { name: "Column" }).click();
  await page.getByRole("option", { name: "In progress" }).click();
  await expect(page.getByText("Moved to In progress.")).toBeVisible();

  // The board's JSON is cacheable for 30 s (spec 10.1), so a new visitor checks the move.
  await visitor.close();
  const fresh = await browser.newContext({ storageState: { cookies: [], origins: [] } });
  const v2 = await fresh.newPage();
  await v2.goto(`/status/${slug}/issues`);
  await expect(v2.getByText("A card is declined at checkout")).toBeVisible();
  await expect(v2.getByRole("heading", { name: "Triage" })).toHaveCount(0);
  await expect(v2.getByText(/^Reported \d{4}-\d{2}-\d{2}$/)).toBeVisible();
  await expect(v2.getByText("Budi")).toHaveCount(0);
  await expect(v2.getByText("4111")).toHaveCount(0);

  await v2.goto(`/status/${slug}/ticket`);
  await v2.getByRole("radio", { name: "Your tickets" }).click();
  await v2.locator("#m-ref").fill(refId);
  await v2.getByRole("button", { name: "Show my tickets" }).click();
  await expect(v2.getByText("Card of Budi declined")).toBeVisible();
  // The ref ID typed on one side is there on the other.
  await v2.getByRole("radio", { name: "Report a bug" }).click();
  await expect(v2.locator("#r-ref")).toHaveValue(refId);
  await v2.getByLabel("What went wrong").fill("Receipt shows the wrong currency");
  await v2.getByRole("button", { name: "Send report" }).click();
  await expect(v2.getByRole("alert")).toHaveText("The description needs 1 to 10 000 characters.");
  await v2.getByLabel("What happened").fill("IDR shown as USD");
  await v2.getByRole("button", { name: "Send report" }).click();
  await expect(v2.getByText("Thanks, your report is ticket #2.")).toBeVisible();
  await expect(v2.getByText("Receipt shows the wrong currency")).toBeVisible();
  await expect(v2.getByText(/In progress/)).toBeVisible();
  await fresh.close();
});

test("the team files a ticket, issues a ref ID, drags it across to Done, and Done keeps its own list", async ({ page }) => {
  const slug = await apiProject(page, "Board");
  await page.goto(`/projects/${slug}/tickets`);

  await page.getByRole("button", { name: "New ticket" }).click();
  await page.locator("#ticket-title").fill("Export button stays grey");
  await page.locator("#ticket-description").fill("Seen on the March report.");
  await page.getByRole("button", { name: "File ticket" }).click();
  await expect(page.getByText("Ticket #1 filed.")).toBeVisible();

  await page.getByRole("button", { name: "Issue a ref ID" }).click();
  await page.getByRole("dialog").getByRole("button", { name: "Issue ref ID" }).click();
  await expect(page.locator("#issued-ref-id")).toHaveText(/^rf_[a-z2-7]{26}$/);
  await page.keyboard.press("Escape");
  // The dialog's overlay takes the pointer until it has faded out, so a drag waits for it.
  await expect(page.getByRole("dialog")).toBeHidden();

  // A team-filed ticket starts in Backlog.
  const column = (stage: string) => page.locator(`section[aria-labelledby='col-${stage}']`);
  const card = page.getByRole("link", { name: /Export button stays grey/ });
  await expect(column("backlog").getByText("Export button stays grey")).toBeVisible();
  await drag(page, card, column("in_progress"));
  await expect(page.getByText("Moved #1 to In progress.")).toBeVisible();
  await drag(page, card, column("done"));
  const closing = page.getByRole("dialog", { name: "Move #1 to Done" });
  await expect(closing.getByRole("button", { name: "Move to Done" })).toBeDisabled();
  await closing.getByRole("radio", { name: "Fixed" }).click();
  await closing.getByRole("button", { name: "Move to Done" }).click();
  await expect(column("done").getByText("Export button stays grey")).toBeVisible();

  // Done keeps its own paged list.
  await page.goto(`/projects/${slug}/tickets/done`);
  await expect(page.getByRole("heading", { name: "Done tickets" })).toBeVisible();
  await expect(page.getByText("Export button stays grey")).toBeVisible();
});

test("a board column shows 25 tickets, scrolls, and loads the rest with Show more", async ({ page }) => {
  const slug = await apiProject(page, "Backlog heavy");
  for (let n = 1; n <= 26; n++) {
    await apiSend(page, "POST", `/api/ui/projects/${slug}/tickets`, { title: `Bulk ${String(n).padStart(2, "0")}`, description: "Filed by the team.", stage: "backlog" }, 201);
  }
  // A long column scrolls inside itself, down to its last card, for the team and for a visitor.
  for (const path of [`/projects/${slug}/tickets`, `/status/${slug}/issues`]) {
    await page.goto(path);
    await expect(page.getByText("Bulk 26")).toBeInViewport();
    await expect(page.getByText("Bulk 02")).not.toBeInViewport();
    await page.locator("section[aria-labelledby='col-backlog']").hover();
    await page.mouse.wheel(0, 5000);
    await expect(page.getByText("Bulk 02")).toBeInViewport();
    await expect(page.getByRole("button", { name: "Show more" })).toBeInViewport();
  }
  await page.goto(`/projects/${slug}/tickets`);
  await expect(page.getByRole("link", { name: /Bulk 26/ })).toBeVisible();
  await expect(page.getByRole("link", { name: /Bulk 01/ })).toHaveCount(0);
  await page.getByRole("button", { name: "Show more" }).click();
  await expect(page.getByRole("link", { name: /Bulk 01/ })).toBeVisible();
});

test("a reported ticket names the end of its ref ID, which the tech lead can revoke", async ({ page }) => {
  const slug = await apiProject(page, "Ref line");
  const { key } = await apiSend<{ key: string }>(page, "POST", `/api/ui/projects/${slug}/keys`, { name: "backend" }, 201);
  const issued = await page.request.post("/api/v1/ref-ids", { headers: { authorization: `Bearer ${key}` }, data: {} });
  const refId = (await issued.json()).data.ref_id as string;
  const filed = await page.request.post("/api/v1/tickets", { data: { ref_id: refId, title: "Export hangs", description: "The CSV export never finishes." } });
  expect(filed.status()).toBe(201);
  await page.goto(`/projects/${slug}/tickets`);
  await page.getByRole("link", { name: /Export hangs/ }).click();
  await expect(page.getByText(`rf_…${refId.slice(-4)}`)).toBeVisible();
  await expect(page.getByText("Active", { exact: true })).toBeVisible();
  await page.getByRole("button", { name: /Revoke/ }).click();
  await page.getByRole("alertdialog").getByRole("button", { name: /Revoke/ }).click();
  await expect(page.getByText("Revoked", { exact: true })).toBeVisible();
});

test("a reporter and the team attach images, and only the team sees them", async ({ page, browser }) => {
  const slug = await apiProject(page, "Images");
  const shot = "../tests/fixtures/shot.png";
  const photo = "../tests/fixtures/photo.jpg";
  const refId = (await apiSend<{ ref_id: string }>(page, "POST", `/api/ui/projects/${slug}/ref-ids`, {}, 201)).ref_id;

  const visitor = await browser.newContext({ storageState: { cookies: [], origins: [] } });
  const v = await visitor.newPage();
  await v.goto(`/status/${slug}/ticket`);
  await v.locator("#r-ref").fill(refId);
  await v.getByLabel("What went wrong").fill("Export button stays grey");
  await v.getByLabel("What happened").fill("Seen on the March report.");
  await v.getByLabel("Images").setInputFiles("package.json");
  await expect(v.getByRole("alert")).toHaveText("package.json is not a PNG, JPEG or WebP image.");
  await v.getByLabel("Images").setInputFiles([shot, photo]);
  await expect(v.getByRole("img", { name: "shot.png" })).toBeVisible();
  await v.getByRole("button", { name: "Remove photo.jpg" }).click();
  await expect(v.getByRole("img", { name: "photo.jpg" })).toHaveCount(0);
  await v.getByRole("button", { name: "Send report" }).click();
  await expect(v.getByText("Thanks, your report is ticket #1.")).toBeVisible();
  await expect(v.getByRole("img", { name: "shot.png" })).toHaveCount(0);

  await page.goto(`/projects/${slug}/tickets/1`);
  const image = page.getByRole("img", { name: "Image 1 of 1" });
  await expect(image).toBeVisible();
  // The browser decoded what the server compressed.
  await expect.poll(() => image.evaluate((i: HTMLImageElement) => i.naturalWidth)).toBe(120);
  const src = (await image.getAttribute("src"))!;
  expect((await v.request.get(src)).status()).toBe(401);
  await visitor.close();

  await page.goto(`/projects/${slug}/tickets`);
  await page.getByRole("button", { name: "New ticket" }).click();
  await page.locator("#ticket-title").fill("Totals are off by one");
  await page.locator("#ticket-description").fill("See both pictures.");
  await page.getByLabel("Images").setInputFiles([shot, photo]);
  await page.getByRole("button", { name: "File ticket" }).click();
  await expect(page.getByText("Ticket #2 filed.")).toBeVisible();
  // A card says how many images its ticket has. The public board says nothing of them.
  await expect(page.getByRole("link", { name: /Totals are off by one/ }).getByRole("img", { name: "2 images" })).toBeVisible();
  await expect(page.getByRole("link", { name: /Export button stays grey/ }).getByRole("img", { name: "1 image" })).toBeVisible();
  await page.goto(`/status/${slug}/issues`);
  await expect(page.getByText("Totals are off by one")).toBeVisible();
  await expect(page.getByRole("img", { name: /image/ })).toHaveCount(0);
  await page.goto(`/projects/${slug}/tickets`);
  await page.getByRole("link", { name: /Totals are off by one/ }).click();
  await expect(page.getByRole("list", { name: "Images" }).getByRole("listitem")).toHaveCount(2);
});
