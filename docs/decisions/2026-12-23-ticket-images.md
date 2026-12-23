# Images on tickets: decisions

Date: 2026-12-23

The roadmap listed files on tickets as "with a decision first". The user asked for image upload on ticket creation, with lossless compression and storage on the server or in an S3-compatible bucket. This log records the answers.

| # | Question | Decision | Why |
|---|----------|----------|-----|
| Q64 | Who can attach an image, and who sees it? | Everyone who can file a ticket: the team in **New ticket**, a reporter with a ref ID on the **Ticket** tab, and an app through `POST /api/v1/tickets` (the user's call). An image is a field of the ticket like the description, so the people who read the description see it and no public page or public JSON does (SEC-14). A reporter's own list does not show it either. | The reporter is the one who sees the bug. |
| Q65 | How many, and how large? | Up to 4 images, PNG, JPEG or WebP, 10 MB each and 15 MB together. SVG, GIF and animated pictures are refused. A request holds at most 16 MB. | The user asked for about 10 MB, and keeps the 16 MB limit of the sample nginx config. SVG can carry scripts. An animation can hold thousands of frames, and a bug report needs none. |
| Q66 | How is an image compressed? | On the server, for every path, and without loss. A PNG goes through OxiPNG, the encoder Squoosh uses, at level 2 with a 5 s limit. A JPEG or WebP is already compressed, so its picture data stays as sent. Every image loses its metadata, which can hold the place a photo was taken. The colour profile and a JPEG's rotation stay. | One rule in one place. Measured on 6 PNGs (3 screenshots of Monita and 3 generated pictures): OxiPNG made them 27 to 48 % smaller. Lossless WebP made 4 of the 6 larger than the original. No mature Rust crate recompresses a JPEG without loss. |
| Q67 | What does an image cost in memory? | One image is checked and compressed at a time. A PNG is compressed only when it unpacks to 32 MiB or less, which is 3840x2160 with transparency and takes 108 MB. A larger PNG keeps its picture data as sent and only loses its metadata. A picture that decodes a part at a time may have 25 megapixels. A WebP or a progressive JPEG is held whole, so it may have 13. An ordinary JPEG that is split into passes costs its decoder about 25 bytes a pixel, so it may have 6; few programs write one. The heaviest file found of each kind took 128 MB, 134 MB, 164 MB and 146 MB, over every way a JPEG can sample its colours. While a form arrives, a gate on its body lets in only what the next step needs: the fields first, then one image. At most 5 images are in memory at once, 3 from reporters and 2 from the team, and a ref ID sends one form with images at a time. | Monita watches other systems, so an upload must not use up the server's memory (NFR-06). Most phones save 12 megapixels. |
| Q68 | Where are images stored? | In a folder `ticket-images` beside the database, or in one S3-compatible bucket that a super admin sets on **Admin**, **Image storage**. The bucket client is Monita's own: signature version 4 with path-style addresses, which MinIO, R2 and AWS S3 take. Each image remembers the folder or the bucket it was saved in, and Monita keeps the key of every bucket used so far, so a change of store moves nothing and old images still open. | Not in the database, because each of the 7 nightly backups is a full copy of it. The folder works with no setup and is already writable in the systemd unit and in Docker. An S3 crate brings a signing and date stack for three calls. AWS plans to end path-style addresses, with no date set. |
| Q69 | How does an image reach a browser? | Through Monita, at `/api/ui/projects/{slug}/tickets/{number}/images/{id}`, after the same check as the ticket. | The bucket stays private, needs no CORS rule, and the page's content policy (SEC-05) does not change. |
| Q70 | What if the store is down, or a ticket is refused after its images were saved? | An image is saved before the ticket is written, because no transaction stays open across a network call. If saving fails, the form keeps what was typed and says so on its Images field. A row without a ticket is deleted, file first, by a daily job once it is an hour old. Deleting a project leaves its images without a ticket, so the same job clears them. A reporter's images count toward the daily ticket caps when they are saved, 4 for each ticket, so a form that is refused again and again cannot fill the disk. | A failed store never makes a ticket that lost its images without saying so. |

## Against a hostile file

An upload form is a common way into a server, so each known way has an answer here. The specification is SEC-35 in [07-security.md](../technical-specs/07-security.md).

| Attack | Answer |
|---|---|
| A script, a page or an SVG with an image's name | The type comes from the file's first bytes. The name and the type that the sender gives are never read. |
| A file that is a picture and something else at once | Only the segments a picture needs are written back, from a list. Comments, metadata, unknown segments and everything after the picture's end are left out. |
| A file made to break the program that opens it | Every picture is decoded completely before it is saved, in decoders that forbid `unsafe` code. One that does not decode is refused, so it never reaches a browser of the team. |
| A small file that unpacks to a huge picture | The size is checked before a pixel is unpacked, and the decoder must then read the same size. A file that names two sizes is refused: a JPEG with a second frame, or a WebP whose picture is not as large as its canvas. |
| A form that never ends | A form has at most 4 `images` parts, blank ones included, and each has 120 s to arrive. |
| A ref ID that changes after it was checked | No field is taken after the first `images` part, and an image goes only to a ticket of the ref ID that sent it. |
| Many uploads that fill the disk or the memory | The daily caps count images. A file is not saved when less than 1 GB would stay free on the disk. The gate and the turns of Q67 bound the memory. |
| A path in the file name | Monita makes the name: 26 random characters and the ending of the type it found. |
| A picture opened on its own as a page | It is sent with a policy of its own that allows no script, no frame and no form (`sandbox`), with `nosniff`, and with a file name that Monita made. |
| Another site that shows a ticket's picture | `Cross-Origin-Resource-Policy: same-origin`, and the same sign-in check as the ticket. |

The image code was also run on more than 11 million broken files, made from the test pictures by changing, cutting and mixing their bytes. None crashed it. One JPEG kept a segment that no picture has, which is why the segments are now kept by a list. A separate review then found the files with two sizes, the split JPEG, the endless form and the ref ID that changes. The worst was a JPEG of 162 bytes that took 735 MB.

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
- Three reporters who send slowly on purpose can make other reporters wait for up to 2 minutes an image. The team has turns of its own and does not wait. Revoke their ref IDs.
- Images stay where they were saved. Monita has no command to move them from the folder to a bucket.
