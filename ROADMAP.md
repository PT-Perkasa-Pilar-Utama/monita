# Roadmap

Monita 1.4 is stable and in maintenance. This roadmap states the direction. It is a statement of intent, not a contract, and it carries no dates: a small team sets its pace by capacity.

For released work, see [CHANGELOG.md](CHANGELOG.md).

## Now: maintenance

- Keep dependencies current and the supply chain checked: monthly Dependabot updates, actions pinned by commit SHA, `cargo deny` in CI, and an attestation on every release.
- Fix reported bugs, and answer security reports within the times in [SECURITY.md](SECURITY.md).
- Keep the footprint small: one binary, one SQLite file, and the memory and size targets in [spec 08](docs/technical-specs/08-non-functional-requirements.md).

## Done in 1.4

- A Linux program of 9.4 MB with the pages inside, down from 13.9 MB, at about the same speed.
- Pages that show only what needs a look: badges for exceptions, one panel at a time, and less text.

## Done in 1.3

- Images on tickets, from the team, a reporter or the API, compressed without loss and saved on the server or in an S3-compatible bucket ([decisions](docs/decisions/2026-12-23-ticket-images.md)).
- Status pages in Indonesian beside English, and a **Ticket** page that fits a laptop screen ([decisions](docs/decisions/2026-12-23-public-pages.md)).

## Done in 1.2

[The v1.2 decision](docs/decisions/2026-11-23-v1.2-scope.md) added reporting:

- A project's summary report and an incident's report as PDF, and the summary by email every week or month ([#17](https://github.com/PT-Perkasa-Pilar-Utama/monita/issues/17)).
- Post-mortems on resolved incidents, emailed to a list on publish or downloaded.
- A compact Projects view of icons in their state's colour ([#18](https://github.com/PT-Perkasa-Pilar-Utama/monita/issues/18)).

## Done in 1.1

[The v1.1 decision](docs/decisions/2026-10-19-v1.1-scope.md) closed the gaps a comparison with Uptime Kuma and Gatus found:

- TCP and DNS checks ([#9](https://github.com/PT-Perkasa-Pilar-Utama/monita/issues/9)) and ICMP ping ([#7](https://github.com/PT-Perkasa-Pilar-Utama/monita/issues/7)).
- Discord, Telegram, ntfy and PagerDuty alerts ([#10](https://github.com/PT-Perkasa-Pilar-Utama/monita/issues/10)).
- Maintenance windows ([#11](https://github.com/PT-Perkasa-Pilar-Utama/monita/issues/11)).
- Two-factor sign-in ([#12](https://github.com/PT-Perkasa-Pilar-Utama/monita/issues/12)).
- A warning before a TLS certificate expires ([#8](https://github.com/PT-Perkasa-Pilar-Utama/monita/issues/8)).
- Checks from more than one place, with `monita probe` ([#6](https://github.com/PT-Perkasa-Pilar-Utama/monita/issues/6)).
- Alert cards instead of fixed alert settings, ticket cards, and a global Telegram bot that a super admin sets up once.
- Pause for a monitor or heartbeat, and batch pause, resume and delete.
- API key scopes (`ref_ids`, `read`, `write`) and a project key API under `/api/v1/projects/{slug}`.
- Pins for projects, monitors and heartbeats.
- Reclassify an incident as planned work or a false alarm.
- Edit a maintenance window.
- SQLite through rusqlite in place of Turso.
- The security audit fixes of 2026-10-27, in the [1.1.0 changelog](CHANGELOG.md).

Smaller known gaps are [GitHub issues](https://github.com/PT-Perkasa-Pilar-Utama/monita/issues).

## Later, with a decision first

Each of these needs a decision in [docs/decisions/](docs/decisions/) before a pull request:

- DNS record types other than A and AAAA, which need a resolver library.
- Microsoft Teams Adaptive Cards as a webhook format.
- Recurring maintenance windows, and two-factor sign-in required for everyone.
- An alert when a location's probe goes silent, and charts per location.
- Text-message or phone alerts and on-call rotations; single sign-on.

## Proposing changes

Open an issue to discuss direction, or a pull request for a concrete change. See [CONTRIBUTING.md](CONTRIBUTING.md) and [GOVERNANCE.md](GOVERNANCE.md).
