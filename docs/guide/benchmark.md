# Benchmark

Monita, ARBO, Uptime Kuma and Gatus did the same work on the same machine at the same time. Better Stack is a hosted service, so this page compares only its price and its shortest interval.

| | Monita 1.4.0 | ARBO 0.1.1 | Uptime Kuma 2.5.13 | Gatus 5.38.0 | Better Stack |
| --- | --- | --- | --- | --- | --- |
| Resident memory (median) | 9.2 MiB | 18.6 MiB | 248 MiB | 75.0 MiB | — |
| Processor, share of one core | 0.7% | 2.0% | 10.1% | 2.9% | — |
| Checks completed per minute, of 500 | 500 | 500 | 500 | 500 | — |
| Unpacked image (download) | 9.6 MB (5.0 MB) | 10.9 MB (5.0 MB) | 1.8 GB (619 MB) | 51.6 MB (26.4 MB) | — |
| Start to first answer, with 500 monitors | 0.16 s | 0.15 s | 1.69 s | 0.17 s | — |
| Shortest interval between checks | 30 s | 30 s | 20 s | Any | 30 s |
| Price a month for 500 monitors and 1 responder | $0 | $0 | $0 | $0 | $239 |

Measured on 24 December 2026. The image size is that of Monita 1.4.1, which is 0.6 MB larger than 1.4.0 because its checks use HTTP/2 again.

## What each tool did

- Each tool sent an HTTP request to 500 addresses of its own every 60 seconds. One nginx on the same Docker network answered all of them with status 200.
- The machine is a laptop with an Intel Core i5-11400H. Docker ran in Ubuntu 24.04 under WSL 2, with 8 processor threads and 8 GB of memory.
- The four ran at the same time, and each had two processor threads to itself. All kept their history in SQLite, on a volume in memory, so no tool waited for the disk writes of another.
- Uptime Kuma and Gatus are the published x86-64 images. ARBO's image was built from its own Dockerfile at its tag v0.1.1, because its registry is not public. Monita's image was built from the source of the 1.4.0 release.
- Monita and ARBO ran in their `dev` environment, which writes more to their logs. Every other setting kept its default value.
- Measuring began when every tool had checked all of its 500 addresses. That took 6 minutes, because Uptime Kuma starts its monitors one after the other with a pause between them. It then lasted 2 minutes.

## How each number was taken

- **Memory** is the resident memory of the tool's processes, as `top` shows it, the median of a reading about every 5 seconds. `docker stats` leaves out the program's own file and counts the files that the kernel keeps in memory for the tool. It showed 8.1 MiB for Monita, 9.2 MiB for ARBO, 163 MiB for Uptime Kuma and 49.9 MiB for Gatus.
- **Processor** is the processor time that Docker counted for the container, divided by the time that passed. 100% is one core.
- **Checks completed** come from the log of the nginx that was checked, so no tool reports on itself. Every request got its answer.
- **Unpacked image** is the size of the files in the image. The download in brackets is the size of its compressed layers. For Monita and ARBO, which were built on the machine, it is the size of the saved image after gzip.
- **Start** is the time from the container's start to the first good answer over HTTP, the median of 3 restarts.
- **Price** for Better Stack is one responder licence at $29 and ten packs of 50 monitors at $21, because the plan includes 10 monitors: 29 + 10 × 21 = $239 a month, billed yearly. Billed monthly it is 34 + 10 × 25 = $284. The prices are from [its price list](https://betterstack.com/pricing), read on 23 December 2026.

## What the numbers do not show

- The addresses answered at once from the same machine over plain HTTP. Checks of real sites over HTTPS take more processor time and memory in every tool.
- ARBO is a rewrite of Monita 1.3.0 in the Blood language. Its image holds the web pages beside the program, and Monita's program has them inside.
- Better Stack includes phone calls and text messages, and it runs outside your network. Monita sends neither, and it needs a server of yours, as the other three do.
- Uptime Kuma sends to more than 90 notification services. Its standard image, the one measured here, includes the Chromium browser and the MariaDB database server. Its slim image leaves them out.
- Gatus reads its checks from a configuration file, and the other three keep them in a database that you edit on a page.
- This is one run on one machine. Expect other values on yours.

## Run it yourself

You need Docker with 8 processor cores on x86-64, [Bun](https://bun.sh), and about 10 minutes. With fewer cores, or on ARM, where ARBO does not run, name fewer tools with `--only monita,kuma,gatus`. The script removes the containers it started.

```sh
git clone https://github.com/PT-Perkasa-Pilar-Utama/monita.git
cd monita
bun scripts/benchmark/run.ts
```

It writes one JSON file for each tool to `target/benchmark/`. If you find a setting that is unfair to a tool, please [open an issue](https://github.com/PT-Perkasa-Pilar-Utama/monita/issues).

Sources: [ARBO](https://github.com/ARBO-TEAM/arbo-monitor), [Uptime Kuma](https://github.com/louislam/uptime-kuma), [Gatus](https://github.com/TwiN/gatus), [Better Stack pricing](https://betterstack.com/pricing).
