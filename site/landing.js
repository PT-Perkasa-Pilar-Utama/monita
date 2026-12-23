// The landing page's behaviour: the outage that plays as you scroll, and the switches further down.
// Without it, the steps read as a list and every section shows its first choice.
(() => {
  const all = (sel, from = document) => [...from.querySelectorAll(sel)];

  // ---------- The outage ----------
  const story = document.querySelector("[data-story]");
  if (story) {
    // The response time as the app's chart draws it: calm, then no answer at all, then calm again.
    const [WIDTH, HEIGHT, FAILS, RECOVERS] = [1600, 270, 800, 1280];
    const height = (x) => 104 + 15 * Math.sin(x / 47) + 9 * Math.sin(x / 19 + 1) + 6 * Math.sin(x / 8.3) + (x > RECOVERS ? 52 * Math.exp((RECOVERS - x) / 45) : 0);
    const trace = (from, to) => {
      const p = [];
      for (let x = from; x <= to; x += 10) p.push([x, HEIGHT - height(x)]);
      return p;
    };
    const line = (p) => `M${p.map(([x, y]) => `${x} ${y.toFixed(1)}`).join("L")}`;
    const parts = [trace(0, FAILS), trace(RECOVERS, WIDTH)];
    story.querySelector("[data-trace]").setAttribute("d", parts.map(line).join(""));
    story.querySelector("[data-fill]").setAttribute("d", parts.map((p) => `${line(p)}L${p.at(-1)[0]} ${HEIGHT}L${p[0][0]} ${HEIGHT}Z`).join(""));

    const CLOCK = ["02:15", "02:14", "02:15", "02:16", "02:18", "02:21"];
    // How far the line is drawn at the start and the end of each step. The first screen is the moment
    // of the alert, so the second goes back to just before it.
    const DRAWN = [[900, 900], [690, 840], [840, 960], [960, 1080], [1080, 1270], [1310, 1600]];
    const drawn = story.querySelector("[data-drawn]");
    const dot = story.querySelector("[data-now]");
    const hero = story.querySelector("[data-hero]");
    const texts = [hero, ...all("[data-at]", story)];
    const clocks = all("[data-clock]", story);
    const bar = document.querySelector(".topbar");
    let step = -1;
    let queued = false;
    const update = () => {
      queued = false;
      const box = story.getBoundingClientRect();
      const share = Math.min(1, Math.max(0, -box.top / (box.height - window.innerHeight)));
      const at = Math.min(share * texts.length, texts.length - 0.001);
      const now = Math.floor(at);
      const [from, to] = DRAWN[now];
      const x = from + (to - from) * (at - now);
      const down = x > FAILS && x < RECOVERS;
      drawn.setAttribute("width", String(x));
      dot.classList.toggle("is-down", down);
      dot.style.setProperty("--x", `${(x / WIDTH) * 100}%`);
      dot.style.setProperty("--y", String(down ? 0.06 : height(x) / HEIGHT));
      story.style.setProperty("--gone", String(Math.min(100, Math.max(0, ((x - FAILS) / (RECOVERS - FAILS)) * 100))));
      bar.classList.toggle("night", box.bottom > bar.offsetHeight);
      if (now === step) return;
      step = now;
      story.dataset.step = String(now);
      texts.forEach((el, i) => el.classList.toggle("is-now", i === now));
      hero.inert = now !== 0;
      clocks.forEach((el) => (el.textContent = CLOCK[now]));
    };
    story.classList.add("is-live");
    const later = () => {
      if (!queued) requestAnimationFrame(update);
      queued = true;
    };
    window.addEventListener("scroll", later, { passive: true });
    window.addEventListener("resize", later);
    update();
  }

  // ---------- Drawn to scale: another measure ----------
  const scale = document.querySelector("[data-scale]");
  if (scale) {
    const buttons = all("[data-measure]", scale);
    buttons.forEach((b) =>
      b.addEventListener("click", () => {
        buttons.forEach((o) => o.setAttribute("aria-pressed", String(o === b)));
        all("[data-values]", scale).forEach((tool) => {
          const { k, text } = JSON.parse(tool.dataset.values)[b.dataset.measure];
          tool.style.setProperty("--k", k);
          tool.querySelector("b").textContent = text;
        });
        scale.querySelector("[data-about]").textContent = b.dataset.measureAbout;
      }),
    );
  }

  // ---------- A closer look: one part open at a time ----------
  const looks = document.querySelector("[data-looks]");
  if (looks) {
    const buttons = all("[data-look]", looks);
    buttons.forEach((b) =>
      b.addEventListener("click", () => {
        buttons.forEach((o) => {
          o.setAttribute("aria-expanded", String(o === b));
          document.getElementById(o.getAttribute("aria-controls")).hidden = o !== b;
        });
        all("[data-shot]", looks).forEach((s) => s.classList.toggle("is-on", s.dataset.shot === b.dataset.look));
      }),
    );
  }

  // ---------- Tabs: connect and install ----------
  all("[data-tabs]").forEach((tabs) => {
    const buttons = all('[role="tab"]', tabs);
    const select = (i, focus) => {
      buttons.forEach((b, n) => {
        b.setAttribute("aria-selected", String(n === i));
        b.tabIndex = n === i ? 0 : -1;
        document.getElementById(b.getAttribute("aria-controls")).hidden = n !== i;
      });
      if (focus) buttons[i].focus();
    };
    buttons.forEach((b, i) => {
      b.addEventListener("click", () => select(i, false));
      b.addEventListener("keydown", (e) => {
        const step = { ArrowRight: 1, ArrowDown: 1, ArrowLeft: -1, ArrowUp: -1 }[e.key];
        if (!step) return;
        e.preventDefault();
        select((i + step + buttons.length) % buttons.length, true);
      });
    });
    select(0, false);
  });
})();
