# 8. Non-Functional Requirements

| ID | Requirement | Target | Source |
| --- | --- | --- | --- |
| NFR-01 | Monitors per instance | 500 at a 60 s interval | Decision log Q12 sizing |
| NFR-02 | Heartbeats per instance | 1 000 | Assumed: two per project |
| NFR-03 | Scheduler lateness | p95 under 2 s from `next_check_at` | Loop ticks every 1 s |
| NFR-04 | Alert latency | Outbox row created within 1 s of the incident. Email or webhook sent within 60 s. | Q2 |
| NFR-05 | Page response | p95 under 200 ms server time for admin and status pages | Lightweight motto |
| NFR-06 | Memory | RSS under 100 MB at NFR-01 load. An uploaded image adds up to about 110 MB while a PNG is compressed and 164 MB at worst, one at a time ([Q67](../decisions/2026-12-23-ticket-images.md)). | Lightweight motto |
| NFR-07 | Binary size | Under 30 MB | Lightweight motto |
| NFR-08 | Start time | Serving in under 2 s with a 1 GB database | Fast restart under systemd |
| NFR-09 | Database size | Under 2 GB at NFR-01 with 7-day raw retention | 720 k rows a day, about 60 bytes per row, plus indexes |
| NFR-10 | Availability | 99.9 % per instance. The peer instance detects an outage within period + grace of its heartbeat. | Q15, T2 |
| NFR-11 | Data loss on crash | No lost alerts (outbox). At most the last check result per monitor. | Reliability motto |
| NFR-12 | Backup | Daily, 7 kept. RPO 24 h. | US-33 |

These numbers are the targets that [12](12-incident-engine.md) and [13](13-check-scheduler.md) refer to.

Measured against NFR-05 on a release build with 290 000 check rows: a project's Monitors list took 6 ms for one monitor and 169 ms for a full project of 100. The hourly buckets read each monitor through the `check_results(monitor_id, checked_at)` index. An earlier single join let the query planner scan every project's results: 1.8 s for one monitor on a debug build.

## 8.2 Limits

No list is unbounded. No page renders every row of a list that can grow: it reads one page and paginates. A capped list is refused at insert past its cap (422 with a plain message), and its read uses the same number as its `LIMIT`. Projects have no cap. Source: `src/platform/caps.rs`; tests: `tests/limits.rs` and `tests/projects.rs`.

| What | Cap | At the cap |
| --- | --- | --- |
| Projects per page of the project list | 20 | No cap on projects; the list pages on the server, with search |
| Accounts per instance | 500 | Invite and `admin create` refused |
| Monitors per project | 100 | New monitor refused |
| Heartbeats per project | 100 | New heartbeat refused |
| Live API keys per project | 20 | New key refused; settings also shows the newest 20 revoked |
| Addresses per email alert card | 20 | Card not saved |
| Pins per user: projects, and monitors and heartbeats in each project | 6 each | The seventh pin is refused |
| Locations per instance | 10 | New location refused |
| Ids in one batch action | 100, the per-project cap | Request refused |
| Open maintenance windows per project (scheduled or active) | 20 | New window refused |
| Maintenance windows per page | 20 | The list pages on the server |
| Test alerts per project, all cards together | 6 a minute | 429 `too_many_tries` |
| Alert cards in each section of a project (incidents, tickets), besides the owner's | 10 | Card not added |
| Status updates per incident | 50 | Update refused |
| Open manual incidents per project | 20 | New manual incident refused |
| Tickets per board column | 25 a page | The newest show; Show more loads the next page; the header counts all. Done links to a paged list. |
| Rows per page of the cross-project Incidents and Tickets lists | 25 | The list pages on the server |
| Releases per page of a changelog | 25 | The team list and the public index page |
| Sealed secrets per project | 20, each up to 4 KB | New secret refused |
| Headers per monitor | 20, each value up to 4 KB; body up to 64 KB | Monitor not saved |
| Tickets per digest email | 50 listed | The email says how many more wait |
| Images per ticket | 4, each 10 MB or less and 15 MB together, 25 megapixels (13 for a WebP or a progressive JPEG, 6 for another JPEG in more than one pass) | The form is refused and no ticket is filed |
| Updates per incident on the status page | 10 | The newest show |
| Incidents in the status JSON | 200 | The newest show |
| Incidents on the status page | Every open one; 10 resolved of the last 7 days | Older ones are on the history page, 25 per page |
| Systems with daily bars on the status page | Problems plus 12 | The rest are a plain list |
| Automatic-incident spans read per window | 10 000 | The oldest are left out of the uptime figure |
| Pings per heartbeat page, checks per monitor page | 25 | An "Older" link pages back |
| Missed heartbeats per write | 50 | The sweep loops |
| Rows per job batch (rollup, outbox and session purge) | 500 | The job loops |
