# Benchmark

Monita, Uptime Kuma and Gatus did the same work on the same machine, one at a time. Better Stack is a hosted service, so this page compares only its price and its shortest interval.

| | Monita 1.3.0 | Uptime Kuma 2.5.13 | Gatus 5.38.0 | Better Stack |
| --- | --- | --- | --- | --- |
| Memory in use (median) | 3.8 MiB | 159 MiB | 45.9 MiB | — |
| Processor, share of one core (mean) | 0.7% | 9.0% | 2.4% | — |
| Checks completed per minute, of 500 | 500 | 500 | 500 | — |
| Unpacked image (download) | 15.4 MB (7.3 MB) | 1.8 GB (620 MB) | 48.7 MB (24.6 MB) | — |
| Start to first answer, with 500 monitors | 0.08 s | 1.09 s | 0.11 s | — |
| Shortest interval between checks | 30 s | 20 s | Any | 30 s |
| Price a month for 500 monitors and 1 responder | $0 | $0 | $0 | $239 |

Measured on 23 December 2026.

## What each tool did

- Each tool sent an HTTP request to 500 addresses every 60 seconds. One nginx on the same Docker network answered all of them with status 200.
- Each tool ran alone in Docker, in a virtual machine with 2 processor cores and 3 GB of memory, on an Apple M1. The images are the published arm64 ones.
- All three kept their history in SQLite. Monita ran in its `dev` environment, which writes more to its log. Every other setting kept its default value.
- Each tool warmed up for 5 minutes before 5 minutes of measuring.

## How each number was taken

- **Memory** is the median of `docker stats`, read about every 15 seconds. It leaves out the program's own file pages. The resident memory that `top` shows is higher: 10.8 MiB for Monita, 213 MiB for Uptime Kuma and 66.6 MiB for Gatus. The highest `docker stats` value was 4.3 MiB, 163 MiB and 46.2 MiB.
- **Processor** is the mean of the same samples, where 100% is one core.
- **Checks completed** come from the log of the nginx that was checked, so no tool reports on itself. All 500 addresses were checked in each run, and every request got its answer.
- **Unpacked image** is the size of the files in the image. The download in brackets is the size of its compressed layers.
- **Start** is the time from the container's start to the first good answer over HTTP, the median of 5 restarts.
- **Price** for Better Stack is one responder licence at $29 and ten packs of 50 monitors at $21, because the plan includes 10 monitors: 29 + 10 × 21 = $239 a month, billed yearly. Billed monthly it is 34 + 10 × 25 = $284. The prices are from [its price list](https://betterstack.com/pricing), read on 23 December 2026.

## What the numbers do not show

- The addresses answered at once from the same machine over plain HTTP. Checks of real sites over HTTPS take more processor time and memory in every tool.
- Better Stack includes phone calls and text messages, and it runs outside your network. Monita sends neither, and it needs a server of yours, as Uptime Kuma and Gatus do.
- Uptime Kuma sends to more than 90 notification services. Its standard image, the one measured here, includes the Chromium browser and the MariaDB database server. Its slim image leaves them out, and is a 183 MB download.
- Gatus reads its checks from a configuration file, and Uptime Kuma and Monita keep them in a database that you edit on a page.
- This is one run on one machine. Expect other values on yours.

## Run it yourself

You need Docker and [Bun](https://bun.sh), and about 35 minutes. The script removes the containers it started.

```sh
git clone https://github.com/PT-Perkasa-Pilar-Utama/monita.git
cd monita
bun scripts/benchmark/run.ts
```

It writes one JSON file for each tool to `target/benchmark/`. If you find a setting that is unfair to a tool, please [open an issue](https://github.com/PT-Perkasa-Pilar-Utama/monita/issues).

Sources: [Uptime Kuma](https://github.com/louislam/uptime-kuma), [Gatus](https://github.com/TwiN/gatus), [Better Stack pricing](https://betterstack.com/pricing).
