# Images on tickets: decisions

Date: 2026-12-23

The roadmap listed files on tickets as "with a decision first". The user asked for image upload on ticket creation, with lossless compression and storage on the server or in an S3-compatible bucket. This log records the answers.

| # | Question | Decision | Why |
|---|----------|----------|-----|
| Q64 | Who can attach an image, and who sees it? | Everyone who can file a ticket: the team in **New ticket**, a reporter with a ref ID on the **Ticket** tab, and an app through `POST /api/v1/tickets` (the user's call). An image is a field of the ticket like the description, so the people who read the description see it and no public page or public JSON does (SEC-14). A reporter's own list does not show it either. | The reporter is the one who sees the bug. |
| Q65 | How many, and how large? | Up to 4 images of 10 MB each, PNG, JPEG or WebP. SVG and GIF are refused. A request holds at most 42 MB. | The user asked for about 10 MB. SVG can carry scripts. |
| Q66 | How is an image compressed? | On the server, for every path, and without loss. A PNG goes through OxiPNG, the encoder Squoosh uses, at level 2 with a 5 s limit. A JPEG or WebP is already compressed, so its picture data stays as sent. Every image loses its metadata, which can hold the place a photo was taken. The colour profile and a JPEG's rotation stay. | One rule in one place. Measured on 6 PNGs (3 screenshots of Monita and 3 generated pictures): OxiPNG made them 27 to 48 % smaller. Lossless WebP made 4 of the 6 larger than the original. No mature Rust crate recompresses a JPEG without loss. |
| Q67 | What does compression cost in memory? | A PNG is unpacked to compress it, so memory follows its pixels: 53 MB at 2560x1600, 108 MB at 3840x2160 and 193 MB at 5120x2880. One image is compressed at a time, and only when it unpacks to 32 MiB or less, which is 3840x2160 with transparency. A larger PNG keeps its picture data as sent and only loses its metadata. An image over 100 megapixels is refused. While a form arrives, a gate on its body lets in only what the next step needs: the fields first, then one image. At most 5 images are in memory at once, 3 from reporters and 2 from the team, and a ref ID sends one form with images at a time. | Monita watches other systems, so an upload must not use up the server's memory (NFR-06). |
| Q68 | Where are images stored? | In a folder `ticket-images` beside the database, or in one S3-compatible bucket that a super admin sets on **Admin**, **Image storage**. The bucket client is Monita's own: signature version 4 with path-style addresses, which MinIO, R2 and AWS S3 take. Each image remembers the folder or the bucket it was saved in, and Monita keeps the key of every bucket used so far, so a change of store moves nothing and old images still open. | Not in the database, because each of the 7 nightly backups is a full copy of it. The folder works with no setup and is already writable in the systemd unit and in Docker. An S3 crate brings a signing and date stack for three calls. AWS plans to end path-style addresses, with no date set. |
| Q69 | How does an image reach a browser? | Through Monita, at `/api/ui/projects/{slug}/tickets/{number}/images/{id}`, after the same check as the ticket. | The bucket stays private, needs no CORS rule, and the page's content policy (SEC-05) does not change. |
| Q70 | What if the store is down, or a ticket is refused after its images were saved? | An image is saved before the ticket is written, because no transaction stays open across a network call. If saving fails, the form keeps what was typed and says so on its Images field. A row without a ticket is deleted, file first, by a daily job once it is an hour old. Deleting a project leaves its images without a ticket, so the same job clears them. A reporter's images count toward the daily ticket caps when they are saved, 4 for each ticket, so a form that is refused again and again cannot fill the disk. | A failed store never makes a ticket that lost its images without saying so. |

## States of an image

| State | In `ticket_images` | Next state | Who, and when |
|---|---|---|---|
| Pending | `ticket_id` is null, under an hour old | Attached | `tickets::submit` or `tickets::file`, in the transaction that writes the ticket. An image older than an hour is refused, so the daily job never deletes one that a ticket is taking. |
| Pending | | Orphan | Time: an hour passes and no ticket took it |
| Attached | `ticket_id` is set | Orphan | The database, when the ticket is deleted with its project |
| Orphan | `ticket_id` is null, an hour old or more | Deleted | The daily job: the file first, then the row |
| Deleted | no row | none | Terminal |

## Limits

- The nightly backup copies the database only. The operator copies the `ticket-images` folder, or uses a bucket.
- Images stay where they were saved. Monita has no command to move them from the folder to a bucket.
