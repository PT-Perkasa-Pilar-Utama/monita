<div align="center">

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/assets/brand/logo-on-dark.svg">
  <img src="docs/assets/brand/logo.svg" alt="Monita" width="228">
</picture>

### Know it's down before your users do.

Monita checks the websites and scheduled jobs of every project your team ships, alerts the people you choose when one fails, and shows the outage on a public status page. It runs on your own server as one program with one SQLite file.

[![CI](https://github.com/PT-Perkasa-Pilar-Utama/monita/actions/workflows/ci.yml/badge.svg)](https://github.com/PT-Perkasa-Pilar-Utama/monita/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/PT-Perkasa-Pilar-Utama/monita?color=c4258f)](https://github.com/PT-Perkasa-Pilar-Utama/monita/releases/latest)
[![License: MIT](https://img.shields.io/badge/license-MIT-c4258f)](LICENSE)

**[Website](https://pt-perkasa-pilar-utama.github.io/monita/)** &nbsp;&nbsp;
**[Try the demo](https://pt-perkasa-pilar-utama.github.io/monita/demo/)** &nbsp;&nbsp;
**[Docs](https://pt-perkasa-pilar-utama.github.io/monita/docs/)** &nbsp;&nbsp;
**[Install](#install)**

<a href="https://pt-perkasa-pilar-utama.github.io/monita/"><img src="docs/assets/hero.png" alt="A phone at 02:15 shows an alert from Monita: Checkout API is down, HTTP 503, expected 2xx after 2 checks" width="100%"></a>

</div>

## What it does

- **Monitors** check a website, a TCP port, a DNS name or a host by ping every 30 seconds to 5 minutes, and warn before an HTTPS certificate expires.
- **Heartbeats** wait for your cron jobs to call in, and open an incident when one does not.
- **Incidents** open after two failed checks in a row and alert by email, Slack, Google Chat, Discord, Telegram, ntfy or PagerDuty.
- **Status pages** show 90 days of uptime and the updates your team posts, in English or Indonesian.
- **Tickets** collect bug reports, with images, from the status page or from your own app.
- **Reports and post-mortems** turn a week, a month or one incident into a PDF.
- **Maintenance windows, pause and locations** keep planned work quiet and check from more than one place.
- **Roles, two-factor sign-in and scoped API keys** let one Monita serve a whole IT department.

| Projects | Status page |
| --- | --- |
| <picture><source media="(prefers-color-scheme: dark)" srcset="docs/assets/screens/projects-dark.png"><img src="docs/assets/screens/projects.png" alt="The Projects page: a chart of the last 24 hours with a line for each project"></picture> | <picture><source media="(prefers-color-scheme: dark)" srcset="docs/assets/screens/status-dark.png"><img src="docs/assets/screens/status.png" alt="A public status page: 90 days of uptime for each system"></picture> |

## Benchmark

<a href="docs/guide/benchmark.md"><picture><source media="(prefers-color-scheme: dark)" srcset="docs/assets/benchmark-dark.png"><img src="docs/assets/benchmark.png" alt="Benchmark. memory: Monita 9.2 MiB, ARBO 18.6 MiB, Uptime Kuma 248 MiB, Gatus 75.0 MiB; processor: Monita 0.7%, ARBO 2.0%, Uptime Kuma 10.1%, Gatus 2.9%; size on disk: Monita 9.0 MB (4.7 MB), ARBO 10.9 MB (5.0 MB), Uptime Kuma 1.8 GB (619 MB), Gatus 51.6 MB (26.4 MB); price a month: $0 for each of these, Better Stack $239" width="100%"></picture></a>

Each self-hosted tool ran in Docker on the same machine and checked 500 addresses every minute. Better Stack is hosted, so only its price and interval compare, and its price includes phone calls and text messages. [How we measured it](docs/guide/benchmark.md), with the script to repeat it.

## Install

On a 64-bit Linux server with systemd, 512 MB of memory and 5 GB of disk. On Arm, use `monita_linux_arm64.tar.gz`.

```sh
curl -fsSLO https://github.com/PT-Perkasa-Pilar-Utama/monita/releases/latest/download/monita_linux_amd64.tar.gz
tar -xzf monita_linux_amd64.tar.gz
sudo install -m 0755 monita /usr/local/bin/monita
sudo monita setup
sudo monita service install
```

`monita setup` asks for the public URL, the mail server and the first super admin. Put Caddy or nginx in front of `127.0.0.1:7466` for HTTPS.

To try it on a laptop with Docker, create the first account (it asks for a password of at least 8 characters):

```sh
docker volume create monita-data
docker run --rm -it -v monita-data:/data -e MONITA_ENV=dev ghcr.io/pt-perkasa-pilar-utama/monita:1 admin create --email you@company.co.id
```

Then start Monita and open `http://localhost:7466`:

```sh
docker run -d --name monita -p 127.0.0.1:7466:7466 -v monita-data:/data -e MONITA_ENV=dev ghcr.io/pt-perkasa-pilar-utama/monita:1
```

The [install guide](https://pt-perkasa-pilar-utama.github.io/monita/docs/install/) covers a Docker server, macOS, Windows, upgrades and building from source.

## Send a ping from a cron job

```sh
URL=https://monita.example.com/ping/<token>
if ! out=$(backup.sh 2>&1); then
  printf '%s' "$out" | curl -fsS -m 10 --data-binary @- "$URL/fail"
  exit 1
fi
curl -fsS -m 10 "$URL"
```

A missed deadline opens an incident. A call to `/fail` opens one at once, with the first 1 KB of the body as its cause.

## Docs

The [documentation](https://pt-perkasa-pilar-utama.github.io/monita/docs/) is built from [docs/guide/](docs/guide/).

| Start | Connect | Reference |
| --- | --- | --- |
| [Getting started](docs/guide/getting-started.md) | [Heartbeats and cron](docs/guide/heartbeats.md) | [Technical specs](docs/technical-specs/_index.md) |
| [Install](docs/guide/install.md) | [Alerts and webhooks](docs/guide/alerts.md) | [API specs](docs/api-specs/_index.md) |
| [Configuration](docs/guide/configuration.md) | [Status JSON](docs/guide/status-page.md) | [Limits](docs/guide/limits.md) |
| [Operations](docs/guide/operations.md) | [Tickets API](docs/guide/tickets.md) | [Design system](docs/design-system/) |
| [Locations](docs/guide/locations.md) | [Project API](docs/guide/api.md) | [Benchmark](docs/guide/benchmark.md) |

## Contributing

You need Rust, Bun 1.5, a C compiler and Google Chrome. The Rust version in `rust-toolchain.toml` installs itself.

```sh
make setup    # install the git hooks and the browser-test packages
make run      # start Monita on http://127.0.0.1:7466
make check    # check formatting and lints, then run the Rust tests
make e2e      # run the browser tests on port 18080
```

Read [CONTRIBUTING.md](CONTRIBUTING.md) before you send a change. [CLAUDE.md](CLAUDE.md) holds the project rules and [docs/GLOSSARY.md](docs/GLOSSARY.md) the terms.

Report a security problem privately, as [SECURITY.md](SECURITY.md) describes. Everyone who takes part follows the [Code of Conduct](CODE_OF_CONDUCT.md). [GOVERNANCE.md](GOVERNANCE.md) names the maintainers, [ROADMAP.md](ROADMAP.md) the direction and [CHANGELOG.md](CHANGELOG.md) each release.

## License

Monita is released under the MIT license. Copyright PT. Perkasa Pilar Utama.

The binary embeds the Inter and Geist Mono fonts, which are under the SIL Open Font License 1.1. Their licences are in [licenses/](licenses/) and in every release archive.
