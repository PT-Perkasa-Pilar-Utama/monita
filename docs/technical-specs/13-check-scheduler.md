# 13. Check Scheduler

One loop drives every timed job in Monita: monitor checks, heartbeat deadlines, the daily rollup, retention, backup, digest and the outbox. Other docs and task cards cite this file and do not restate it.

## 13.1 Decision matrix

| Concern | Decision | Rationale |
| --- | --- | --- |
| Driver | One tokio loop that ticks every 1 s and reads due work from the database | T3. Edits apply on the next tick. A restart resumes. |
| Monitor due | `next_check_at <= now` and `paused_at IS NULL`. A location's claim skips a paused monitor too. Resume sets the monitor due at once. | Indexed column. Pause: v1.1 Q38. |
| Claim | Before the probe starts, set `next_check_at` one interval after the time the check was due. Half an interval behind or more: `now + interval_s`. | A slow probe is never picked twice. A late start is caught up, so 500 checks a minute stay 500 on a slow disk, and two checks never run right after each other. |
| Concurrency | `tokio::sync::Semaphore` with `settings.check_concurrency` permits (50), re-read every tick | Q10 |
| Batch size | Reads up to `check_concurrency` due monitors, each project's oldest first, then each project's second, and claims at most `available_permits` of them | The loop never queues more than it can run. |
| Fair share | While another project has a due monitor, no project holds more than half of the slots (at least 1). A slot that no other project wants still goes to a project past its half. The rule is `pick` in `checks/scheduler.rs`; the count of held slots lives in memory. | Security audit 2026-10-27, v1.1 Q52: one project's silent servers held every slot and delayed other projects' checks. Ceiling: inside one project, more hung monitors than slots still delay that project's own healthy monitors. With `check_concurrency = 1` there is no share to keep. |
| New monitor offset | `next_check_at = now + 5 + rand(0..interval_s - 5)` | Q10. Spreads load. |
| Interval edit | `next_check_at = now + 5 + rand(0..interval_s - 5)` | Same spreading |
| Heartbeat due | `deadline_at <= now` and `paused_at IS NULL`. The loop sends `HeartbeatMissed`, then sets `deadline_at = NULL`. Resume sets `deadline_at = now + period_s + grace_s`. | One miss signal per outage |
| Ping | `deadline_at = now + period_s + grace_s` | Q7 |
| Hand resolve | A TL's Resolved on a heartbeat's incident sets `deadline_at = now + period_s + grace_s` and forgets a held `/fail` text (`checks::rearm_heartbeat`) | Without it nothing watches the heartbeat until its next ping. Migration 0012 repaired heartbeats left without a deadline. |
| New heartbeat | `deadline_at = created_at + period_s + grace_s` | A job that never pings still alerts. |
| Daily jobs | Run when the UTC hour has passed and `settings.last_<job>_day` is not today. A failed job waits 10 minutes, then runs again. A rerun is safe: the digest moves its ticket watermark in the same transaction that queues its emails, so a rerun after a failed day marker sends nothing new; a backup only overwrites that day's file; a prune failure is logged and does not fail the backup. | One loop, no cron crate |
| Liveness | An `AtomicI64` holds the last tick time. `/healthz` reads it. | T5 |
| Reset safety | Each tick holds one shared read guard on `AppState.gate` until its probes finish writing. A ping holds one while it is stored. Reset-state takes the write guard. | No stale result lands after a reset. |

## 13.2 Tick

```text
every 1 s:
  last_tick = now
  permits = semaphore.available_permits()
  for m in SELECT ... FROM monitors WHERE next_check_at <= now ORDER BY next_check_at LIMIT permits:
      UPDATE monitors SET next_check_at = now + interval_s WHERE id = m.id
      spawn with permit:
          r = run_check(m)        (reads the monitor's secret just before the probe)
          tx: INSERT check_results; ev = incidents::observe(Monitor(m.id), signal(r)); notify::send(ev)
  for h in SELECT ... FROM heartbeats WHERE deadline_at <= now:
      tx: UPDATE heartbeats SET deadline_at = NULL; ev = observe(Heartbeat(h.id), HeartbeatMissed); send(ev)
          (up to caps::MISSED_BATCH = 50 per write; the sweep loops)
  outbox::deliver_due()          (spawned, one at a time)
  daily jobs, each once per UTC day:
      00:10  rollup yesterday into daily_summaries, then delete check_results, pings and their slots older than 7 days,
             outbox rows older than 30 days, expired sessions and invites
      00:20  delete ticket images with no ticket, file first (decisions Q70)
      01:00  backup
      MONITA_DIGEST_UTC_HOUR  ticket digest
```

## 13.2a Results inside a maintenance window (v1.1 Q46)

Checks keep running during a window (spec 12 section 12.3a). When the scheduler, a location's results or a ping stores a result, it asks `maintenance::covers` for the source at the result's time. The answer sets `in_window` on the new `check_results` or `pings` row (migration 0045). The row keeps its real `ok` or `kind`.

| Reader | Rule |
| --- | --- |
| Slots, daily rollup, charts, sparklines | A good result is `ok OR in_window`, so a held failure counts as good and leaves no red. |
| Monitor and heartbeat charts | Each window over the source draws as a grey striped band (`maintenance::spans`), titled "Maintenance: <title>, <duration>". |
| Checks and pings tables | They show the failure as it happened. |
| Incidents | None open, as before. |

A deleted monitor or heartbeat takes its results with it. Its incidents stay in the incident list, but the project chart and the pulse bars skip them.

## 13.3 Performance targets

| Target | Value | Source |
| --- | --- | --- |
| Lateness p95 | under 2 s | NFR-03 |
| Tick cost with nothing due | under 2 ms | Two indexed queries |
| Throughput | 500 checks/min with 50 slots and 10 s timeouts | NFR-01: worst case 50 slots × 6 checks/min = 300 timed-out checks/min, so a mass outage delays checks. Accepted. |

## 13.4 Constraints

- Probes never hold a DB transaction open while waiting on the network.
- One write transaction per check result. Monita has one writer at a time, so writes are short.
- On shutdown (SIGTERM) the HTTP server stops, then Monita takes the write side of `AppState.gate`. The loop stops claiming, because its next tick waits behind that guard. Running probes, a delivery pass, daily jobs and a ping being stored hold read guards. Monita waits up to 10 s for them, then exits.

## 13.5 Contract it produces

```text
src/checks/scheduler.rs   pub fn spawn(state: AppState) -> JoinHandle<()>
src/checks/retention.rs   pub async fn run(db: &Db, now: i64) -> anyhow::Result<()>
```

## 13.6 What this does NOT do

| Non-goal | Where it lives |
| --- | --- |
| Decide incidents | [12](12-incident-engine.md) |
| Deliver email | `notify::delivery` (`spawn_delivery`, `deliver_due`) (the loop only triggers it) |
| Run on more than one instance against one DB | Out of scope. See [02 section 2.5](02-system-architecture.md#25-replication-model). |

## 13.7 Open follow-ups


- Check concurrency above 50, if a mass outage delays checks too much. Trigger: lateness p95 over 10 s during an outage.
- Resolved 2026-10-16: writes go through one writer connection behind a mutex ([05 section 5.8.5](05-module-definitions.md#585-database-access)). Revisit only if write lock wait p95 exceeds 50 ms.
