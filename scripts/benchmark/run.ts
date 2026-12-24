/**
 * Measures Monita, ARBO, Uptime Kuma and Gatus on the same work: 500 HTTP checks every 60 seconds against
 * one nginx, each tool alone in Docker. Method and limits: docs/guide/benchmark.md.
 *
 *   bun scripts/benchmark/run.ts [--context <docker context>] [--only monita,arbo] [--warm 300] [--measure 300]
 *
 * `--image <image>` with one `--only` tool measures that image instead, such as a Monita that is not
 * released yet. ARBO has no public image and runs on x86-64 only, so its own Dockerfile builds it here.
 *
 * It writes target/benchmark/<tool>.json and removes what it started. The checks are counted from
 * nginx's own log, so no tool reports on itself.
 */
import { mkdirSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { parseArgs } from "node:util";

const { values: arg } = parseArgs({
  options: {
    context: { type: "string" },
    only: { type: "string" },
    image: { type: "string" },
    warm: { type: "string", default: "300" },
    measure: { type: "string", default: "300" },
  },
});
const WARM = Number(arg.warm);
const MEASURE = Number(arg.measure);
const MONITORS = 500;
const STARTS = 5;
const OUT = join(resolve(import.meta.dir, "../.."), "target/benchmark");
const NET = "monita-bench";
const TARGET = "bench-target";
const TOOL = "bench-tool";
const DATA = "bench-data";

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
const url = (n: number): string => `http://${TARGET}/m/${n}`;

type Tool = {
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

const start = (t: Tool): Promise<string> => docker(["run", "-d", "--name", TOOL, "--network", NET, "-v", `${DATA}:${t.run[0]}`, ...t.run.slice(1), t.image]);
const waitUp = (t: Tool): Promise<string> => inTarget(`until curl -sfL -m 2 -o /dev/null http://${TOOL}:${t.port}${t.health}; do sleep 0.2; done`);

/** Signs in and adds the 500 checks. ARBO is a rewrite of Monita and answers the same calls. */
async function addThroughApi(t: Tool, email: string, password: string): Promise<void> {
  // A project holds 100 monitors, so 500 take five projects.
  await inTarget(`
    set -e; B=http://${TOOL}:${t.port}; J=/tmp/jar
    send() { curl -sf -b $J -c $J -H "Origin: $B" -H 'content-type: application/json' "$@"; }
    send -d '{"email":"${email}","password":"${password}"}' $B/api/ui/login
    for p in 1 2 3 4 5; do
      slug=$(send -d "{\\"name\\":\\"Bench $p\\",\\"homepage_url\\":\\"https://example.com\\"}" $B/api/ui/projects | sed 's/.*"slug":"\\([^"]*\\)".*/\\1/')
      for n in $(seq $(( (p - 1) * 100 + 1 )) $(( p * 100 ))); do
        send -o /dev/null -d "{\\"name\\":\\"check $n\\",\\"kind\\":\\"http\\",\\"url\\":\\"http://${TARGET}/m/$n\\",\\"interval_s\\":\\"60\\",\\"timeout_s\\":\\"10\\",\\"expected_status\\":\\"2xx\\",\\"severity\\":\\"warning\\",\\"is_public\\":false,\\"method\\":\\"GET\\"}" $B/api/ui/projects/$slug/monitors
      done
    done`);
}

const TOOLS: Record<string, Tool> = {
  monita: {
    name: "Monita",
    image: "ghcr.io/pt-perkasa-pilar-utama/monita:1.3.0",
    port: 7466,
    health: "/healthz",
    run: ["/data", "-e", "MONITA_ENV=dev", "-e", `MONITA_BASE_URL=http://${TOOL}:7466`],
    async setUp() {
      const [email, password] = ["bench@example.com", "benchmark-password"];
      await docker(["run", "--rm", "-i", "-v", `${DATA}:/data`, "-e", "MONITA_ENV=dev", this.image, "admin", "create", "--email", email], `${password}\n`);
      await start(this);
      await waitUp(this);
      await addThroughApi(this, email, password);
    },
  },
  arbo: {
    name: "ARBO",
    image: "arbo-monitor:0.1.1",
    build: "https://github.com/ARBO-TEAM/arbo-monitor.git#v0.1.1",
    port: 7466,
    health: "/healthz",
    run: ["/data", "-e", "ARBO_ENV=dev", "-e", `ARBO_BASE_URL=http://${TOOL}:7466`],
    async setUp() {
      const [email, password] = ["bench@example.com", "benchmark-password"];
      await docker(["run", "--rm", "-i", "-v", `${DATA}:/data`, "-e", "ARBO_ENV=dev", this.image, "admin", "create", "--email", email], `${password}\n`);
      await start(this);
      await waitUp(this);
      await addThroughApi(this, email, password);
    },
  },
  kuma: {
    name: "Uptime Kuma",
    image: "louislam/uptime-kuma:2.5.13",
    port: 3001,
    health: "/",
    run: ["/app/data", "-e", "UPTIME_KUMA_DB_TYPE=sqlite"],
    async setUp() {
      await start(this);
      await waitUp(this);
      await Bun.sleep(5_000);
      const rows = Array.from({ length: MONITORS }, (_, i) => `('check ${i + 1}', 1, 1, 60, '${url(i + 1)}', 'http', 'GET', '["200-299"]', 0, 48, 60)`).join(",");
      await docker(
        ["exec", "-i", TOOL, "sqlite3", "/app/data/kuma.db"],
        `PRAGMA busy_timeout = 10000;
         INSERT INTO user (id, username, password, active) VALUES (1, 'bench', 'not a hash, nobody signs in', 1);
         INSERT INTO monitor (name, active, user_id, interval, url, type, method, accepted_statuscodes_json, maxretries, timeout, retry_interval) VALUES ${rows};`,
      );
      // It reads its monitors when it starts.
      await docker(["restart", TOOL]);
    },
  },
  gatus: {
    name: "Gatus",
    image: "twinproduction/gatus:v5.38.0",
    port: 8080,
    health: "/health",
    run: ["/data", "-e", "GATUS_CONFIG_PATH=/data/config.yaml"],
    async setUp() {
      // SQLite, as the other two use, so that all three keep their history over a restart.
      const endpoints = Array.from({ length: MONITORS }, (_, i) => `  - name: check-${i + 1}\n    url: ${url(i + 1)}\n    interval: 60s\n    conditions: ["[STATUS] == 200"]`).join("\n");
      const config = `storage:\n  type: sqlite\n  path: /data/data.db\nendpoints:\n${endpoints}\n`;
      await docker(["run", "--rm", "-i", "-v", `${DATA}:/data`, "nginx:1.29-alpine", "sh", "-c", "cat > /data/config.yaml"], config);
      await start(this);
    },
  },
};

async function clean(): Promise<void> {
  for (const c of [TOOL, TARGET]) await quiet(["rm", "-f", c]);
  await quiet(["volume", "rm", DATA]);
  await quiet(["network", "rm", NET]);
}

const MIB = 1024 * 1024;
const bytes = (s: string): number => {
  const m = /([\d.]+)\s*([KMG]?i?B)/.exec(s);
  if (!m) throw new Error(`not a size: ${s}`);
  return Number(m[1]) * { B: 1, KiB: 1024, MiB: MIB, GiB: 1024 * MIB, kB: 1e3, KB: 1e3, MB: 1e6, GB: 1e9 }[m[2]!]!;
};

/** Seconds from the container's start to its first good answer. The answer is timed by a line that
 * nginx logs right after it, because the shell there has no clock finer than a second. */
async function startSeconds(t: Tool): Promise<number> {
  await docker(["stop", TOOL]);
  const answered = inTarget(`until curl -sfL -m 1 -o /dev/null http://${TOOL}:${t.port}${t.health}; do usleep 5000; done; curl -s -o /dev/null http://127.0.0.1/answered; sleep 0.1; grep ' /answered ' /tmp/checks.log | tail -1`);
  await Bun.sleep(300);
  await docker(["start", TOOL]);
  const at = Number((await answered).split(" ")[0]);
  return at - Date.parse(await docker(["inspect", "-f", "{{.State.StartedAt}}", TOOL])) / 1000;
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
    await docker(["rm", id]);
  }
}

async function measure(key: string): Promise<void> {
  const t = TOOLS[key];
  if (!t) throw new Error(`no tool "${key}": pick from ${Object.keys(TOOLS).join(", ")}`);
  if (arg.image) t.image = arg.image;
  console.log(`${t.name}: ${t.image}`);
  await clean();
  const local = t.build !== undefined || arg.image !== undefined;
  if (!arg.image) await online(() => docker(t.build ? ["build", "-q", "-t", t.image, t.build] : ["pull", "-q", t.image]));
  // The size needs the registry, and a tag's size never changes, so a failed lookup leaves a gap in
  // the result and does not cost the run.
  const download = await (local ? packedBytes(t.image) : online(() => downloadBytes(t.image))).catch((e: Error) => {
    console.error(`  no download size: ${e.message.slice(0, 120)}`);
    return null;
  });
  const unpacked = await unpackedBytes(t.image);
  await docker(["network", "create", NET]);
  await docker(["volume", "create", DATA]);
  await docker(["run", "-d", "--name", TARGET, "--network", NET, "nginx:1.29-alpine"]);
  await inTarget(`cat > /etc/nginx/conf.d/default.conf <<'C'
log_format bench '$msec $uri $status';
server { listen 80; access_log /tmp/checks.log bench; location / { return 200 'ok'; } }
C
nginx -s reload`);
  await t.setUp();
  await waitUp(t);
  console.log(`  ${MONITORS} checks added, warming up for ${WARM} s`);
  await Bun.sleep(WARM * 1000);

  const now = async (): Promise<number> => Number(await inTarget("date -u +%s"));
  const from = await now();
  const mem: number[] = [];
  const cpu: number[] = [];
  const rss: number[] = [];
  while ((await now()) - from < MEASURE) {
    const [c, m] = (await docker(["stats", "--no-stream", "--format", "{{.CPUPerc}};{{.MemUsage}}", TOOL])).split(";");
    cpu.push(Number.parseFloat(c!));
    mem.push(bytes(m!.split("/")[0]!) / MIB);
    const top = (await docker(["top", TOOL, "-eo", "pid,rss"])).split("\n").slice(1);
    rss.push(top.reduce((sum, l) => sum + Number(l.trim().split(/\s+/)[1]), 0) / 1024);
    await Bun.sleep(13_000);
  }
  // Whole intervals, or the count would depend on where the last one was cut.
  const to = from + Math.floor(MEASURE / 60) * 60;
  const log = await inTarget(`awk '$1 >= ${from} && $1 < ${to} && $2 ~ /^\\/m\\// { n++; if ($3 != 200) bad++; if (!seen[$2]++) urls++ } END { print n, urls, bad + 0 }' /tmp/checks.log`);
  const [checks, urls, bad] = log.split(" ").map(Number) as [number, number, number];

  const starts: number[] = [];
  for (let i = 0; i < STARTS; i++) starts.push(await startSeconds(t));
  const result = {
    tool: t.name,
    image: t.image,
    measured_at: new Date().toISOString(),
    seconds_counted: to - from,
    memory_mib: { median: median(mem), max: Math.max(...mem), samples: mem.length },
    rss_mib: { median: median(rss), max: Math.max(...rss) },
    cpu_percent_of_a_core: { mean: cpu.reduce((a, b) => a + b, 0) / cpu.length, median: median(cpu) },
    checks_per_minute: (checks / (to - from)) * 60,
    urls_checked: urls,
    failed: bad,
    start_seconds: { median: median(starts), all: starts },
    image_download_bytes: download,
    image_unpacked_bytes: unpacked,
  };
  mkdirSync(OUT, { recursive: true });
  writeFileSync(join(OUT, `${key}.json`), `${JSON.stringify(result, null, 2)}\n`);
  console.log(JSON.stringify(result, null, 1));
}

if (arg.image && (!arg.only || arg.only.includes(","))) throw new Error("--image goes with one --only tool");
try {
  for (const key of arg.only ? arg.only.split(",") : Object.keys(TOOLS)) await measure(key);
} finally {
  await clean();
}
