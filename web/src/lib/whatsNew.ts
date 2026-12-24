import { readLocal, writeLocal } from "@/lib/store";

/** One release as the What's new dialog shows it: a few plain highlights, not the full notes. */
export type WhatsNew = { version: string; summary: string; highlights: { title: string; text: string }[] };

/** Newest first. Add an entry with each release that changes what people see or do. */
export const RELEASES: WhatsNew[] = [
  {
    version: "1.4.0",
    summary: "Monita 1.4 is a third smaller and its pages are calmer.",
    highlights: [
      { title: "What needs a look stands out", text: "Only an exception has a badge now, so Down and Issue are easy to spot in a list." },
      { title: "One panel at a time", text: "A question or a guide opens in the form you are in, and what you typed stays." },
      { title: "Checks use HTTP/1.1", text: "A server that speaks only HTTP/2, such as a bare gRPC service, needs a TCP check." },
    ],
  },
  {
    version: "1.3.0",
    summary: "Monita 1.3 adds images on tickets and status pages in Indonesian.",
    highlights: [
      { title: "Images on tickets", text: "Your team and the people who report bugs can add up to 4 images to a ticket, and only your team sees them. A super admin chooses whether they are saved on this server or in a bucket." },
      { title: "Status pages in Indonesian", text: "Turn it on under Settings, Status page, and visitors can switch between EN and ID or open a link that ends in lang=id." },
      { title: "A simpler Ticket page", text: "People report a bug and follow their tickets on one page, with one ref ID and no scrolling on a laptop." },
    ],
  },
  {
    version: "1.2.0",
    summary: "Monita 1.2 adds reports as PDF, post-mortems and a compact Projects view.",
    highlights: [
      { title: "Reports as PDF", text: "Download a project's summary for a week, a month, a quarter or days you pick, or one incident's report, and have the summary emailed every week or month." },
      { title: "Post-mortems", text: "After an incident is resolved, write what happened, why and what changes next, starting from a template or an example, then email it to a list or download it." },
      { title: "A compact Projects view", text: "See up to 100 projects a page, each as its icon in a ring of its state's colour." },
    ],
  },
  {
    version: "1.1.0",
    summary: "Monita 1.1 adds maintenance windows, more kinds of checks and new places to send alerts.",
    highlights: [
      { title: "Plan maintenance or pause", text: "Planned work opens no incident and sends no alert, and you can pause a monitor or heartbeat, or mark an incident as planned work or a false alarm afterwards." },
      { title: "More kinds of checks", text: "Watch a TCP port, a DNS name or a ping beside web addresses, and get a warning before an HTTPS certificate expires." },
      { title: "Alerts where your team is", text: "Alert cards send to email lists, Slack or Google Chat, Discord, Telegram, ntfy, PagerDuty or any webhook, each listening to critical alerts, warnings or both. A shared Telegram bot connects a chat with a link." },
      { title: "Check from more than one place", text: "Locations run your checks from other networks too, so a fault in this server's own network is not mistaken for an outage." },
      { title: "Pin what you watch", text: "Pin up to 6 projects, and up to 6 monitors and heartbeats in each project, so they stay at the top of your lists." },
      { title: "Two-factor sign-in", text: "Protect your account with an authenticator app and recovery codes." },
      { title: "Manage projects from scripts", text: "Project API keys can now read or change monitors, heartbeats, incidents and maintenance, for example to pause a monitor while you deploy." },
    ],
  },
];

/** The release notes on GitHub for one version. */
export function releaseUrl(version: string): string {
  return `https://github.com/PT-Perkasa-Pilar-Utama/monita/releases/tag/v${version}`;
}

/** -1, 0 or 1 for two versions such as 1.0.1 and 1.1.0, part by part as numbers. */
export function compareVersions(a: string, b: string): number {
  const pa = a.split(".").map((n) => Number.parseInt(n, 10) || 0);
  const pb = b.split(".").map((n) => Number.parseInt(n, 10) || 0);
  for (let i = 0; i < Math.max(pa.length, pb.length); i++) {
    const d = (pa[i] ?? 0) - (pb[i] ?? 0);
    if (d !== 0) return d > 0 ? 1 : -1;
  }
  return 0;
}

/** The banner shows until this browser has seen the newest release, once per release. */
export function showsWhatsNew(latest: string, seen: string): boolean {
  return seen === "" || compareVersions(latest, seen) > 0;
}

/** Per user, as the two-factor note is, so a second account in the same browser sees its own. */
const key = (email: string): string => `monita.whats-new-seen:${email}`;

export function seenVersion(email: string): string {
  return readLocal(key(email));
}

export function markSeen(email: string, version: string): void {
  writeLocal(key(email), version);
}
