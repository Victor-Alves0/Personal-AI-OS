// The files of the notes: sending them from the editor, showing them small in
// the notes and large in the viewer. Names and contents come from outside, and
// are only text or pictures here, never part of the page.
const AT_ONCE = 2, // files sent at the same time; the browser opens few connections
  READING = 3, // pictures made small at the same time
  MANY = 10000, // files in a note
  STEP = 60, // files shown at first, and at each time more are asked
  HEAVY = 60e6, // bytes of a picture, over which only the viewer opens it
  STALE = 50 * 60e3, // what was sent is kept for one hour waiting for its note
  VAST = 24e6, // points of a picture, over which the viewer shows a reduced one
  CHUNK = 256 * 1024, // bytes of a text at each time
  SIDE = { s: 160, m: 640 }, // longest side of a small picture
  KEPT = { s: 500, m: 60 }; // small pictures in memory

// What a file is, by its type. The first that matches counts.
const KINDS = [
  [/^image\//, "pic", "Picture", "#b58cff"],
  [/^video\//, "film", "Video", "#ee6fb4"],
  [/^audio\//, "sound", "Audio", "#35d6c5"],
  [/^application\/pdf$/, "pdf", "PDF", "#ff6f61"],
  [/spreadsheet|excel|\/csv|tab-separated/, "sheet", "Spreadsheet", "#4cc26a"],
  [/presentation|powerpoint/, "slides", "Presentation", "#ff9142"],
  [/wordprocessing|msword|opendocument\.text|rtf/, "doc", "Document", "#5a9bff"],
  [/epub/, "book", "Book", "#ffae35"],
  [/rfc822|outlook/, "mail", "Email", "#ffae35"],
  [/zip|tar$|7z|rar|-xz|zstd|compressed/, "pack", "Archive", "#c9a86a"],
  [/^text\/|json|xml|javascript/, "note", "Text", "#a9b4c0"],
];
// What a browser can show by itself. The rest has its data and a download.
const PICTURE = /^image\/(png|jpeg|gif|webp|avif|bmp|svg\+xml)$/,
  FILM = /^video\/(mp4|webm|ogg)$/,
  SOUND = /^audio\/(mpeg|mp3|mp4|webm|ogg|wav|x-wav|wave|flac|x-flac|aac)$/,
  WORDS = /^text\/(?!rtf)|^application\/(json|xml|javascript|[\w.-]+\+(json|xml))$/;

/* Opening a picture and making it small, or a part of it. It takes long for the
   large ones, so it runs in a worker, which is this same file. */
let held = {};
async function reduce({ blob, url, part, to }, signal) {
  if (!blob && held.url === url) blob = held.blob;
  if (!blob) {
    const r = await fetch(url, { signal });
    if (!r.ok) throw new Error("no picture");
    blob = await r.blob();
  }
  // One that is being looked at may be asked again, in parts.
  if (to > SIDE.m) held = { url, blob };
  // A little file may be a little picture, that must not grow.
  const how = blob.size < 3e4 && !part ? {} : { resizeWidth: to, resizeQuality: "medium" };
  return part ? createImageBitmap(blob, ...part, how) : createImageBitmap(blob, how);
}
if (typeof document === "undefined") {
  const on = new Map();
  onmessage = async ({ data: { id, stop, drop, ...job } }) => {
    if (drop) return (held = {});
    if (stop) return on.get(id)?.abort();
    const c = new AbortController();
    on.set(id, c);
    try {
      const b = await reduce(job, c.signal);
      postMessage({ id, b }, [b]);
    } catch {
      postMessage({ id });
    }
    on.delete(id);
  };
}
let hand = null,
  asked = 0;
const answers = new Map();
function work(job, signal) {
  if (!hand) {
    hand = new Worker("files.js", { type: "module" });
    hand.onmessage = ({ data: { id, b } }) => {
      const [ok, no] = answers.get(id) || [];
      answers.delete(id);
      if (ok) b ? ok(b) : no(new Error("no picture"));
      else b?.close();
    };
    hand.onerror = retire;
  }
  return new Promise((ok, no) => {
    const id = ++asked;
    answers.set(id, [ok, no]);
    hand.postMessage({ id, ...job });
    signal?.addEventListener("abort", () => {
      if (!answers.delete(id)) return;
      hand?.postMessage({ id, stop: true });
      no(new Error("stopped"));
    });
  });
}
function retire() {
  hand?.terminate();
  hand = null;
  for (const [, no] of answers.values()) no(new Error("stopped"));
  answers.clear();
}

export function files(ui) {
  const { $, $$, S, esc, t, ic, all, who, dd, loc, api, go, say, pick, editor, key, gone, locked, later, pop, shut, coarse } = ui;

  const kind = (f) => KINDS.find(([r]) => r.test(f.type)) || [0, "file", "File", "#a9a9a9"],
    picture = (f) => PICTURE.test(f.type),
    // Marks that turn the direction of the text would hide what a name ends in.
    shown = (name) => name.replace(/[\u202a-\u202e\u2066-\u2069]/g, ""),
    name = (f) => `<span class="cut" dir="auto" title="${esc(shown(f.name))}">${esc(shown(f.name))}</span>`,
    size = (n) => {
      let i = 0;
      while (n >= 1000 && i < 4) {
        n /= 1000;
        i++;
      }
      return `${n.toLocaleString(loc(), { maximumFractionDigits: i && n < 100 ? 1 : 0 })} ${["B", "KB", "MB", "GB", "TB"][i]}`;
    },
    about = (f) => `${t(kind(f)[2])} · ${size(f.size)}`,
    count = (n) => `${n.toLocaleString(loc())} ${t(n === 1 ? "file" : "files")}`,
    find = (v) => {
      const i = v.lastIndexOf("/"),
        n = all().find((n) => n.id === v.slice(0, i));
      return [n, n?.files.find((f) => f.n === +v.slice(i + 1))];
    },
    // The same file of the same version of a note.
    mark = (n, f) => `${n.id}/${n.h.length}/${f.n}/${f.size}/${S.day || ""}`;

  /* Addresses. Each one is a key given by the program, good while the note is visible. */
  const urls = new Map();
  function link(n, f, again) {
    const k = mark(n, f);
    if (again) urls.delete(k);
    if (!urls.has(k)) {
      const day = S.day ? { at: new Date(S.day * 864e5).toISOString().slice(0, 10) } : {},
        got = api("file-link", { id: n.id, n: f.n, ...day }).then((r) => {
          // Somebody changed the note, and the numbers are of other files now.
          if (r.size != null && r.size !== f.size) throw new Error(t("This note changed. Open it again."));
          return r.url;
        });
      urls.set(k, got);
      got.catch(() => urls.delete(k));
    }
    return urls.get(k);
  }
  /* Of a file that is in the copies and not here. */
  async function bring(n, f, step, on) {
    for (;;) {
      const r = await api("file-bring", { id: n.id, n: f.n });
      if (r === true || r.here) {
        f.here = true;
        later();
        return true;
      }
      if (!on()) return false;
      step(r.done || 0);
      await new Promise((r) => setTimeout(r, 1500));
      if (!on()) return false;
    }
  }
  const save = (n, f) =>
    go(async () => {
      const a = document.createElement("a");
      a.href = (await link(n, f, true)) + "?save";
      a.download = f.name;
      document.body.append(a);
      a.click();
      a.remove();
    });

  /* Small pictures. Each is opened once, only near the screen, outside the
     thread of the page, and only its small copy stays in memory. */
  const made = { s: new Map(), m: new Map() },
    shape = new Map(),
    jobs = new Map(),
    bad = new Set();
  let reading = 0;
  const keep = (z, k, cv) => {
    made[z].delete(k);
    made[z].set(k, cv);
    if (made[z].size > KEPT[z]) made[z].delete(made[z].keys().next().value);
  };
  const shrink = (src, w, h, side) => {
    const k = Math.min(1, side / Math.max(w, h)),
      cv = document.createElement("canvas");
    cv.width = Math.max(1, Math.round(w * k));
    cv.height = Math.max(1, Math.round(h * k));
    const c = cv.getContext("2d");
    // Under what is transparent, or a dark drawing could not be seen.
    c.fillStyle = "#f4f4f4";
    c.fillRect(0, 0, cv.width, cv.height);
    c.drawImage(src, 0, 0, cv.width, cv.height);
    return cv;
  };
  async function small(from, side, signal) {
    const b = await work({ ...from, to: side }, signal),
      cv = shrink(b, b.width, b.height, side);
    b.close();
    return cv;
  }
  async function make(n, f, z, signal) {
    for (let again = false; ; again = true) {
      const url = await link(n, f, again);
      if (f.type === "image/svg+xml") {
        const i = new Image();
        i.src = url;
        await i.decode();
        return shrink(i, i.naturalWidth || SIDE[z], i.naturalHeight || SIDE[z], SIDE[z]);
      }
      const cv = await small({ url }, SIDE[z], signal).catch((e) => {
        if (again || signal.aborted) throw e;
      });
      if (cv) return cv;
    }
  }
  const put = (c, src, k) => {
    c.width = src.width;
    c.height = src.height;
    c.getContext("2d").drawImage(src, 0, 0);
    shape.set(k, src.width / src.height);
    c.parentElement.style.setProperty("--r", src.width / src.height);
    c.parentElement.classList.add("ok");
  };
  function want(c) {
    const [n, f] = find(c.dataset.th),
      z = c.dataset.z;
    if (!n || !f || !f.here) return;
    const k = mark(n, f),
      had = made.m.get(k) || made[z].get(k);
    if (had) {
      if (made[z].has(k)) keep(z, k, had);
      return put(c, had, k);
    }
    if (bad.has(k)) return;
    const j = jobs.get(z + k) || { n, f, z, k, to: new Set(), stop: new AbortController() };
    j.to.add(c);
    c.job = j;
    jobs.set(z + k, j);
    next();
  }
  function leave(c) {
    const j = c.job;
    c.job = null;
    if (j) {
      j.to.delete(c);
      if (!j.to.size && jobs.get(j.z + j.k) === j) {
        jobs.delete(j.z + j.k);
        j.stop.abort();
      }
    }
    if (c.width) {
      c.width = c.height = 0;
      c.parentElement?.classList.remove("ok");
    }
  }
  function next() {
    // The last asked is what the person looks at now.
    const j = reading < READING && [...jobs.values()].reverse().find((j) => !j.on);
    if (!j) return;
    j.on = true;
    reading++;
    make(j.n, j.f, j.z, j.stop.signal)
      .then(
        (cv) => {
          if (jobs.get(j.z + j.k) !== j) return;
          keep(j.z, j.k, cv);
          for (const c of j.to) put(c, cv, j.k);
        },
        () => j.stop.signal.aborted || bad.add(j.k),
      )
      .finally(() => {
        for (const c of j.to) c.job = null;
        if (jobs.get(j.z + j.k) === j) jobs.delete(j.z + j.k);
        reading--;
        next();
      });
    next();
  }
  const eyes = new IntersectionObserver(
    (list) => {
      for (const { target: c, isIntersecting: near } of list)
        if (near) want(c);
        else {
          leave(c);
          if (!c.isConnected) eyes.unobserve(c);
        }
    },
    { rootMargin: "400px", scrollMargin: "400px" },
  );
  new MutationObserver((list) => {
    for (const m of list)
      for (const x of m.addedNodes)
        if (x.nodeType === 1) {
          if (x.dataset.th) eyes.observe(x);
          for (const c of x.querySelectorAll("[data-th]")) eyes.observe(c);
        }
  }).observe(document.body, { childList: true, subtree: true });

  /* A file as a small picture, or as the icon of its kind. */
  const face = (n, f, z = "s", k = "") => {
    const r = shape.get(mark(n, f));
    return `<span class="face ${k}" style="--k:${kind(f)[3]}${r ? `;--r:${r}` : ""}">${ic(kind(f)[1])}${picture(f) && f.here && f.size < HEAVY ? `<canvas width="0" height="0" data-th="${esc(n.id)}/${f.n}" data-z="${z}" aria-hidden="true"></canvas>` : ""}${f.here ? "" : `<i class="away">${ic("cloud")}</i>`}</span>`;
  };
  const first = (n) => [...n.files.filter(picture), ...n.files.filter((f) => !picture(f))];
  /* In a row of a list. */
  const sign = (n, max = 2) => {
    if (!n.files.length) return "";
    const some = first(n).slice(0, max),
      rest = n.files.length - some.length;
    return `<span class="sign" role="img" aria-label="${count(n.files.length)}" title="${esc(n.files.slice(0, 8).map((f) => shown(f.name)).join("\n"))}">${some.map((f) => face(n, f)).join("")}${rest ? `<em>+${rest.toLocaleString(loc())}</em>` : ""}</span>`;
  };
  /* In a card. */
  const line = (n, f) => `<span class="doc">${face(n, f)}${name(f)}<small>${size(f.size)}</small></span>`;
  const card = (n) => {
    if (!n.files.length) return "";
    const pics = n.files.filter((f) => picture(f) && f.here).slice(0, 3),
      docs = n.files.filter((f) => !pics.includes(f)),
      some = docs.slice(0, pics.length ? 1 : 2),
      rest = docs.length - some.length;
    return `<span class="bits">${pics.length ? `<span class="pics">${pics.map((f) => face(n, f, pics.length > 1 ? "s" : "m")).join("")}</span>` : ""}${some.map((f) => line(n, f)).join("")}${rest ? `<small>+${count(rest)}</small>` : ""}</span>`;
  };
  /* In the details of a note, where each one opens. */
  const tell = (n, f) =>
      `${shown(f.name)}, ${about(f)}${f.here ? "" : `, ${t("Not on this computer")}`}`,
    tile = (n, f) =>
      `<button class="shot" data-file="${esc(n.id)}/${f.n}" aria-label="${esc(tell(n, f))}" title="${esc(shown(f.name))}">${face(n, f, "m")}</button>`,
    row = (n, f) =>
      `<div class="doc"><button data-file="${esc(n.id)}/${f.n}" aria-label="${esc(tell(n, f))}">${face(n, f)}<span class="what">${name(f)}<small>${about(f)}${f.here ? "" : ` · ${t("Not on this computer")}`}</small></span></button>${f.here ? `<button class="ib" data-save="${esc(n.id)}/${f.n}" title="${t("Download")}" aria-label="${t("Download")} ${esc(shown(f.name))}">${ic("save")}</button>` : ""}</div>`;
  const part = (n, list, from, draw, k) =>
    list
      .slice(from, from + STEP)
      .map((f) => draw(n, f))
      .join("") +
    (list.length > from + STEP
      ? `<button class="btn rest" data-rest="${esc(n.id)}/${from + STEP}" data-of="${k}">${t("Show more")}: ${(list.length - from - STEP).toLocaleString(loc())}</button>`
      : "");
  const sorts = { pics: [(f) => picture(f), tile], docs: [(f) => !picture(f), row] };
  const details = (n) =>
    n.files.length
      ? `<section class="att" aria-label="${t("Files")}">${Object.entries(sorts)
          .map(([k, [is, draw]]) => [k, n.files.filter(is), draw])
          .filter(([, l]) => l.length)
          .map(([k, l, draw]) => `<div class="${k}${l.length === 1 ? " one" : ""}">${part(n, l, 0, draw, k)}</div>`)
          .join("")}</section>`
      : "";

  /* The viewer */
  const V = document.createElement("dialog");
  V.id = "viewer";
  document.body.append(V);
  let list = [],
    at = 0,
    turn = 0,
    lens = null;
  const clear = () => {
    for (const m of $$("video,audio", V)) {
      m.pause();
      m.removeAttribute("src");
      m.load();
    }
    for (const m of $$("img,iframe", V)) m.removeAttribute("src");
    lens = null;
    turn++;
  };
  V.onclose = () => {
    if (V.open) return;
    clear();
    V.innerHTML = "";
    hand?.postMessage({ drop: true });
    list = [];
  };
  const ib = (a, i, l, k = "") =>
    `<button type="button" class="ib ${k}" data-v="${a}" title="${t(l)}" aria-label="${t(l)}">${ic(i)}</button>`;
  function open(l, i) {
    list = l;
    shut();
    if (!V.open) V.showModal();
    view(i);
  }
  const words = { yes: "Its text can be searched", no: "Its text cannot be searched" };
  function view(i) {
    clear();
    at = (i + list.length) % list.length;
    const [n, f] = list[at],
      zoom = picture(f) && f.here,
      many = list.length > 1,
      focus = V.contains(document.activeElement) && document.activeElement.dataset.v;
    V.setAttribute("aria-label", shown(f.name));
    V.innerHTML = `<div class="vtop"><h1 class="cut" dir="auto">${esc(shown(f.name))}</h1>${many ? `<span class="n">${(at + 1).toLocaleString(loc())} / ${list.length.toLocaleString(loc())}</span>` : ""}<span class="grow"></span>${zoom ? ib("out", "minus", "Zoom out", "z") + `<button type="button" class="per" data-v="fit" title="${t("Fit")}" aria-label="${t("Fit")}">100%</button>` + ib("in", "plus", "Zoom in", "z") : ""}${f.here ? ib("save", "save", "Download") : ""}${ib("close", "x", "Close")}</div><div class="vstage"><div class="wait" role="status">${t("Opening")}</div></div>${many ? ib("prev", "left", "Previous file", "side") + ib("next", "right", "Next file", "side") : ""}<div class="vfoot"><span>${about(f)}</span><span id="vdim"></span><span>${dd(n.d)}, ${esc(who(n.by))}</span>${words[f.text] ? `<span>${t(words[f.text])}</span>` : ""}<button type="button" class="cut" data-v="note">${ic("note")}<span class="cut" dir="auto">${esc((n.bare ? t("Open note") : n.x).split("\n")[0].slice(0, 200))}</span></button></div>`;
    ($(`[data-v="${focus}"]`, V) || $('[data-v="close"]', V)).focus();
    const my = turn;
    show(n, f, my).catch((e) => e && my === turn && V.open && data(n, f, e.message));
  }
  /* What cannot be shown has its data. */
  function data(n, f, why) {
    lens = null;
    for (const b of $$(".z,.per", V)) b.remove();
    $(".vstage", V).innerHTML = `<div class="card">${ic(f.here ? kind(f)[1] : "cloud")}<h2 dir="auto">${esc(shown(f.name))}</h2><p>${about(f)}</p>${why ? `<p class="mute">${esc(why)}</p>` : ""}<button type="button" class="btn main" data-v="${f.here ? "save" : "bring"}">${ic("save")}${t(f.here ? "Download" : "Bring to this computer")}</button></div>`;
    $(".vstage .card", V).style.setProperty("--k", kind(f)[3]);
  }
  async function show(n, f, my) {
    const box = $(".vstage", V),
      fresh = () => my === turn && V.open,
      wrong = () => t("This browser could not show it.");
    if (!f.here) return data(n, f, t("This file is not on this computer. It is in your copies."));
    if (picture(f)) {
      for (const again of [false, true]) {
        const i = new Image(),
          url = await link(n, f, again);
        if (!fresh()) return;
        i.alt = shown(f.name);
        i.decoding = "async";
        i.draggable = false;
        const came = new Promise((r) => (i.onload = i.onerror = r));
        i.src = url;
        await came;
        const own = [i.naturalWidth, i.naturalHeight],
          vast = own[0] * own[1] > VAST;
        if (!vast) await i.decode().catch(() => {});
        if (!fresh()) return i.removeAttribute("src");
        if (!own[0]) continue;
        if (vast) {
          // All of its points at once would stop the screen.
          const b = await work({ url, to: Math.round(Math.min(own[0], 4000, (4000 * own[0]) / own[1])) });
          if (!fresh()) return b.close();
          const cv = document.createElement("canvas");
          cv.setAttribute("role", "img");
          cv.setAttribute("aria-label", i.alt);
          cv.width = b.width;
          cv.height = b.height;
          cv.getContext("bitmaprenderer").transferFromImageBitmap(b);
          i.removeAttribute("src");
          box.replaceChildren(cv);
          $("#vdim", V).textContent = own.map((v) => v.toLocaleString(loc())).join(" × ");
          return zooming(box, cv, own, url, fresh);
        }
        box.replaceChildren(i);
        if (f.type === "image/svg+xml") i.className = "svg";
        else $("#vdim", V).textContent = own.map((v) => v.toLocaleString(loc())).join(" × ");
        return zooming(box, i, own);
      }
      return data(n, f, wrong());
    }
    const film = FILM.test(f.type);
    if (film || SOUND.test(f.type)) {
      const m = document.createElement(film ? "video" : "audio"),
        url = await link(n, f, true);
      if (!fresh()) return;
      m.controls = true;
      m.preload = "metadata";
      m.playsInline = true;
      m.setAttribute("aria-label", shown(f.name));
      m.onerror = () => fresh() && data(n, f, wrong());
      m.src = url;
      if (film) box.replaceChildren(m);
      else {
        box.innerHTML = `<div class="card">${ic("sound")}</div>`;
        box.firstChild.append(m);
        box.firstChild.style.setProperty("--k", kind(f)[3]);
      }
      return;
    }
    if (f.type === "application/pdf") {
      if (navigator.pdfViewerEnabled === false) return data(n, f, wrong());
      const p = document.createElement("iframe"),
        url = await link(n, f, true);
      if (!fresh()) return;
      p.title = shown(f.name);
      p.src = url;
      return box.replaceChildren(p);
    }
    if (WORDS.test(f.type)) return read(n, f, box, fresh);
    data(n, f);
  }
  /* A text, some at a time, so that a long one opens at once. */
  async function read(n, f, box, fresh) {
    const pre = document.createElement("pre"),
      more = document.createElement("button");
    let from = 0,
      code = null;
    more.type = "button";
    more.className = "btn";
    const step = async () => {
      more.disabled = true;
      if (from < f.size) {
        const r = await fetch(await link(n, f, !from), { headers: { range: `bytes=${from}-${Math.min(f.size, from + CHUNK) - 1}` } });
        if (!r.ok) throw new Error(t("Could not open the file."));
        let bytes = new Uint8Array(0);
        if (r.status === 206) bytes = new Uint8Array(await r.arrayBuffer());
        else {
          // All of it came: only what fits is read.
          const all = r.body.getReader();
          for (let skip = from; bytes.length < CHUNK;) {
            const { done, value } = await all.read();
            if (done) break;
            const some = value.subarray(Math.min(skip, value.length));
            skip -= value.length - some.length;
            const sum = new Uint8Array(bytes.length + some.length);
            sum.set(bytes);
            sum.set(some, bytes.length);
            bytes = sum;
          }
          all.cancel();
        }
        if (!fresh()) return;
        code ||= new TextDecoder(coding(bytes, bytes.length >= f.size));
        from += bytes.length;
        if (!bytes.length) from = f.size;
        pre.append(code.decode(bytes, { stream: from < f.size }));
      }
      more.disabled = false;
      more.hidden = from >= f.size;
      more.textContent = `${t("Show more")}: ${size(f.size - from)}`;
    };
    pre.tabIndex = 0;
    pre.dir = "auto";
    pre.setAttribute("aria-label", shown(f.name));
    more.onclick = () => go(step);
    await step();
    if (!fresh()) return;
    const d = document.createElement("div");
    d.className = "words";
    d.append(pre, more);
    if (!f.size) pre.innerHTML = `<span class="mute">${t("Empty file")}</span>`;
    box.replaceChildren(d);
  }
  /* Most texts are UTF-8. An old one with accents is not valid as such. */
  function coding(b, whole) {
    if (b[0] === 0xff && b[1] === 0xfe) return "utf-16le";
    if (b[0] === 0xfe && b[1] === 0xff) return "utf-16be";
    try {
      new TextDecoder("utf-8", { fatal: true }).decode(b, { stream: !whole });
      return "utf-8";
    } catch {
      return "windows-1252";
    }
  }
  /* A picture to zoom and drag. */
  function zooming(box, i, own, url, fresh) {
    let sharp = null,
      soon = 0,
      k = 1,
      x = 0,
      y = 0,
      far = 0,
      moved = 0;
    const on = new Map(),
      // Up to four times its own size, and at least eight times the fitted one.
      most = () => Math.max(8, (4 * own[0]) / (i.offsetWidth || 1)),
      put = () => {
        const w = Math.max(0, (i.offsetWidth * k - box.clientWidth) / 2),
          h = Math.max(0, (i.offsetHeight * k - box.clientHeight) / 2);
        x = Math.max(-w, Math.min(w, x));
        y = Math.max(-h, Math.min(h, y));
        i.style.transform = `translate(${x}px,${y}px) scale(${k})`;
        box.classList.toggle("big", k > 1);
        const part = i.className === "svg" ? k : (i.offsetWidth * k) / own[0];
        $(".per", V).textContent = Math.round(part * 100).toLocaleString(loc()) + "%";
        sharp?.remove();
        sharp = null;
        clearTimeout(soon);
        if (url && i.offsetWidth * k * devicePixelRatio > i.width) soon = setTimeout(detail, 250);
      },
      /* Over a reduced picture at rest, the part on the screen with all its points. */
      detail = async () => {
        const w = i.offsetWidth * k,
          h = i.offsetHeight * k,
          left = (box.clientWidth - w) / 2 + x,
          top = (box.clientHeight - h) / 2 + y,
          a = Math.max(0, left),
          b = Math.max(0, top),
          cw = Math.min(box.clientWidth, left + w) - a,
          ch = Math.min(box.clientHeight, top + h) - b,
          z = own[0] / w,
          mine = soon,
          part = [(a - left) * z, (b - top) * z, cw * z, ch * z].map(Math.round),
          map = await work({ url, part, to: Math.round(Math.min(part[2], cw * devicePixelRatio)) }).catch(() => null);
        if (!map) return;
        if (mine !== soon || !fresh()) return map.close();
        sharp = document.createElement("canvas");
        sharp.className = "sharp";
        sharp.width = map.width;
        sharp.height = map.height;
        sharp.getContext("bitmaprenderer").transferFromImageBitmap(map);
        sharp.style.cssText = `left:${a}px;top:${b}px;width:${cw}px;height:${ch}px`;
        box.append(sharp);
      },
      point = (e) => {
        const r = box.getBoundingClientRect();
        return [e.clientX - r.left - r.width / 2, e.clientY - r.top - r.height / 2];
      },
      to = (f, a = 0, b = 0) => {
        const now = Math.max(1, Math.min(most(), k * f));
        x = a - ((a - x) * now) / k;
        y = b - ((b - y) * now) / k;
        k = now;
        put();
      };
    lens = {
      to,
      big: () => k > 1,
      pan(a, b) {
        x += a;
        y += b;
        put();
      },
      fit() {
        k = 1;
        x = y = 0;
        put();
      },
    };
    box.onwheel = (e) => {
      e.preventDefault();
      to(Math.exp(-e.deltaY * 0.0016), ...point(e));
    };
    box.ondblclick = (e) => (k > 1 ? lens.fit() : to(Math.max(2.5, own[0] / i.offsetWidth), ...point(e)));
    box.onpointerdown = (e) => {
      if (e.button) return;
      on.set(e.pointerId, [e.clientX, e.clientY]);
      moved = far = 0;
      try {
        box.setPointerCapture(e.pointerId);
      } catch {}
    };
    box.onpointermove = (e) => {
      const was = on.get(e.pointerId);
      if (!was) return;
      const now = [e.clientX, e.clientY];
      if (on.size === 2) {
        const o = [...on].find(([id]) => id !== e.pointerId)[1],
          d = (p) => Math.hypot(p[0] - o[0], p[1] - o[1]) || 1;
        moved = 1;
        to(d(now) / d(was), ...point({ clientX: (now[0] + o[0]) / 2, clientY: (now[1] + o[1]) / 2 }));
      } else if (k > 1) lens.pan(now[0] - was[0], now[1] - was[1]);
      else far += now[0] - was[0];
      on.set(e.pointerId, now);
    };
    box.onpointerup = box.onpointercancel = (e) => {
      if (!on.delete(e.pointerId) || e.type !== "pointerup" || moved || k > 1) return;
      // A finger to the side goes to another file.
      if (e.pointerType !== "mouse" && Math.abs(far) > 60 && list.length > 1) view(at + (far < 0 ? 1 : -1));
    };
    new ResizeObserver(() => i.isConnected && put()).observe(box);
    put();
  }
  const DO = {
    close: () => V.close(),
    prev: () => view(at - 1),
    next: () => view(at + 1),
    in: () => lens?.to(1.4),
    out: () => lens?.to(1 / 1.4),
    fit: () => lens?.fit(),
    save: () => save(...list[at]),
    note() {
      const id = list[at][0].id;
      V.close();
      pick(id);
    },
    bring(b) {
      const [n, f] = list[at],
        my = turn;
      b.disabled = true;
      b.textContent = t("Bringing");
      bring(
        n,
        f,
        (done) => (b.textContent = `${t("Bringing")} ${size(done)} / ${size(f.size)}`),
        () => my === turn && V.open,
      ).then(
        (ok) => ok && my === turn && V.open && view(at),
        (e) => e && my === turn && V.open && data(n, f, e.message),
      );
    },
  };
  V.onclick = (e) => {
    const b = e.target.closest("[data-v]");
    if (b) DO[b.dataset.v](b);
  };
  V.onkeydown = (e) => {
    if (e.ctrlKey || e.metaKey || e.altKey) return;
    const own = e.target.closest("video,audio,pre"),
      step = { ArrowLeft: [80, 0], ArrowRight: [-80, 0], ArrowUp: [0, 80], ArrowDown: [0, -80] }[e.key];
    if (own && e.key !== "PageUp" && e.key !== "PageDown") return;
    if (own?.matches("pre")) return;
    if (step && lens?.big()) lens.pan(...step);
    else if ((e.key === "ArrowLeft" || e.key === "PageUp") && list.length > 1) view(at - 1);
    else if ((e.key === "ArrowRight" || e.key === "PageDown") && list.length > 1) view(at + 1);
    else if (e.key === "+" || e.key === "=") DO.in();
    else if (e.key === "-") DO.out();
    else if (e.key === "0") DO.fit();
    else return;
    e.preventDefault();
  };

  document.addEventListener("click", (e) => {
    const b = e.target.closest("[data-file],[data-save],[data-rest]");
    if (!b) return;
    e.preventDefault();
    const d = b.dataset;
    if (d.rest) {
      const i = d.rest.lastIndexOf("/"),
        n = all().find((n) => n.id === d.rest.slice(0, i)),
        [is, draw] = sorts[d.of],
        box = b.parentElement;
      if (!n) return;
      b.insertAdjacentHTML("beforebegin", part(n, n.files.filter(is), +d.rest.slice(i + 1), draw, d.of));
      const to = b.nextElementSibling || b.previousElementSibling;
      b.remove();
      (to || box.lastElementChild)?.focus?.();
      return;
    }
    const [n, f] = find(d.file || d.save);
    if (!f) return;
    if (d.save) return save(n, f);
    // In a note, all of its files. In an article, those it shows.
    const wiki = b.closest(".wk"),
      seen = new Set(),
      l = wiki
        ? $$("[data-file]", wiki)
            .filter((x) => !seen.has(x.dataset.file) && seen.add(x.dataset.file))
            .map((x) => find(x.dataset.file))
            .filter((x) => x[1])
        : Object.values(sorts).flatMap(([is]) => n.files.filter(is).map((f) => [n, f]));
    open(l, Math.max(0, l.findIndex((x) => x[0] === n && x[1] === f)));
  });

  /* Names to keep: what every system and the vault accept. */
  const bytes = (s) => new TextEncoder().encode(s).length,
    cutname = (s) => {
      const i = s.lastIndexOf(".");
      return i > 0 && s.length - i <= 12 ? [s.slice(0, i), s.slice(i)] : [s, ""];
    },
    fits = (stem, end) => {
      const l = [...stem];
      while (l.length && bytes(l.join("") + end) > 255) l.pop();
      return l.join("") + end;
    },
    clean = (s) => {
      s = (s.toWellFormed?.() ?? s).replace(/[\p{Cc}/\\]/gu, " ").trim();
      return /^\.{0,2}$/.test(s) ? t("File") : fits(...cutname(s));
    },
    unique = (s, taken) => {
      const [stem, end] = cutname(s);
      for (let i = 2; taken.has(s.toLowerCase()); i++) s = fits(stem, ` (${i})${end}`);
      return s;
    };
  /* A dropped folder gives the files inside it. */
  async function inside(x) {
    if (x instanceof File) return [x];
    if (x.isFile) return [await new Promise((ok, no) => x.file(ok, no))];
    const from = x.createReader(),
      out = [];
    for (;;) {
      const some = await new Promise((ok, no) => from.readEntries(ok, no));
      if (!some.length) return out;
      for (const s of some) {
        out.push(...(await inside(s)));
        if (out.length > MANY) return out;
      }
    }
  }
  const dropped = (d) => {
    const l = [...d.items]
      .filter((i) => i.kind === "file")
      .map((i) => {
        const x = i.webkitGetAsEntry?.();
        return x?.isDirectory ? x : i.getAsFile();
      })
      .filter(Boolean);
    return Promise.all(l.map(inside)).then((x) => x.flat());
  };

  /* The files of a note being written. */
  let desk = null;
  function tray(d, n, changed) {
    const box = $(".tray", d),
      items = (n?.files || []).map((f) => ({ ...f, keep: f.n, was: f.name, state: "kept", of: f })),
      left = new Map();
    let due = false,
      alive = true;
    box.innerHTML = '<div class="list"></div><p class="sum" role="status"></p>';
    const rows = $(".list", box),
      sum = $(".sum", box),
      running = () => items.filter((i) => i.state === "wait" || i.state === "send").length,
      failed = () => items.filter((i) => i.state === "fail").length;

    const draw = (it) => {
      const r = document.createElement("div");
      r.className = "item";
      r.item = it;
      it.el = r;
      r.innerHTML = `${it.of ? face(n, it.of) : `<span class="face"></span>`}<div class="what"><div class="nm"></div><small></small></div><button type="button" class="ib" data-t="again" title="${t("Try again")}" aria-label="${t("Try again")}">${ic("hist")}</button><button type="button" class="ib" data-t="name">${ic("pen")}</button><button type="button" class="ib" data-t="drop">${ic("x")}</button><div class="line" role="progressbar" aria-valuemin="0" aria-valuemax="100"><i></i></div>`;
      rows.append(r);
      if (!it.of && /^image\/(?!svg)/.test(it.type) && it.size < HEAVY) left.set(r, it);
      if (left.has(r)) near.observe(r);
      paint(it);
      named(it);
    };
    // The picture that is being sent comes from the disk, not from the vault.
    const near = new IntersectionObserver((l) => {
      for (const e of l) {
        const it = e.isIntersecting && left.get(e.target);
        if (!it) continue;
        left.delete(e.target);
        near.unobserve(e.target);
        small({ blob: it.file }, SIDE.s).then(
          (cv) => {
            $(".face", it.el).append(cv);
            $(".face", it.el).classList.add("ok");
          },
          () => {},
        );
      }
    });
    const named = (it) => {
      $(".nm", it.el).innerHTML = name(it);
      const say = (k, l) => {
        const b = $(`[data-t=${k}]`, it.el);
        b.title = t(l);
        b.setAttribute("aria-label", `${t(l)} ${shown(it.name)}`);
      };
      say("name", "Rename");
      say("drop", it.state === "wait" || it.state === "send" ? "Cancel" : "Remove");
    };
    const rest = (s) => {
      const u = s < 90 ? ["second", Math.max(1, Math.ceil(s / 5) * 5)] : s < 5400 ? ["minute", Math.round(s / 60)] : ["hour", Math.round(s / 360) / 10];
      return t("{time} left").replace("{time}", () => new Intl.NumberFormat(loc(), { style: "unit", unit: u[0], unitDisplay: "short" }).format(u[1]));
    };
    const paint = (it) => {
      const r = it.el,
        p = it.size ? Math.min(1, it.sent / it.size) : 0,
        pc = Math.floor(p * 100),
        k = $(".face", r),
        line = $(".line", r);
      r.dataset.state = it.state;
      if (!it.of) {
        k.style.setProperty("--k", kind(it)[3]);
        if (k.dataset.i !== kind(it)[1]) {
          k.dataset.i = kind(it)[1];
          $("svg", k)?.remove();
          k.insertAdjacentHTML("afterbegin", ic(kind(it)[1]));
        }
      }
      $("i", line).style.width = p * 100 + "%";
      line.setAttribute("aria-valuenow", pc);
      line.setAttribute("aria-label", shown(it.name));
      $("small", r).textContent =
        it.state === "wait"
          ? `${size(it.size)} · ${t("Waiting")}`
          : it.state === "send"
            ? p >= 1
              ? `${size(it.size)} · ${t("Finishing")}`
              : [`${pc}%`, `${size(it.sent)} / ${size(it.size)}`, ...(it.speed ? [`${size(it.speed)}/s`, rest((it.size - it.sent) / it.speed)] : [])].join(" · ")
            : it.state === "fail"
              ? it.why
              : about(it) + (it.of && !it.here ? ` · ${t("Not on this computer")}` : "");
    };
    const total = () => {
      const on = items.filter((i) => !i.keep),
        go = running(),
        no = failed();
      box.hidden = !items.length;
      sum.textContent = !go && !no ? "" : [go && `${t("Sending")}: ${go}`, no && `${t("Not sent")}: ${no}`, `${t("Ready")}: ${on.length - go - no}`].filter(Boolean).join(" · ");
    };
    const soon = (it) => {
      it.due = true;
      if (due) return;
      due = true;
      requestAnimationFrame(() => {
        due = false;
        for (const i of items)
          if (i.due) {
            i.due = false;
            if (i.el.isConnected) paint(i);
          }
      });
    };
    const set = (it, state, why) => {
      it.state = state;
      it.why = why;
      paint(it);
      named(it);
      total();
      pump();
      if (alive) changed();
    };
    function send(it) {
      const x = new XMLHttpRequest();
      let past = [[performance.now(), 0]];
      it.x = x;
      it.sent = it.speed = 0;
      // The browser reads it from the disk as it goes.
      x.open("POST", "/file?name=" + encodeURIComponent(it.name));
      x.setRequestHeader("x-paios", key());
      x.setRequestHeader("content-type", "application/octet-stream");
      x.upload.onprogress = (e) => {
        const now = performance.now();
        it.sent = Math.min(e.loaded, it.size);
        past.push([now, it.sent]);
        while (past.length > 2 && now - past[0][0] > 4000) past.shift();
        const took = now - past[0][0];
        if (took > 600) it.speed = ((it.sent - past[0][1]) / took) * 1000;
        soon(it);
      };
      x.onload = () => {
        it.x = null;
        if (x.status === 401) return gone();
        if (x.status === 423) return locked();
        let j = {};
        try {
          j = JSON.parse(x.responseText);
        } catch {}
        if (x.status !== 200 || !j.ok?.upload) return set(it, "fail", j.error || t("Could not send it."));
        it.upload = j.ok.upload;
        it.type = j.ok.type || it.type;
        it.size = j.ok.size ?? it.size;
        it.when = Date.now();
        set(it, "done");
      };
      x.onerror = () => {
        it.x = null;
        set(it, "fail", t("Could not send it."));
      };
      set(it, "send");
      x.send(it.file);
    }
    function pump() {
      if (!alive) return;
      const on = items.filter((i) => i.state === "send").length,
        it = on < AT_ONCE && items.find((i) => i.state === "wait");
      if (it) send(it);
    }
    const taken = (but) => new Set(items.filter((i) => i !== but).map((i) => i.name.toLowerCase()));
    function add(l) {
      if (!alive || !l.length) return;
      const room = MANY - items.length,
        names = taken();
      if (l.length > room) say("A note may have up to 10,000 files.", 6000);
      for (const file of l.slice(0, Math.max(0, room))) {
        const it = { file, type: file.type || "", size: file.size, state: "wait", sent: 0, here: true };
        it.name = unique(clean(file.pasted || file.name), names);
        names.add(it.name.toLowerCase());
        items.push(it);
        draw(it);
      }
      rows.lastElementChild.scrollIntoView({ block: "nearest" });
      total();
      pump();
      changed();
    }
    function rename(it) {
      const nm = $(".nm", it.el),
        f = document.createElement("input");
      f.value = it.name;
      f.setAttribute("aria-label", t("Name"));
      f.dir = "auto";
      nm.replaceChildren(f);
      f.focus();
      f.setSelectionRange(0, cutname(it.name)[0].length);
      let over = false;
      const end = (ok) => {
        if (over) return;
        const v = f.value.trim();
        if (ok && v !== it.name) {
          const why = /^\.{0,2}$/.test(v) || /[\p{Cc}/\\]/u.test(v) ? "This name cannot be used." : bytes(v) > 255 ? "This name is too long." : taken(it).has(v.toLowerCase()) ? "There is another file with this name." : "";
          if (why) {
            say(why, 4000);
            return f.isConnected && f.focus();
          }
          it.name = v;
        }
        over = true;
        named(it);
        changed();
      };
      f.onblur = () => end(!/[\p{Cc}/\\]|^\s*\.{0,2}\s*$/u.test(f.value) && bytes(f.value) <= 255 && !taken(it).has(f.value.trim().toLowerCase()));
      f.onkeydown = (e) => {
        if (e.key !== "Enter" && e.key !== "Escape") return;
        e.preventDefault();
        e.stopPropagation();
        end(e.key === "Enter");
        if (over) $("[data-t=name]", it.el).focus();
      };
    }
    box.onclick = (e) => {
      const b = e.target.closest("[data-t]");
      if (!b) return;
      const it = b.closest(".item").item;
      if (b.dataset.t === "name") rename(it);
      else if (b.dataset.t === "again") set(it, "wait");
      else {
        const to = it.el.nextElementSibling || it.el.previousElementSibling;
        it.x?.abort();
        items.splice(items.indexOf(it), 1);
        it.el.remove();
        left.delete(it.el);
        ($("[data-t=drop]", to || undefined) || $("#ed")).focus();
        total();
        pump();
        changed();
      }
    };
    for (const it of items) draw(it);
    total();
    const self = {
      add,
      tell: () => changed(),
      running,
      failed,
      count: () => items.length,
      /* What the note must say about its files, or nothing if they did not change. */
      list() {
        const same = items.length === (n?.files.length || 0) && items.every((i) => i.keep && i.name === i.was);
        return same
          ? undefined
          : items.map((i) => (i.keep ? { keep: i.keep, ...(i.name === i.was ? {} : { name: i.name }) } : { upload: i.upload, name: i.name }));
      },
      /* Sends again what the program does not have any more. */
      refresh(why) {
        const old = items.filter((i) => i.state === "done" && (why ? !i.twice && why.includes(i.upload) : Date.now() - i.when > STALE));
        for (const i of old) {
          if (why) i.twice = true;
          set(i, "wait");
        }
        return old.length > 0;
      },
      end() {
        alive = false;
        near.disconnect();
        for (const i of items) {
          i.x?.abort();
          if (i.state === "send" || i.state === "wait") i.state = "gone";
        }
        if (desk === self) desk = null;
      },
    };
    desk = self;
    return self;
  }
  /* The chooser of the system. On a phone it also asks for the camera. */
  function choose(b, add) {
    const ask = (o) => {
      const f = document.createElement("input");
      f.type = "file";
      f.multiple = !o.capture;
      if (o.accept) f.accept = o.accept;
      if (o.capture) f.setAttribute("capture", o.capture);
      f.onchange = () => add([...f.files]);
      f.hidden = true;
      // Some browsers forget one that is not in the page.
      b.after(f);
      f.click();
      f.oncancel = () => f.remove();
    };
    if (!coarse) return ask({});
    const ways = [
        ["cam", "Camera", { accept: "image/*", capture: "environment" }],
        ["pic", "Photos and videos", { accept: "image/*,video/*" }],
        ["file", "Files", {}],
      ],
      el = pop(b, `<div class="opts">${ways.map(([i, l], k) => `<button type="button" data-w="${k}">${ic(i)}${t(l)}</button>`).join("")}</div>`);
    if (el)
      el.onclick = (e) => {
        const w = e.target.closest("[data-w]");
        if (!w) return;
        shut();
        ask(ways[w.dataset.w][2]);
      };
  }

  /* Dropping and pasting. Out of an editor, a dropped file begins a note. */
  const zone = document.createElement("div");
  zone.id = "zone";
  let over;
  const has = (e) => e.dataTransfer?.types.includes("Files"),
    where = () => (V.open ? null : $("#dlg").open ? desk && $("#dlg") : S.open && !S.day ? document.body : null);
  for (const k of ["dragenter", "dragover"])
    document.addEventListener(
      k,
      (e) => {
        if (!has(e)) return;
        // Or the browser would leave the page to open the file.
        e.preventDefault();
        e.stopPropagation();
        const to = where();
        e.dataTransfer.dropEffect = to ? "copy" : "none";
        if (to && zone.parentElement !== to) {
          zone.textContent = t(desk ? "Drop to add to the note" : "Drop to make a note");
          to.append(zone);
        }
        clearTimeout(over);
        over = setTimeout(() => zone.remove(), 300);
      },
      true,
    );
  document.addEventListener(
    "drop",
    (e) => {
      if (!has(e)) return;
      e.preventDefault();
      e.stopPropagation();
      zone.remove();
      if (!where()) return;
      if (!desk) editor();
      const to = desk;
      dropped(e.dataTransfer).then(
        (l) => to.add(l),
        () => say("Could not read what was dropped", 6000),
      );
    },
    true,
  );
  document.addEventListener("paste", (e) => {
    const l = [...(e.clipboardData?.files || [])];
    if (!l.length || !desk || V.open) return;
    // Word and Excel copy a picture of the text beside it: the text is what was meant.
    if (e.clipboardData.types.includes("text/plain") && l.every((f) => f.name === "image.png")) return;
    e.preventDefault();
    const d = new Date(Date.now() - new Date().getTimezoneOffset() * 60e3).toISOString().slice(0, 19).replace("T", " ").replaceAll(":", ".");
    for (const f of l) if (/^image\.\w+$/.test(f.name)) f.pasted = `${t("Picture")} ${d}${f.name.slice(5)}`;
    desk.add(l);
  });

  return {
    ...{ kind, picture, shown, name, size, about, count, face, sign, card, details, tray, choose },
    viewing: () => V.open,
    /* Drops what was of notes that are not visible any more. */
    tidy() {
      const ids = new Set(all().map((n) => n.id));
      for (const m of [urls, shape, made.s, made.m]) for (const k of m.keys()) if (!ids.has(k.slice(0, k.indexOf("/")))) m.delete(k);
      bad.clear();
    },
    /* Nothing stays in the page with the vault locked. */
    forget() {
      desk?.end();
      if (V.open) V.close();
      V.innerHTML = "";
      for (const j of jobs.values()) j.stop.abort();
      retire();
      for (const m of [urls, shape, made.s, made.m, jobs, bad]) m.clear();
    },
  };
}
