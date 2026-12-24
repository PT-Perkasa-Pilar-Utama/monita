/**
 * Measures Monita, ARBO, Uptime Kuma and Gatus on the same work: 500 HTTP checks every 60 seconds
 * against one nginx. All run at the same time, each on processor cores of its own, because none needs
 * much more than a tenth of one, and with its data in memory, so no tool waits for the disk writes of another.
 * About 10 minutes. Method and limits: docs/guide/benchmark.md.
 *
 *   bun scripts/benchmark/run.ts [--context <docker context>] [--only monita,arbo] [--measure 120]
 *
 * `--monita <image>` measures that image, such as one that is not released yet. ARBO has no public
 * image and runs on x86-64 only, so its own Dockerfile builds it here.
 *
 * It writes target/benchmark/<tool>.json and removes what it started. The checks are counted from
 * nginx's own log, and the rest from the kernel and from Docker, so no tool reports on itself.
 */
import { mkdirSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { parseArgs } from "node:util";

const { values: arg } = parseArgs({
  options: {
    context: { type: "string" },
    only: { type: "string" },
    monita: { type: "string" },
    measure: { type: "string", default: "120" },
  },
});
const MEASURE = Number(arg.measure);
const MONITORS = 500;
const STARTS = 3;
const MIN_WARM_S = 120;
const MAX_WARM_S = 900;
const OUT = join(resolve(import.meta.dir, "../.."), "target/benchmark");
/** What one tool may use, as on a small server. */
const CORES = 2;
const NET = "monita-bench";
const TARGET = "bench-target";

async function docker(args: string[], stdin = ""): Promise<string> {
  const p = Bun.spawn(["docker", ...(arg.context ? ["--context", arg.context] : []), ...args], { stdin: new Blob([stdin]), stdout: "pipe", stderr: "pipe" });
  const [out, err, code] = await Promise.all([new Response(p.stdout).text(), new Response(p.stderr).text(), p.exited]);
  if (code !== 0) throw new Error(`docker ${args.slice(0, 3).join(" ")} exited ${code}: ${err.trim() || out.trim()}`);
  return out.trim();
}
/** For the calls that reach a registry: a dropped connection must not cost a run. */
async function online<T>(call: () => Promise<T>): Promise<T> {
  for (let n = 1; ; n++) {
    try {
      return await call();
    } catch (e) {
      if (n === 10) throw e;
      await Bun.sleep(2_000);
    }
  }
}
const quiet = (args: string[]): Promise<string> => docker(args).catch(() => "");
/** Runs a script in the nginx container, which has curl and sits on the same network. */
const inTarget = (script: string): Promise<string> => docker(["exec", "-i", TARGET, "sh"], script);
const median = (n: number[]): number => [...n].sort((a, b) => a - b)[Math.floor(n.length / 2)]!;
const url = (t: Tool, n: number): string => `http://${TARGET}/${t.key}/${n}`;

type Tool = {
  /** Names its container, its volume and its 500 addresses. */
  key: string;
  name: string;
  image: string;
  /** A Git URL that `docker build` takes, for a tool whose registry has no public image. */
  build?: string;
  port: number;
  /** A path that answers 200 once the tool is up. */
  health: string;
  run: string[];
  /** Adds the 500 checks. It leaves the tool stopped or running. */
  setUp: () => Promise<void>;
};

const box = (t: Tool): string => `bench-${t.key}`;
/** Each tool's cores, filled in before any starts. */
const pinned = new Map<string, string>();
const start = (t: Tool): Promise<string> => docker(["run", "-d", "--name", box(t), "--network", NET, "--cpuset-cpus", pinned.get(t.key)!, "-v", `${box(t)}:${t.run[0]}`, ...t.run.slice(1), t.image]);
const waitUp = (t: Tool): Promise<string> => inTarget(`until curl -sfL -m 2 -o /dev/null http://${box(t)}:${t.port}${t.health}; do sleep 0.2; done`);

/** Signs in and adds the 500 checks. ARBO is a rewrite of Monita and answers the same calls. */
async function addThroughApi(t: Tool, email: string, password: string): Promise<void> {
  // A project holds 100 monitors, so 500 take five projects.
  await inTarget(`
    set -e; B=http://${box(t)}:${t.port}; J=/tmp/jar-${t.key}
    send() { curl -sf -b $J -c $J -H "Origin: $B" -H 'content-type: application/json' "$@"; }
    send -d '{"email":"${email}","password":"${password}"}' $B/api/ui/login
    for p in 1 2 3 4 5; do
      slug=$(send -d "{\\"name\\":\\"Bench $p\\",\\"homepage_url\\":\\"https://example.com\\"}" $B/api/ui/projects | sed 's/.*"slug":"\\([^"]*\\)".*/\\1/')
      for n in $(seq $(( (p - 1) * 100 + 1 )) $(( p * 100 ))); do
        send -o /dev/null -d "{\\"name\\":\\"check $n\\",\\"kind\\":\\"http\\",\\"url\\":\\"http://${TARGET}/${t.key}/$n\\",\\"interval_s\\":\\"60\\",\\"timeout_s\\":\\"10\\",\\"expected_status\\":\\"2xx\\",\\"severity\\":\\"warning\\",\\"is_public\\":false,\\"method\\":\\"GET\\"}" $B/api/ui/projects/$slug/monitors
      done
    done`);
}

const TOOLS: Record<string, Tool> = {
  monita: {
    key: "monita",
    name: "Monita",
    image: "ghcr.io/pt-perkasa-pilar-utama/monita:1.3.0",
    port: 7466,
    health: "/healthz",
    run: ["/data", "-e", "MONITA_ENV=dev", "-e", `MONITA_BASE_URL=http://bench-monita:7466`],
    async setUp() {
      const [email, password] = ["bench@example.com", "benchmark-password"];
      await docker(["run", "--rm", "-i", "-v", `${box(this)}:/data`, "-e", "MONITA_ENV=dev", this.image, "admin", "create", "--email", email], `${password}\n`);
      await start(this);
      await waitUp(this);
      await addThroughApi(this, email, password);
    },
  },
  arbo: {
    key: "arbo",
    name: "ARBO",
    image: "arbo-monitor:0.1.1",
    build: "https://github.com/ARBO-TEAM/arbo-monitor.git#v0.1.1",
    port: 7466,
    health: "/healthz",
    run: ["/data", "-e", "ARBO_ENV=dev", "-e", `ARBO_BASE_URL=http://bench-arbo:7466`],
    async setUp() {
      const [email, password] = ["bench@example.com", "benchmark-password"];
      await docker(["run", "--rm", "-i", "-v", `${box(this)}:/data`, "-e", "ARBO_ENV=dev", this.image, "admin", "create", "--email", email], `${password}\n`);
      await start(this);
      await waitUp(this);
      await addThroughApi(this, email, password);
    },
  },
  kuma: {
    key: "kuma",
    name: "Uptime Kuma",
    image: "louislam/uptime-kuma:2.5.13",
    port: 3001,
    health: "/",
    run: ["/app/data", "-e", "UPTIME_KUMA_DB_TYPE=sqlite"],
    async setUp() {
      await start(this);
      await waitUp(this);
      await Bun.sleep(5_000);
      const rows = Array.from({ length: MONITORS }, (_, i) => `('check ${i + 1}', 1, 1, 60, '${url(this, i + 1)}', 'http', 'GET', '["200-299"]', 0, 48, 60)`).join(",");
      await docker(
        ["exec", "-i", box(this), "sqlite3", "/app/data/kuma.db"],
        `PRAGMA busy_timeout = 10000;
         INSERT INTO user (id, username, password, active) VALUES (1, 'bench', 'not a hash, nobody signs in', 1);
         INSERT INTO monitor (name, active, user_id, interval, url, type, method, accepted_statuscodes_json, maxretries, timeout, retry_interval) VALUES ${rows};`,
      );
      // It reads its monitors when it starts.
      await docker(["restart", "-t", "2", box(this)]);
    },
  },
  gatus: {
    key: "gatus",
    name: "Gatus",
    image: "twinproduction/gatus:v5.38.0",
    port: 8080,
    health: "/health",
    run: ["/data", "-e", "GATUS_CONFIG_PATH=/data/config.yaml"],
    async setUp() {
      // SQLite, as the other two use, so that all three keep their history over a restart.
      const endpoints = Array.from({ length: MONITORS }, (_, i) => `  - name: check-${i + 1}\n    url: ${url(this, i + 1)}\n    interval: 60s\n    conditions: ["[STATUS] == 200"]`).join("\n");
      const config = `storage:\n  type: sqlite\n  path: /data/data.db\nendpoints:\n${endpoints}\n`;
      await docker(["run", "--rm", "-i", "-v", `${box(this)}:/data`, "nginx:1.29-alpine", "sh", "-c", "cat > /data/config.yaml"], config);
      await start(this);
    },
  },
};

async function clean(): Promise<void> {
  for (const c of [TARGET, ...Object.values(TOOLS).map(box)]) await quiet(["rm", "-f", "-v", c]);
  for (const t of Object.values(TOOLS)) await quiet(["volume", "rm", box(t)]);
  await quiet(["network", "rm", NET]);
}

const MIB = 1024 * 1024;

type Counters = { at: number; cpu: number; rss: number; shown: number };
/** `cpu` is Docker's count of processor time since the container started, so nothing is missed
 * between two reads. `rss` is the resident memory of its processes, as `top` shows it. `shown` is what
 * `docker stats` prints, which leaves out the program's file and counts the kernel's file cache. */
async function counters(t: Tool): Promise<Counters> {
  const [json, top] = await Promise.all([
    inTarget(`curl -s --unix-socket /docker.sock 'http://docker/containers/${box(t)}/stats?stream=false&one-shot=true'`),
    docker(["top", box(t), "-eo", "pid,rss"]),
  ]);
  const s = JSON.parse(json) as { read: string; cpu_stats: { cpu_usage: { total_usage: number } }; memory_stats: { usage: number; stats: { inactive_file: number } } };
  const rss = top.split("\n").slice(1).reduce((sum, l) => sum + Number(l.trim().split(/\s+/)[1]), 0) / 1024;
  return { at: Date.parse(s.read) / 1000, cpu: s.cpu_stats.cpu_usage.total_usage / 1e9, rss, shown: (s.memory_stats.usage - s.memory_stats.stats.inactive_file) / MIB };
}

/** Seconds from the container's start to its first good answer. The answer is timed by a line that
 * nginx logs right after it, because the shell there has no clock finer than a second. */
async function startSeconds(t: Tool): Promise<number> {
  await docker(["stop", "-t", "2", box(t)]);
  const answered = inTarget(`until curl -sfL -m 1 -o /dev/null http://${box(t)}:${t.port}${t.health}; do usleep 5000; done; curl -s -o /dev/null http://127.0.0.1/answered/${t.key}; sleep 0.1; grep ' /answered/${t.key} ' /tmp/checks.log | tail -1`);
  await Bun.sleep(300);
  await docker(["start", box(t)]);
  const at = Number((await answered).split(" ")[0]);
  return at - Date.parse(await docker(["inspect", "-f", "{{.State.StartedAt}}", box(t)])) / 1000;
}

/** What a server downloads for its own architecture: the image's compressed layers. */
async function downloadBytes(image: string): Promise<number> {
  const arch = await docker(["version", "-f", "{{.Server.Arch}}"]);
  const all = [JSON.parse(await docker(["manifest", "inspect", "--verbose", image]))].flat() as { Descriptor: { platform?: { architecture: string } }; OCIManifest?: Layers; SchemaV2Manifest?: Layers }[];
  const mine = all.find((m) => m.Descriptor.platform?.architecture === arch) ?? all[0]!;
  return (mine.OCIManifest ?? mine.SchemaV2Manifest)!.layers.reduce((sum, l) => sum + l.size, 0);
}
type Layers = { layers: { size: number }[] };

/** The same for an image built here, which no registry has compressed. */
async function packedBytes(image: string): Promise<number> {
  const p = Bun.spawn(["docker", ...(arg.context ? ["--context", arg.context] : []), "save", image], { stdout: "pipe" });
  let n = 0;
  for await (const chunk of p.stdout.pipeThrough(new CompressionStream("gzip"))) n += chunk.length;
  return n;
}

/** The image's files once unpacked. */
async function unpackedBytes(image: string): Promise<number> {
  const id = await docker(["create", image]);
  try {
    const p = Bun.spawn(["docker", ...(arg.context ? ["--context", arg.context] : []), "export", id], { stdout: "pipe" });
    let n = 0;
    for await (const chunk of p.stdout) n += chunk.length;
    return n;
  } finally {
    await docker(["rm", "-v", id]);
  }
}

/** The image, its size, and what a server downloads for it. A failed size lookup leaves a gap: a
 * tag's size never changes, so it must not cost the run. */
async function fetchImage(t: Tool): Promise<{ download: number | null; unpacked: number }> {
  const local = t.build !== undefined || (t.key === "monita" && arg.monita !== undefined);
  if (t.build) await online(() => docker(["build", "-q", "-t", t.image, t.build!]));
  else if (!local) await online(() => docker(["pull", "-q", t.image]));
  const download = await (local ? packedBytes(t.image) : online(() => downloadBytes(t.image))).catch((e: Error) => {
    console.error(`${t.name}: no download size: ${e.message.slice(0, 120)}`);
    return null;
  });
  return { download, unpacked: await unpackedBytes(t.image) };
}

async function run(tools: Tool[]): Promise<void> {
  const began = Date.now();
  const say = (text: string): void => console.log(`${((Date.now() - began) / 60_000).toFixed(1)} min  ${text}`);
  await clean();
  const cpus = Number(await docker(["info", "-f", "{{.NCPU}}"]));
  if (cpus < tools.length * CORES) throw new Error(`${tools.length} tools need ${tools.length * CORES} processor cores and Docker has ${cpus}: name fewer with --only`);
  tools.forEach((t, i) => pinned.set(t.key, `${i * CORES}-${i * CORES + CORES - 1}`));
  const images = await Promise.all(tools.map(fetchImage));
  say("images ready");

  await docker(["network", "create", NET]);
  // A volume in memory lives while a container holds it, and the nginx holds them all.
  await Promise.all(tools.map((t) => docker(["volume", "create", "--opt", "type=tmpfs", "--opt", "device=tmpfs", "--opt", "o=size=1g,mode=0777", box(t)])));
  await docker(["run", "-d", "--name", TARGET, "--network", NET, "-v", "/var/run/docker.sock:/docker.sock", ...tools.flatMap((t) => ["-v", `${box(t)}:/hold/${t.key}`]), "nginx:1.29-alpine"]);
  await inTarget(`cat > /etc/nginx/conf.d/default.conf <<'C'
log_format bench '$msec $uri $status';
server { listen 80; access_log /tmp/checks.log bench; location / { return 200 'ok'; } }
C
nginx -s reload`);
  await Promise.all(
    tools.map(async (t) => {
      await t.setUp();
      await waitUp(t);
    }),
  );
  say(`${MONITORS} checks added to each, warming up until every tool has checked all of them`);
  // Uptime Kuma starts its monitors one after the other, which takes it over 5 minutes.
  const seen = (t: Tool): Promise<number> => inTarget(`awk '$2 ~ /^\\/${t.key}\\// && !seen[$2]++ { n++ } END { print n + 0 }' /tmp/checks.log`).then(Number);
  await Bun.sleep(MIN_WARM_S * 1000);
  for (const t of tools) {
    while ((await seen(t)) < MONITORS) {
      if (Date.now() - began > MAX_WARM_S * 1000) throw new Error(`${t.name} checked ${await seen(t)} of ${MONITORS} addresses and no more`);
      await Bun.sleep(5_000);
    }
    say(`${t.name} has checked all ${MONITORS}`);
  }

  const now = async (): Promise<number> => Number(await inTarget("date -u +%s"));
  /** The wall clock against the timer that programs wait on. A virtual machine can run one of them
   * slow, and then a tool that waits 60 seconds seems to skip checks. */
  const drift = async (): Promise<number> => {
    const [wall, timer] = (await inTarget("echo $(date -u +%s) $(cut -d' ' -f1 /proc/uptime)")).split(" ").map(Number) as [number, number];
    return wall - timer;
  };
  const clock = await drift();
  const from = await now();
  const reads: Counters[][] = tools.map(() => []);
  do {
    (await Promise.all(tools.map(counters))).forEach((c, i) => reads[i]!.push(c));
    await Bun.sleep(5_000);
  } while ((await now()) - from < MEASURE);
  (await Promise.all(tools.map(counters))).forEach((c, i) => reads[i]!.push(c));
  const off = Math.abs((await drift()) - clock);
  if (off > 1.5) throw new Error(`the machine's clock moved ${off.toFixed(1)} s against its timer, so no count can be trusted`);
  // Whole intervals, or the count would depend on where the last one was cut.
  const seconds = Math.floor(MEASURE / 60) * 60;
  say("measured, now timing the starts");

  mkdirSync(OUT, { recursive: true });
  for (const [i, t] of tools.entries()) {
    const log = await inTarget(`awk '$1 >= ${from} && $1 < ${from + seconds} && $2 ~ /^\\/${t.key}\\// { n++; if ($3 != 200) bad++; if (!seen[$2]++) urls++ } END { print n + 0, urls + 0, bad + 0 }' /tmp/checks.log`);
    const [checks, urls, bad] = log.split(" ").map(Number) as [number, number, number];
    const starts: number[] = [];
    for (let n = 0; n < STARTS; n++) starts.push(await startSeconds(t));
    const [first, last] = [reads[i]![0]!, reads[i]!.at(-1)!];
    const result = {
      tool: t.name,
      image: t.image,
      measured_at: new Date().toISOString(),
      seconds,
      rss_mib: median(reads[i]!.map((c) => c.rss)),
      docker_stats_mib: median(reads[i]!.map((c) => c.shown)),
      cpu_percent_of_a_core: ((last.cpu - first.cpu) / (last.at - first.at)) * 100,
      checks_per_minute: (checks / seconds) * 60,
      urls_checked: urls,
      failed: bad,
      start_seconds: median(starts),
      starts,
      image_download_bytes: images[i]!.download,
      image_unpacked_bytes: images[i]!.unpacked,
    };
    writeFileSync(join(OUT, `${t.key}.json`), `${JSON.stringify(result, null, 2)}\n`);
    say(JSON.stringify(result));
  }
}

const keys = arg.only ? arg.only.split(",") : Object.keys(TOOLS);
const unknown = keys.find((k) => !(k in TOOLS));
if (unknown !== undefined) throw new Error(`no tool "${unknown}": pick from ${Object.keys(TOOLS).join(", ")}`);
if (arg.monita) TOOLS["monita"]!.image = arg.monita;
try {
  await run(keys.map((k) => TOOLS[k]!));
} finally {
  await clean();
}
