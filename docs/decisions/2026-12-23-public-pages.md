# Languages and the Ticket page: decisions

Date: 2026-12-23

The user asked for a status page that can be read in Indonesian or English, switched by the URL, and for a **Ticket** page that needs no scrolling. This log records the answers.

| # | Question | Decision | Why |
|---|----------|----------|-----|
| Q71 | Who chooses the languages? | The project's owner, under **Settings**, **Status page**, **Languages**. English always shows. Indonesian is off until the owner turns it on. | The user asked for it as an option. A page for customers abroad has no use for the switch. |
| Q72 | How does a visitor pick one? | `?lang=id` or `?lang=en` on any public page, or the EN and ID switch in the header, which writes the same address. The choice stays from tab to tab. The browser remembers a choice made with the switch, and a link wins over it. Without either, the page is in English. | A team can send customers a link in their language. The page does not follow the browser's own language, because the same address would then show different pages to two people who talk about it. |
| Q73 | What is translated? | Monita's own text: labels, states, dates, durations, the titles that Monita gives to its incidents, and the reasons it refuses a report. What the team or a reporter wrote stays as it was written. The team's pages stay in English, and so does the public JSON API. | Monita cannot translate an incident update without the risk of a wrong one. |
| Q74 | Where do the translations live? | In one file, `web/src/lib/i18n.id.ts`, by their English text. `t()` accepts only a text that is in it, so the type check finds a missing one. A Rust test does the same for the sentences the server sends to the Ticket page. No library. | Two languages and 170 texts need no more than a lookup. |
| Q75 | How does the Ticket page fit a screen? | The form uses the full width in two columns: what happened at left, the images and the page's address at right. **Report a bug** and **Your tickets** are two views of the page with one ref ID between them. A sent report opens **Your tickets** with the new ticket in it. A phone shows one column. | At 1280 by 720 the whole page fits without scrolling. Before, the form was one tall column beside an empty half, and the ref ID was asked for twice. |
