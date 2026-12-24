// OmakaseBSD: one shared clock drives the mixer, the lanes and the fugu.
(() => {
  const BPM = 96;
  const STEP_MS = 60000 / BPM / 4; // sixteenth notes
  const reduce = matchMedia("(prefers-reduced-motion: reduce)");
  const root = document.documentElement;

  // Draw the step lanes and x . o notation from their patterns.
  const lanes = [...document.querySelectorAll("[data-pattern]")].map((el) => {
    const box = el.querySelector(".steps");
    const note = el.querySelector(".notation");
    const cells = [...el.dataset.pattern].map((ch) => {
      if (note) {
        const s = document.createElement("span");
        s.textContent = ch;
        if (ch !== ".") s.className = "hit";
        note.appendChild(s);
      }
      const i = document.createElement("i");
      if (ch === "x") i.className = "x";
      else if (ch === "o") i.className = "o";
      box.appendChild(i);
      return i;
    });
    return { el, cells, playing: el.classList.contains("play") };
  });

  // Mixer channels behave as tabs, quantized to the next beat (instant under reduced motion).
  const chans = [...document.querySelectorAll(".ch")];
  const title = document.getElementById("ch-title");
  const status = document.getElementById("ch-status");
  const text = document.getElementById("ch-text");
  let active = chans[0];
  let cued = null;

  chans.forEach((c) => {
    const tag = c.querySelector(".ch-tag");
    c.dataset.origTag = tag ? tag.textContent : "";
  });

  const applyChannel = (ch) => {
    if (cued) {
      cued.classList.remove("cued");
      const ct = cued.querySelector(".ch-tag");
      if (ct) ct.textContent = cued.dataset.origTag;
      cued = null;
    }
    active = ch;
    chans.forEach((c) => {
      const on = c === ch;
      c.setAttribute("aria-selected", on);
      c.tabIndex = on ? 0 : -1;
    });
    title.textContent = ch.dataset.title;
    status.textContent = ch.dataset.status;
    status.className = "tag" + (ch.dataset.state === "active" ? " tag-live" : "");
    text.textContent = ch.dataset.text;
  };

  const select = (ch, focus) => {
    if (focus) ch.focus();
    if (ch === active && !cued) return;
    if (reduce.matches || !timer) {
      applyChannel(ch);
      return;
    }
    if (cued && cued !== ch) {
      cued.classList.remove("cued");
      const prevTag = cued.querySelector(".ch-tag");
      if (prevTag) prevTag.textContent = cued.dataset.origTag;
    }
    cued = ch;
    ch.classList.add("cued");
    const tag = ch.querySelector(".ch-tag");
    if (tag) tag.textContent = "cued";
    status.textContent = "cued · next beat";
    status.className = "tag tag-cued";
  };

  chans.forEach((c, i) => {
    c.tabIndex = i === 0 ? 0 : -1;
    c.addEventListener("click", () => select(c));
    c.addEventListener("keydown", (e) => {
      const d = { ArrowDown: 1, ArrowRight: 1, ArrowUp: -1, ArrowLeft: -1 }[e.key];
      if (e.key === "Home") { e.preventDefault(); select(chans[0], true); }
      else if (e.key === "End") { e.preventDefault(); select(chans[chans.length - 1], true); }
      else if (d) { e.preventDefault(); select(chans[(i + d + chans.length) % chans.length], true); }
    });
  });

  // Clock.
  const barEl = document.getElementById("bar");
  const beatEl = document.getElementById("beat");
  // Logo sprite: the pixel fugu, puffed at rest, bursting on the beat or on hover.
  const sprite = (N, puff) => {
    const c = new Map();
    const put = (x, y, col) => { x = Math.round(x); y = Math.round(y); c.set(x + "," + y, [x, y, col]); };
    const G = "#5cff3d", M = "#ff45cf", A = "#ffb000", K = "#000";
    const cx = N / 2 - 1, cy = N / 2, rx = N * (puff ? 0.3 : 0.27), ry = N * (puff ? 0.3 : 0.19);
    for (let y = 0; y < N; y++) for (let x = 0; x < N; x++)
      if (((x - cx) / rx) ** 2 + ((y - cy) / ry) ** 2 <= 1) put(x, y, y > cy + ry * 0.3 ? A : G);
    const tx = Math.round(cx + rx);
    for (let i = 1; i <= Math.round(N * 0.16); i++) for (let j = -i; j <= i; j++) put(tx + i - 1, cy + j * 0.9, M);
    for (let i = 0; i < 3; i++) for (let j = 0; j <= i; j++) put(cx + 1 + j, cy + i, M);
    const n = puff ? 14 : 8;
    for (let i = 0; i < n; i++) {
      const th = (i / n) * 2 * Math.PI + 0.22, k = puff ? 1.28 : 1.2;
      const x = cx + rx * k * Math.cos(th), y = cy + ry * k * Math.sin(th);
      if (x < cx + rx * 0.8) {
        put(x, y, G);
        if (puff) put(cx + rx * 1.45 * Math.cos(th), cy + ry * 1.45 * Math.sin(th), G);
      }
    }
    const ex = Math.round(cx - rx * 0.5), ey = Math.round(cy - ry * 0.3);
    for (const [a, b] of [[0, 0], [1, 0], [0, 1], [1, 1]]) put(ex + a, ey + b, K);
    put(ex, ey, "#fff");
    put(cx - rx, cy + 1, K);
    put(cx - rx + 1, cy + 1, K);
    return [...c.values()];
  };
  const draw = (el, N, pad, puff, burst) => {
    if (!el) return;
    const u = 200 / N;
    const rects = sprite(N, puff).map(([x, y, col], i) => {
      const px = (x + (x - N / 2) * burst * (1 + (i % 5) * 0.14)) * u;
      const py = (y + (y - N / 2) * burst * (1 + (i % 3) * 0.2)) * u;
      return `<rect x="${px.toFixed(1)}" y="${py.toFixed(1)}" width="${(u + 0.3).toFixed(1)}" height="${(u + 0.3).toFixed(1)}" fill="${col}"/>`;
    });
    el.innerHTML = `<svg viewBox="${-pad} ${-pad} ${200 + 2 * pad} ${200 + 2 * pad}" shape-rendering="crispEdges">${rects.join("")}</svg>`;
  };
  const fugu = document.querySelector(".fugu-art");
  const fuguStep = (p) => {
    const k = p >= 26 ? (31 - p) * 0.07 : p >= 20 ? (p - 19) * 0.07 : 0;
    draw(fugu, 28, 18, p >= 12, k);
  };

  const mark = document.querySelector(".mark");
  const markFugu = document.querySelector(".mark-fugu");
  let bursting = null;
  const burstMark = () => {
    if (reduce.matches || bursting) return;
    const frames = [1, 2, 3, 4, 5, 6, 5, 4, 3, 2, 1, 0];
    bursting = setInterval(() => {
      draw(markFugu, 16, 8, true, frames.shift() * 0.07);
      if (!frames.length) { clearInterval(bursting); bursting = null; }
    }, 90);
  };
  draw(markFugu, 16, 8, true, 0);
  mark.addEventListener("pointerenter", burstMark);
  mark.addEventListener("focus", burstMark);
  let step = 0, bar = 1, timer = null, next = 0;

  const tick = () => {
    const s = step % 16;
    const prev = (s + 15) % 16;
    for (const l of lanes) {
      if (!l.playing) continue;
      l.cells[prev].classList.remove("now");
      l.cells[s].classList.add("now");
    }
    if (s % 4 === 0) {
      if (cued) applyChannel(cued);
      beatEl.textContent = s / 4 + 1;
      root.classList.toggle("on-beat", true);
      setTimeout(() => root.classList.remove("on-beat"), STEP_MS);
      audio.beat(s === 0);
    }
    if (s === 0) {
      barEl.textContent = String(bar).padStart(4, "0");
      bar++;
    }
    if (step % 2 === 0) fuguStep(step % 32);
    step++;
  };

  const loop = () => {
    tick();
    next += STEP_MS;
    timer = setTimeout(loop, Math.max(0, next - performance.now()));
  };
  const start = () => {
    if (timer || reduce.matches || document.hidden) return;
    next = performance.now();
    loop();
  };
  const stop = () => {
    clearTimeout(timer);
    timer = null;
    if (cued) applyChannel(cued);
    lanes.forEach((l) => l.cells.forEach((c) => c.classList.remove("now")));
    fuguStep(12);
  };
  document.addEventListener("visibilitychange", () => (document.hidden ? stop() : start()));
  reduce.addEventListener("change", () => (reduce.matches ? stop() : start()));

  // Optional click track. Off until asked for.
  const audio = {
    ctx: null, on: false,
    beat(accent) {
      if (!this.on || !this.ctx) return;
      const t = this.ctx.currentTime;
      const o = this.ctx.createOscillator();
      const g = this.ctx.createGain();
      o.type = "sine";
      o.frequency.setValueAtTime(accent ? 150 : 1800, t);
      if (accent) o.frequency.exponentialRampToValueAtTime(45, t + 0.18);
      g.gain.setValueAtTime(accent ? 0.5 : 0.06, t);
      g.gain.exponentialRampToValueAtTime(0.001, t + (accent ? 0.22 : 0.04));
      o.connect(g).connect(this.ctx.destination);
      o.start(t);
      o.stop(t + 0.25);
    },
  };
  const btn = document.getElementById("sound");
  const label = document.getElementById("sound-label");
  btn.addEventListener("click", () => {
    audio.on = !audio.on;
    if (audio.on && !audio.ctx) audio.ctx = new AudioContext();
    if (audio.ctx) audio.on ? audio.ctx.resume() : audio.ctx.suspend();
    btn.setAttribute("aria-pressed", audio.on);
    label.textContent = audio.on ? "sound on" : "sound off";
    start();
  });

  start();
})();

// A link to a USB guide opens its row, also where the browser does not do it by itself.
(() => {
  const reveal = () => {
    let el = null;
    try { el = document.getElementById(decodeURIComponent(location.hash.slice(1))); } catch { return; }
    const row = el && el.closest("details");
    if (!row || row.open) return;
    row.open = true;
    el.scrollIntoView();
  };
  addEventListener("hashchange", reveal);
  reveal();
})();
