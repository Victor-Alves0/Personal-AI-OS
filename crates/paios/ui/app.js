// The screens. They show what the program hands out and ask it for changes;
// every rule about who may see or do something is there, not here.
import { files } from "./files.js";
import { secrets } from "./secrets.js";
import { skills } from "./skills.js";
import { wiki } from "./wiki.js";
const $ = (s, e = document) => e.querySelector(s),
  $$ = (s, e = document) => [...e.querySelectorAll(s)],
  esc = (s) => String(s).replace(/[&<>"']/g, (c) => `&#${c.charCodeAt(0)};`);
const P = {
  vault: "M5 11h14v9H5zM8 11V8a4 4 0 0 1 8 0v3",
  note: "M4 6h16M4 12h16M4 18h10",
  ai: "M12 4v3M5 8h14v10H5zM9 12v2M15 12v2M2.500 12v3M21.500 12v3",
  copy: "M8 8h12v12H8zM16 8V4H4v12h4",
  cog: "M4 7h9M17 7h3M4 17h3M11 17h9M15 5v4M9 15v4",
  find: "M11 5a6 6 0 1 0 0 12 6 6 0 0 0 0-12zM16 16l4 4",
  x: "M6 6l12 12M18 6L6 18",
  eye: "M3 12s3.500-6 9-6 9 6 9 6-3.500 6-9 6-9-6-9-6zM12 10a2 2 0 1 0 0 4 2 2 0 0 0 0-4",
  tag: "M4 4h8l8 8-8 8-8-8zM8 8h.01",
  space: "M3 7h7l2 2h9v10H3z",
  cal: "M4 6h16v14H4zM4 10h16M8 3v4M16 3v4",
  by: "M12 4a4 4 0 1 0 0 8 4 4 0 0 0 0-8zM5 20c0-4 3-6 7-6s7 2 7 6",
  plus: "M12 5v14M5 12h14",
  minus: "M5 12h14",
  sum: "M6 5h12M6 5l6 7-6 7h12",
  hist: "M4.200 9.500A8.200 8.200 0 1 1 3.800 13M4 4.500v5h5M12 7.800V12l3 2",
  usb: "M8 9h8v11H8zM10 9V4h4v5",
  cloud: "M7 18a4 4 0 0 1 0-8 5.500 5.500 0 0 1 10.500 1A3.500 3.500 0 0 1 17 18z",
  repo: "M6 4h12v16H6zM10 4v16",
  ok: "M5 12l5 5 9-10",
  pen: "M5 19l1-4L16 5l3 3L9 18z",
  bin: "M5 7h14M9 7V4h6v3M7 7l1 13h8l1-13",
  down: "M6 9l6 6 6-6",
  left: "M14 6l-6 6 6 6",
  right: "M10 6l6 6-6 6",
  go: "M5 12h14M13 6l6 6-6 6",
  sort: "M7 5v14M4 16l3 3 3-3M17 19V5M14 8l3-3 3 3",
  board: "M4 5h4.500v14H4zM10 5h4.500v9H10zM16 5h4v12h-4z",
  time: "M3 12h18M7 12V7M12 12v5M17 12V6M7 5.500v.01M12 18.500v.01M17 4.500v.01",
  graph:
    "M6 7.500a2 2 0 1 0 0-4 2 2 0 0 0 0 4zM18 9.500a2 2 0 1 0 0-4 2 2 0 0 0 0 4zM11 20.500a2 2 0 1 0 0-4 2 2 0 0 0 0 4zM8 6l8 1.200M7 7.200l3.200 9.500M16.800 9.200L12.200 17",
  dash: "M4 4h7v9H4zM13 4h7v5h-7zM13 11h7v9h-7zM4 15h7v5H4z",
  flow: "M3 9h5v6H3zM16 4h5v6h-5zM16 14h5v6h-5zM8 12h4M16 7h-2a2 2 0 0 0-2 2v6a2 2 0 0 0 2 2h2",
  panel: "M4 5h16v14H4zM9 5v14",
  house: "M4 11l8-7 8 7v9h-5v-6H9v6H4z",
  bag: "M4 8h16v11H4zM9 8V5h6v3M4 13h16",
  heart: "M12 20S4 15 4 9a4 4 0 0 1 8-1.500A4 4 0 0 1 20 9c0 6-8 11-8 11z",
  plane: "M20 4L3 11l7 3 3 7zM10 14l4-4",
  coin: "M12 4a8 8 0 1 0 0 16 8 8 0 0 0 0-16zM14.500 9.500c-1-1.300-5-1.300-5 .7s5 1.400 5 3.400-4 2-5 .7M12 7.500v9",
  book: "M12 7c-2-2-5-2-8-2v13c3 0 6 0 8 2 2-2 5-2 8-2V5c-3 0-6 0-8 2zM12 7v13",
  pot: "M5 10h14v7a3 3 0 0 1-3 3H8a3 3 0 0 1-3-3zM3 10h18M9 7V4M12 7V3M15 7V4",
  bulb: "M9 17h6M10 20h4M8 13a5.500 5.500 0 1 1 8 0c-.8.9-1 2-1 4H9c0-2-.2-3.100-1-4z",
  pin: "M9 4h6l-1 6 3 4H7l3-4zM12 14v6",
  key: "M8 15a4 4 0 1 0 0-8 4 4 0 0 0 0 8M12 11h9v4M17 11v3",
  star: "M12 4l2.400 5.200 5.600.6-4.200 3.800 1.200 5.600L12 16.300 7 19.200l1.200-5.600L4 9.800l5.600-.6z",
  music:
    "M9 18V6l10-2v12M9 18a2.500 2.500 0 1 1-5 0 2.500 2.500 0 0 1 5 0zM19 16a2.500 2.500 0 1 1-5 0 2.500 2.500 0 0 1 5 0z",
  cam: "M4 8h4l2-3h4l2 3h4v11H4zM12 10a3.500 3.500 0 1 0 0 7 3.500 3.500 0 0 0 0-7",
  code: "M8 7l-5 5 5 5M16 7l5 5-5 5M13.500 5l-3 14",
  game: "M7 8h10a4 4 0 0 1 4 5l-1 4c-1 2-3 1-4-1l-1-1H9l-1 1c-1 2-3 3-4 1l-1-4a4 4 0 0 1 4-5zM8 10.500v3M6.500 12h3M16 12h.01",
  gift: "M4 9h16v4H4zM6 13v7h12v-7M12 9v11M12 9S7 9 7 6.500 11 5 12 9c1-4 5-5 5-2.500S12 9 12 9",
  leaf: "M5 19C4 9 10 4 20 4c0 10-5 15-13 13M5 20c2-5 5-8 9-10",
  moon: "M19 14A8 8 0 0 1 10 4a8 8 0 1 0 9 10z",
  filter: "M4 6h16M7 12h10M10 18h4",
  mix: "M3 7h4l10 10h4M3 17h4l3-3M14 10l3-3h4M19 5l2 2-2 2M19 15l2 2-2 2",
  clip: "M19 11.500l-7.500 7.500a4.500 4.500 0 0 1-6.400-6.400L13 4.800a3 3 0 0 1 4.300 4.300l-7.800 7.700a1.500 1.500 0 0 1-2.100-2.100L14.500 7.500",
  save: "M12 4v11M7 10.500l5 5 5-5M5 20h14",
  file: "M6 3.500h8l4 4v13H6zM14 3.500v4h4",
  pic: "M4 5h16v14H4zM4 16l4.500-4.500 4 4 2.500-2.500 5 5M15 9.200a.8.8 0 1 0 0-.01",
  film: "M4 6h11v12H4zM15 10.500l5-3v9l-5-3",
  sound: "M5 10v4M8.500 7v10M12 4v16M15.500 8v8M19 10.500v3",
  pdf: "M6 3.500h8l4 4v13H6zM14 3.500v4h4M9 17.500v-5h1.500a1.500 1.500 0 0 1 0 3H9M14 12.500v5",
  doc: "M6 3.500h8l4 4v13H6zM14 3.500v4h4M9 11.500h6M9 14.500h6M9 17.500h4",
  sheet: "M4 5h16v14H4zM4 10h16M4 14.500h16M10 5v14",
  slides: "M4 5h16v11H4zM12 16v4M8.500 20h7M9 12.500v-2M12 12.500v-4M15 12.500v-3",
  mail: "M4 6h16v12H4zM4 7l8 6 8-6",
  pack: "M5 4h14v16H5zM12 4v2M12 8v2M12 12v1.500M10.500 15.500h3v2h-3z",
  more: "M5 12h.01M12 12h.01M19 12h.01",
  fit: "M4 9V4h5M20 9V4h-5M4 15v5h5M20 15v5h-5",
};
const ic = (n, k = "") => `<svg class="${k}" viewBox="0 0 24 24" aria-hidden="true"><path d="${P[n]}"/></svg>`;
let D0 = 0;
const S = {
  open: false,
  at: "home",
  view: "list",
  mode: "list",
  slim: false,
  subject: null,
  path: "",
  g: {
    tags: true,
    orphans: true,
    color: true,
    arrows: false,
    text: 5,
    size: 1,
    line: 1,
    center: 1,
    repel: 1,
    link: 1,
    dist: 1,
  },
  lang: "en",
  sel: null,
  q: "",
  day: null,
  priv: false,
  code: false,
  sort: "new",
  idle: "",
  max: "",
  versions: "",
  sessions: "",
  profile: "",
  meaning: "",
  window: "",
  aging: "",
  old: "",
  language: "",
  vault: true,
  ready: false,
  gone: false,
  hidden: false,
  vcode: "",
  days: [],
  changes: -1,
  version: "",
};
const F = { s: new Set(), g: new Set(), by: new Set(), acc: new Set(), a: null, b: null };
/* Words are written in English here. languages.js has the others. */
const t = (s) => (Array.isArray(s) ? s[0] : Object.hasOwn(LANGUAGES[S.lang].words, s) ? LANGUAGES[S.lang].words[s] : s),
  loc = () => navigator.languages.find((l) => l.startsWith(S.lang)) || S.lang;
const dd = (d, o = { day: "numeric", month: "short", year: "numeric" }) =>
  new Date(d * 864e5)
    .toLocaleDateString(loc(), { timeZone: "UTC", ...o })
    .replace(/ de /g, " ")
    .replace(".", "");
const ago = (at) => {
  const s = Math.max(0, Date.now() / 1000 - at),
    f = new Intl.RelativeTimeFormat(loc(), { numeric: "auto" });
  return s < 90
    ? t("now")
    : s < 5400
      ? f.format(-Math.round(s / 60), "minute")
      : s < 129600
        ? f.format(-Math.round(s / 3600), "hour")
        : f.format(-Math.round(s / 86400), "day");
};
const fold = (s) => s.normalize("NFD").replace(/\p{M}/gu, "").toLowerCase();
/* The day, where the person is. */
const dayOf = (at) => Math.floor((at - new Date(at * 1000).getTimezoneOffset() * 60) / 86400);

/* The program */
let KEYS = sessionStorage.getItem("key") || "";
async function api(op, x = {}) {
  let r;
  try {
    r = await fetch("/ask", {
      method: "POST",
      headers: { "content-type": "application/json", "x-paios": KEYS },
      body: JSON.stringify({ op, ...x }),
    });
  } catch {
    gone();
    throw 0;
  }
  if (r.status === 401) {
    gone();
    throw 0;
  }
  const j = await r.json();
  if (r.status === 423) {
    if (S.open) locked();
    throw 0;
  }
  if (j.error != null) throw new Error(j.error);
  return j.ok;
}
/* Runs something and shows what went wrong. */
const go = async (f) => {
  try {
    return await f();
  } catch (e) {
    if (e) say(e.message || String(e), 6000);
  }
};
const gone = () => {
  if (S.gone) return;
  S.gone = true;
  forgetAll();
  draw();
};
const locked = () => {
  forgetAll();
  draw();
  $("#pw")?.focus();
};

/* Folders are the spaces of the notes. `~` is the general one. */
const GENERAL = "~",
  HUES = ["#ff7138", "#ffae35", "#d9e04a", "#3ddc5a", "#35d6c5", "#3db4ff", "#9a7bff", "#ee4aa8"],
  hash = (s) => [...s].reduce((h, c) => (h * 31 + c.codePointAt(0)) >>> 0, 7);
let N = [],
  SP = Object.create(null),
  LOOK = new Map(),
  A = [],
  K = [];
const forgetAll = () => {
  FILES.forget();
  SKILLS.forget();
  SECRETS.forget();
  WIKI.forget();
  N = [];
  SP = Object.create(null);
  LOOK = new Map();
  A = [];
  POS.clear();
  Object.assign(S, {
    open: false,
    sel: null,
    priv: false,
    day: null,
    code: false,
    q: "",
    path: "",
    changes: -1,
    subject: null,
  });
  for (const k in KEY) F[k].clear();
  F.a = F.b = null;
  const d = $("#dlg");
  if (d.open) d.close();
  $("#tip").innerHTML = "";
};
const full = (n) => (n.s === GENERAL ? "" : n.sub ? n.s + "/" + n.sub : n.s),
  split = (p) => {
    const i = p.indexOf("/");
    return i < 0 ? [p || GENERAL, null] : [p.slice(0, i), p.slice(i + 1)];
  };
const paths = () =>
  [...new Set([...Object.keys(SP), ...N.filter((n) => n.sub).map(full), ...LOOK.keys()])].sort(
    (a, b) => (a === GENERAL) - (b === GENERAL) || a.localeCompare(b),
  );
const named = (files) =>
  files
    .slice(0, 3)
    .map((f) => FILES.shown(f.name))
    .join(", ") + (files.length > 3 ? ` +${files.length - 3}` : "");
const color = (p) => LOOK.get(p)?.color || SP[split(p)[0]]?.[2] || "#888";
async function load() {
  const at = S.day ? { at: new Date(S.day * 864e5).toISOString().slice(0, 10) } : {},
    byId = new Map(),
    look = new Map();
  let from = 0;
  for (;;) {
    const x = await api("notes", { from, ...at }),
      i = x.indexOf("\n"),
      next = x.slice(0, i);
    for (const l of x.slice(i + 1).split("\n")) {
      if (!l) continue;
      const j = JSON.parse(l);
      if (j.folder != null) {
        look.set(j.folder, {
          icon: Object.hasOwn(P, j.icon) ? j.icon : "space",
          color: /^#[0-9a-f]{6}$/i.test(j.color) ? j.color : "",
        });
        continue;
      }
      const [s, sub] = split(j.space || ""),
        data = Object.entries(j.data || {}),
        files = j.files || [],
        said = j.text || data.map(([k, v]) => k + "=" + v).join(" "),
        n = {
          id: j.id,
          text: j.text || "",
          // A note with only files is known by their names.
          x: said || named(files),
          bare: !said,
          files,
          s,
          sub,
          g: j.tags || [],
          by: j.by,
          at: j.at,
          d: dayOf(j.at),
          p: !!j.private,
          h: { length: Math.max(0, (j.v || 1) - 1) },
          from: j.from,
          o: j.origin,
          out: !!j.outside,
          data,
          until: j.until,
          end: j.erase,
          pin: !!j.pinned,
          fix: !!j.locked,
          c: 0,
        },
        old = byId.get(n.id);
      n.k = fold(said + " " + files.map((f) => f.name + " ").join("") + n.g.join(" ") + " " + (j.space || ""));
      if (old) {
        const [a, b] = old.at > n.at ? [old, n] : [n, old];
        a.c = b.c + 1;
        byId.set(n.id, a);
      } else byId.set(n.id, n);
    }
    if (next === "end") break;
    from = +next;
  }
  N = [...byId.values()];
  FILES.tidy();
  LOOK = look;
  D0 = dayOf(Date.now() / 1000);
  const tops = new Set([...N.map((n) => n.s), ...[...look.keys()].map((p) => split(p)[0])]);
  SP = Object.create(null);
  // A folder without a color takes the first one that is free, so two are only
  // alike when there are more folders than colors.
  const taken = new Set([...look.values()].map((l) => l.color)),
    pick = (s) => {
      const from = hash(s) % HUES.length,
        free = HUES.map((_, i) => HUES[(from + i) % HUES.length]).find((c) => !taken.has(c)) || HUES[from];
      taken.add(free);
      return free;
    };
  for (const s of [...tops].sort((a, b) => (a === GENERAL) - (b === GENERAL) || a.localeCompare(b)))
    SP[s] = [
      s === GENERAL ? t("General") : s,
      s,
      look.get(s)?.color || (s === GENERAL ? "#a5a5a5" : pick(s)),
      look.get(s)?.icon || "space",
    ];
  if (S.path && !paths().includes(S.path)) S.path = "";
  if (S.sel && !byId.has(S.sel)) S.sel = null;
}
const PLACE = (p) =>
  p.startsWith("rclone:")
    ? ["cloud", "Cloud"]
    : p.startsWith("git:")
      ? [p.includes("github.com") ? "repo" : "repo", p.includes("github.com") ? "GitHub" : "Repository"]
      : ["usb", "Folder"];
async function state() {
  const s = await api("state");
  Object.assign(S, {
    ready: true,
    vault: s.vault,
    version: s.version,
    warning: s.warning || "",
    vcode: s.code || "",
    idle: s.idle,
    max: s.max,
    versions: s.versions,
    sessions: s.sessions,
    profile: s.profile,
    meaning: s.meaning,
    window: s.window,
    aging: s.aging,
    old: s.old,
    language: s.language || "",
    days: (s.days || []).map((d) => Date.parse(d) / 864e5).reverse(),
  });
  const want = [S.language, ...navigator.languages.map((l) => l.slice(0, 2)), "en"];
  S.lang = want.find((l) => LANGUAGES[l]);
  A = (s.ais || []).map((a) => ({
    n: a.name,
    w: a.write,
    sp: new Set(a.spaces || []),
    r: S.allowed?.includes(a.name),
  }));
  K = (s.copies || []).map((a, i) => ({
    a,
    e: s.every?.[i] || "",
    i: PLACE(a)[0],
    n: PLACE(a)[1],
    ...(S.copies || []).find((c) => c.place === a),
  }));
  return s.open;
}
/* News, and whether the person is here, which keeps the vault open. */
let active = true,
  asking = null;
for (const e of ["pointerdown", "pointermove", "keydown", "wheel", "touchstart"])
  addEventListener(e, () => (active = true), { passive: true });
async function look() {
  const j = JSON.parse(await api("look", { active }));
  active = false;
  S.hidden = j.hidden;
  S.erase = j.erase;
  S.allowed = j.allowed;
  if (j.copies) S.copies = j.copies;
  const lost = S.priv && !j.private;
  if (lost) S.priv = false;
  const news = (S.changes >= 0 && j.changes !== S.changes) || lost;
  S.changes = j.changes;
  return news;
}
const busy = () => P0 || $("dialog[open]") || document.activeElement?.type === "search";
async function turn() {
  clearTimeout(asking);
  try {
    if (S.open) {
      if (await look()) S.stale = true;
      if (S.stale && !busy()) {
        S.stale = false;
        await load();
        await state();
        redraw();
      }
    } else if (!S.gone && (await state())) await enter();
  } catch {}
  asking = setTimeout(turn, document.hidden ? 55e3 : 15e3);
}
addEventListener("visibilitychange", () => {
  if (!document.hidden && S.ready && !S.gone) turn();
});
/* After something was saved here. */
const reload = async (say1) => {
  await load();
  await look();
  redraw();
  if (say1) say(say1);
};
/* The same screen, with the new data, where it was. */
function redraw() {
  const q = [".rows", ".days", "main.page", ".wk"],
    at = q.map((x) => $(x)?.scrollTop);
  draw();
  q.forEach((x, i) => {
    if (at[i] && $(x)) $(x).scrollTop = at[i];
  });
}
/* Who wrote it */
const who = (b) => (b === "owner" ? t("You") : NAMES[b] || b);

/* Where it came from, as its author says. */
const ORIGIN = {
  person: "Said by the person",
  observed: "Seen in files or commands",
  inferred: "Concluded by the AI",
  web: "Web or other outside content",
  imported: "Imported from a file",
};
const origin = (n) => {
  const said = Object.hasOwn(ORIGIN, n.o || "") && t(ORIGIN[n.o]),
    pill = (x, hot) => `<span class="pill${hot ? " hot" : ""}">${esc(x)}</span>`;
  return (
    (n.out ? pill(t("Outside content"), 1) : "") +
    (said
      ? pill(
          n.by === "owner" ? said : t("{origin}, according to {name}").replace(/{(\w+)}/g, (_, k) => (k === "name" ? who(n.by) : said)),
          n.o === "web" || n.o === "imported",
        )
      : "")
  );
};

const all = () => N;
const KEY = {
  s: (n) => (n.sub ? [n.s, n.s + "/" + n.sub] : [n.s]),
  g: (n) => n.g,
  by: (n) => [n.by],
  acc: (n) => [n.p ? "p" : "o"],
};
const pass = (n, skip) => {
  if (S.at === "memories" && S.path && !KEY.s(n).includes(S.path)) return false;
  for (const k in KEY) if (k !== skip && F[k].size && !KEY[k](n).some((v) => F[k].has(v))) return false;
  if (skip !== "d" && ((F.a && n.d < F.a) || (F.b && n.d > F.b))) return false;
  const q = S.q.trim() && fold(S.q).split(/\s+/).filter(Boolean);
  return !q || q.every((w) => n.k.includes(w));
};
const found = () => {
  const o = all().filter((n) => pass(n));
  const s = {
    new: (a, b) => b.at - a.at,
    old: (a, b) => a.at - b.at,
    az: (a, b) => a.x.localeCompare(b.x),
    edits: (a, b) => b.h.length - a.h.length || b.d - a.d,
  }[S.sort];
  return o.sort(s);
};
const NAME = {
  s: (v) => split(v)[1] || SP[v]?.[0] || v,
  g: (v) => v,
  by: who,
  acc: (v) => t(v === "p" ? "Private notes" : "Open to AIs"),
};
const FL = { s: ["Folder", "space"], g: ["Tag", "tag"], by: ["Author", "by"], acc: ["Access", "vault"] };

/* Popovers */
const seek = () => `<button class="ib" data-do="find" aria-label="${t("Search")}">${ic("find")}</button>`,
  small = () => innerWidth <= 800,
  coarse = matchMedia("(pointer:coarse)").matches;
let P0 = null;
const shut = () => {
  P0?.el.remove();
  P0?.from?.setAttribute("aria-expanded", "false");
  P0 = null;
};
function pop(from, html, k = "") {
  const re = P0?.from === from;
  shut();
  if (re) return null;
  const el = document.createElement("div");
  el.className = "pop " + k;
  el.popover = "manual";
  el.innerHTML = html;
  ($("#dlg").open ? $("#dlg") : document.body).append(el);
  el.showPopover();
  from.setAttribute("aria-expanded", "true");
  P0 = { el, from };
  place();
  return el;
}
function place() {
  if (!P0 || small()) return;
  const r = P0.from.getBoundingClientRect(),
    e = P0.el,
    w = e.offsetWidth,
    h = e.offsetHeight;
  e.style.left = Math.max(10, Math.min(r.left, innerWidth - w - 10)) + "px";
  e.style.top =
    (r.bottom + 6 + h > innerHeight - 8 ? Math.max(8, Math.min(r.top - h - 6, innerHeight - h - 8)) : r.bottom + 6) +
    "px";
}
const box = (x, v = "") =>
  `<div class="field">${ic("find")}<input type="search" placeholder="${t("Search")}" aria-label="${t("Search")}" value="${esc(v)}"></div>`;
function menu(from, opts, o) {
  const long = opts.length > 8,
    el = pop(
      from,
      (long ? box() : "") +
        '<div class="opts" role="listbox"></div>' +
        (o.clear ? `<button class="act mute">${ic("x")}${t("Clear")}</button>` : ""),
    );
  if (!el) return;
  const list = $(".opts", el),
    paint = () => {
      const q = long ? $("input", el).value.toLowerCase() : "";
      list.innerHTML = opts
        .filter((x) => x.l.toLowerCase().includes(q))
        .map(
          (x) =>
            `<button role="option" aria-checked="${o.sel.has(x.v)}" data-v="${esc(x.v)}">${x.c ? `<i class="dot" style="--c:${x.c}"></i>` : ""}<span class="cut">${esc(x.l)}</span>${x.n == null ? '<span class="grow"></span>' : `<em>${x.n}</em>`}${ic("ok", "ok")}</button>`,
        )
        .join("");
    };
  paint();
  place();
  if (long) {
    $("input", el).oninput = paint;
    coarse || $("input", el).focus();
  } else ($("[aria-checked=true]", list) || $("button", list))?.focus();
  list.onclick = (e) => {
    const b = e.target.closest("button");
    if (!b) return;
    const v = b.dataset.v;
    if (o.multi) {
      o.sel.has(v) ? o.sel.delete(v) : o.sel.add(v);
      b.setAttribute("aria-checked", o.sel.has(v));
      o.pick(v);
    } else {
      shut();
      o.pick(v);
      from.isConnected && from.focus();
    }
  };
  if (o.clear)
    $(".act", el).onclick = () => {
      shut();
      o.clear();
    };
}
/* Many choices: the chosen and the most used first, the rest by searching. */
function cloud(el, o) {
  let q = "";
  el.innerHTML = (o.opts.length > 14 || o.create ? box() : "") + '<div class="cloud"></div>';
  const c = $(".cloud", el),
    paint = () => {
      const k = q.trim().toLowerCase(),
        L = k
          ? o.opts.filter((x) => x.l.toLowerCase().includes(k))
          : [...o.opts].sort((a, b) => o.sel.has(b.v) - o.sel.has(a.v) || (b.n || 0) - (a.n || 0)),
        M = L.slice(0, Math.max(k ? 24 : 14, k ? 0 : o.sel.size));
      c.innerHTML =
        M.map(
          (x) =>
            `<button type="button" class="pill" aria-pressed="${o.sel.has(x.v)}" data-v="${esc(x.v)}">${x.c ? `<i class="dot" style="--c:${x.c}"></i>` : ""}${esc(x.l)}${x.n == null ? "" : `<em>${x.n}</em>`}</button>`,
        ).join("") +
        (o.create && k && !o.opts.some((x) => x.l.toLowerCase() === k)
          ? `<button type="button" class="pill" data-new>${ic("plus")}${esc(q.trim())}</button>`
          : "") +
        (k || L.length <= M.length
          ? ""
          : `<span class="pill" style="border-color:transparent;background:none;color:var(--mute)">+${L.length - M.length}</span>`);
    };
  paint();
  $("input", el)?.addEventListener("input", (e) => {
    e.stopPropagation();
    q = e.target.value;
    paint();
  });
  c.onclick = (e) => {
    const b = e.target.closest("button");
    if (!b) return;
    let v = b.dataset.v;
    if ("new" in b.dataset) {
      v = q.trim();
      o.opts.push({ v, l: v, n: 0 });
      q = "";
      $("input", el).value = "";
    }
    o.sel.has(v) ? o.sel.delete(v) : o.sel.add(v);
    o.pick(v);
    const at = c.scrollTop;
    if (b.dataset.v) b.setAttribute("aria-pressed", o.sel.has(v));
    else paint();
    c.scrollTop = at;
  };
}
function tagmenu(from, opts, o) {
  const el = pop(from, '<div style="display:contents"></div>', "wide");
  if (!el) return;
  cloud(el.firstChild, { ...o, opts });
  place();
  coarse || $("input", el)?.focus();
}
const used = () => {
  const c = {};
  for (const n of all()) for (const k of KEY.g(n)) c[k] = (c[k] || 0) + 1;
  return c;
};
/* A month to pick an interval from. */
function month(el, R, done) {
  let m = Math.min(R.b || R.a || D0, D0),
    y = new Date(m * 864e5);
  y = [y.getUTCFullYear(), y.getUTCMonth()];
  let half = null;
  const paint = () => {
    const a = Date.UTC(y[0], y[1], 1) / 864e5,
      n = Date.UTC(y[0], y[1] + 1, 0) / 864e5 - a + 1,
      pad = (a + 4) % 7;
    el.innerHTML = `<div class="cal"><div class="row"><button class="ib" data-m="-1" aria-label="${t("Previous month")}">${ic("left")}</button><span class="grow" style="text-align:center">${dd(a, { month: "long", year: "numeric" })}</span><button class="ib" data-m="1" aria-label="${t("Next month")}">${ic("right")}</button></div><div class="g">${[...Array(7)].map((_, i) => `<span>${new Date((3 + i) * 864e5).toLocaleDateString(loc(), { weekday: "narrow", timeZone: "UTC" })}</span>`).join("")}${"<i></i>".repeat(pad)}${[
      ...Array(n),
    ]
      .map((_, i) => {
        const d = a + i,
          lo = half ?? R.a,
          hi = half ?? R.b;
        return `<button data-d="${d}" ${d > D0 ? "disabled" : ""} class="${d === lo || d === hi ? "end" : lo && hi && d > lo && d < hi ? "in" : ""}">${i + 1}</button>`;
      })
      .join("")}</div></div>`;
  };
  paint();
  el.onclick = (e) => {
    const b = e.target.closest("button");
    if (!b) return;
    if (b.dataset.m) {
      y = [y[0] + Math.floor((y[1] + +b.dataset.m) / 12), (y[1] + +b.dataset.m + 12) % 12];
      paint();
    } else if (b.dataset.d) {
      const d = +b.dataset.d;
      if (half == null) {
        half = d;
        paint();
      } else {
        [R.a, R.b] = half < d ? [half, d] : [d, half];
        half = null;
        paint();
        done();
      }
    }
  };
}
const span = (R) =>
  !R.a && !R.b
    ? ""
    : R.a === R.b
      ? dd(R.a)
      : `${R.a ? dd(R.a, { day: "numeric", month: "short" }) : "…"} – ${dd(R.b || D0, { day: "numeric", month: "short" })}`;
function dates(from, R, done) {
  const el = pop(
    from,
    `<div class="opts">${[
      ["Today", 0],
      ["7 days", 6],
      ["30 days", 29],
      ["12 months", 364],
    ]
      .map(([l, n]) => `<button data-n="${n}">${t(l)}</button>`)
      .join("")}</div><div class="m"></div>${R.a ? `<button class="act mute">${ic("x")}${t("Clear")}</button>` : ""}`,
  );
  if (!el) return;
  el.style.maxHeight = "calc(100vh - 20px)";
  const end = () => {
    shut();
    done();
  };
  $(".opts", el).onclick = (e) => {
    const b = e.target.closest("button");
    if (b) {
      R.a = D0 - b.dataset.n;
      R.b = D0;
      end();
    }
  };
  month($(".m", el), R, end);
  place();
  if (R.a)
    $(".act", el).onclick = () => {
      R.a = R.b = null;
      end();
    };
}
/* Words that changed between two versions. */
function diff(a, b) {
  a = a.split(/(\s+)/);
  b = b.split(/(\s+)/);
  if (a.length * b.length > 90000) return esc(b.join(""));
  const m = [...Array(a.length + 1)].map(() => new Uint16Array(b.length + 1));
  for (let i = a.length; i--;)
    for (let j = b.length; j--;) m[i][j] = a[i] === b[j] ? m[i + 1][j + 1] + 1 : Math.max(m[i + 1][j], m[i][j + 1]);
  let i = 0,
    j = 0,
    o = "";
  while (i < a.length || j < b.length) {
    if (i < a.length && j < b.length && a[i] === b[j]) {
      o += esc(a[i++]);
      j++;
    } else if (j < b.length && (i === a.length || m[i][j + 1] >= m[i + 1][j])) o += `<ins>${esc(b[j++])}</ins>`;
    else o += `<del>${esc(a[i++])}</del>`;
  }
  return o;
}
/* History: of a note, or of the whole vault. The filters stay inside. */
function history(from, items, o) {
  const R = { a: null, b: null },
    by = new Set();
  let q = "",
    on = null;
  const el = pop(from, "", "hist");
  if (!el) return;
  const shell = () => {
    el.innerHTML =
      box("", q) +
      `<div class="f"><button class="btn ${R.a ? "on" : ""}" data-f="d">${ic("cal")}${span(R) || t("Date")}</button>${o.by ? `<button class="btn ${by.size ? "on" : ""}" data-f="by">${ic("by")}${by.size ? esc([...by].map(NAME.by).join(", ")) : t("Author")}</button>` : ""}</div><div class="opts"></div>`;
    $("input", el).oninput = (e) => {
      q = e.target.value;
      list();
    };
    const sub = (b, f) => {
      const keep = P0;
      P0 = null;
      f(b);
      const p = P0;
      if (!p) {
        P0 = keep;
        return;
      }
      const back = () => {
        p.el.remove();
        P0 = keep;
      };
      keep.sub = { el: p.el, back };
      P0 = keep;
      return back;
    };
    $$("[data-f]", el).forEach(
      (b) =>
        (b.onclick = () => {
          if (P0.sub?.el.isConnected) {
            P0.sub.back();
            return;
          }
          const keep = P0;
          P0 = null;
          const end = () => {
            $$(".pop").forEach((p) => p !== el && p.remove());
            P0 = keep;
            shell();
          };
          if (b.dataset.f === "d") dates(b, R, end);
          else
            menu(
              b,
              [...new Set(items.map((i) => i.by))].map((v) => ({ v, l: NAME.by(v) })),
              {
                sel: by,
                multi: 1,
                pick() {
                  list();
                },
                clear: () => {
                  by.clear();
                  end();
                },
              },
            );
          keep.sub = { el: P0.el, back: end };
          P0 = keep;
        }),
    );
    list();
  };
  const list = () => {
    const L = items.filter(
      (i) =>
        (!R.a || i.d >= R.a) &&
        (!R.b || i.d <= R.b) &&
        (!by.size || by.has(i.by)) &&
        (i.text + " " + dd(i.d) + " " + dd(i.d, { month: "long" })).toLowerCase().includes(q.toLowerCase()),
    );
    $(".opts", el).innerHTML =
      L.map(
        (i) =>
          `<div><button class="ver ${on === i.k ? "on" : ""}" data-k="${i.k}"><small>${i.text ? dd(i.d) : `<span style="color:var(--ink);font-size:14.5px;flex:1">${dd(i.d)}</span>`}${i.by ? `<span>${esc(who(i.by))}</span>` : ""}${i.tag ? `<span>${esc(i.tag)}</span>` : ""}</small>${i.text ? `<p class="${on === i.k ? "" : "cut"}">${on === i.k ? i.diff() : esc(i.text)}</p>` : ""}</button>${on === i.k ? `<div class="vbox"><button class="btn" data-use="${i.k}">${ic("hist")}${t("Restore")}</button></div>` : ""}</div>`,
      ).join("") || `<p class="mute" style="padding:14px 11px">${t("No versions")}</p>`;
    $(".opts", el).onclick = (e) => {
      const b = e.target.closest("button");
      if (!b) return;
      if (b.dataset.use != null) {
        shut();
        o.use(items.find((i) => i.k === +b.dataset.use));
      } else if (o.now) {
        shut();
        o.use(items.find((i) => i.k === +b.dataset.k));
      } else {
        on = on === +b.dataset.k ? null : +b.dataset.k;
        const y = $(".opts", el).scrollTop;
        list();
        $(".opts", el).scrollTop = y;
      }
    };
    place();
  };
  shell();
  coarse || $("input", el).focus();
}

/* Dialogs */
const dlg = (html, k = "") => {
  shut();
  const d = $("#dlg");
  if (d.open) d.close();
  d.className = k;
  d.innerHTML = html;
  d.onclose = null;
  d.showModal();
  return d;
};
const ask = (title, body, ok, fn, bad) => {
  const d = dlg(
    `<form method="dialog"><h1>${t(title)}</h1>${body}<div class="foot"><button class="btn" value="no" formnovalidate>${t("Cancel")}</button>${ok ? `<button class="btn ${bad ? "red" : "main"}" value="ok">${t(ok)}</button>` : ""}</div></form>`,
  );
  $("form", d).onsubmit = (e) => {
    if (e.submitter?.value === "ok" || !e.submitter) setTimeout(fn);
  };
  $("input", d)?.focus();
  return d;
};
/* Asks for the password before something that needs it. */
const secret = (title, ok, fn) =>
  ask(title, inp("pw2", "Vault password", "password"), ok, () => {
    const password = $("#pw2").value;
    go(() => fn(password));
  });
const inp = (id, l, k = "text", v = "") =>
  `<div class="field"><input id="${id}" type="${k}" placeholder="${t(l)}" aria-label="${t(l)}" value="${esc(v)}" autocomplete="off"></div>`;
const say = (x, ms = 2200) => {
  const e = $("#toast");
  e.hidePopover?.();
  e.textContent = t(x);
  e.showPopover?.();
  clearTimeout(say.t);
  say.t = setTimeout(() => {
    e.hidePopover?.();
    e.textContent = "";
  }, ms);
};
const clip = (x) =>
  navigator.clipboard?.writeText(x).then(
    () => say("Copied"),
    () => say("Could not copy"),
  );
/* Nothing typed is lost when it cannot be saved: the editor stays open. */
function editor(n, draft, was) {
  const e = was || {
      f: n ? full(n) : S.at === "memories" && S.path !== GENERAL ? S.path : "",
      g: new Set(n?.g),
      p: n?.p || false,
    },
    d = dlg(
      `<form method="dialog"><textarea id="ed" aria-label="${t("Text")}" placeholder="${t("What to remember?")}"></textarea><div class="tray"></div><div class="asks" role="alertdialog" aria-labelledby="sure" hidden><p id="sure"></p><button type="button" class="btn" data-e="stay">${t("Keep sending")}</button><button type="button" class="btn red" data-e="leave">${t("Discard")}</button></div><div class="eo"></div><div class="ea"><button class="btn" value="no">${t("Cancel")}</button><button class="btn main" value="ok">${t("Save")}</button></div></form>`,
      "ed",
    ),
    T = $("#ed"),
    over = new AbortController(),
    on = (k, f) => d.addEventListener(k, f, { signal: over.signal });
  let waiting = false,
    saving = false;
  // The note is saved by itself when the last file arrives.
  const tray = FILES.tray(d, n, () => {
    const b = $(".ea .main", d),
      left = tray.running();
    if (!b) return;
    if (waiting && !left) return save();
    b.textContent = waiting ? `${t("Waiting for files")}: ${left}` : t("Save");
    b.disabled = waiting;
    if (!left) $(".asks", d).hidden = true;
  });
  T.value = draft ?? n?.text ?? "";
  const size = () => {
    T.style.height = "auto";
    T.style.height = T.scrollHeight + 2 + "px";
  };
  T.oninput = size;
  size();
  T.focus();
  T.setSelectionRange(T.value.length, T.value.length);
  const foot = () => {
    $(".eo", d).innerHTML =
      `<button type="button" class="btn" data-e="f" title="${t("Add files")}" aria-label="${t("Add files")}">${ic("clip")}</button><button type="button" class="btn" data-e="s"><i class="dot" style="--c:${color(e.f || GENERAL)}"></i><span class="cut">${esc(e.f || t("General"))}</span>${ic("down", "v")}</button><button type="button" class="btn" data-e="g" style="max-width:210px">${ic("tag")}<span class="cut">${e.g.size ? [...e.g].map((g) => esc(g)).join(", ") : t("Tags")}</span>${ic("down", "v")}</button><button type="button" class="btn ${e.p ? "on" : ""}" data-e="p" aria-pressed="${e.p}">${ic("vault")}${t("Private")}</button>`;
  };
  foot();
  on("click", (v) => {
    const b = v.target.closest("[data-e]");
    if (!b) return;
    const k = b.dataset.e;
    if (k === "stay") {
      $(".asks", d).hidden = true;
      T.focus();
    } else if (k === "leave") end();
    else if (k === "f") FILES.choose(b, tray.add);
    else if (k === "p") {
      e.p = !e.p;
      foot();
    } else if (k === "s")
      menu(b, places(), {
        sel: new Set([e.f]),
        pick(v) {
          e.f = v;
          foot();
        },
      });
    else
      tagmenu(
        b,
        Object.entries(used()).map(([v, n]) => ({ v, l: v, n })),
        {
          sel: e.g,
          create: 1,
          pick() {
            $(".cut", b).textContent = [...e.g].map((g) => g).join(", ") || t("Tags");
          },
        },
      );
  });
  const end = () => {
    over.abort();
    tray.end();
    shut();
    if (d.open) d.close();
  };
  /* Files on their way would be lost. */
  const leave = () => {
    const left = tray.running();
    if (!left) return end();
    $("#sure").textContent = `${t("Files still being sent")}: ${left}`;
    $(".asks", d).hidden = false;
    $("[data-e=stay]", d).focus();
  };
  const save = async () => {
    if (saving) return;
    const x = T.value.trim();
    if (!x && !n?.data.length && !tray.count()) return n ? say("A note needs a text or a file") : leave();
    waiting = true;
    if (tray.refresh() || tray.running()) return tray.tell();
    if (tray.failed()) {
      waiting = false;
      tray.tell();
      return say("Some files were not sent. Try again or remove them.", 6000);
    }
    saving = true;
    $(".ea .main", d).disabled = true;
    const files = tray.list();
    try {
      const r = await api("remember", {
        text: x,
        space: e.f,
        tags: [...e.g],
        private: e.p,
        data: Object.fromEntries(n?.data || []),
        until: n?.until ?? null,
        from: n?.from || [],
        ...(files ? { files } : {}),
        ...(n ? { replaces: n.id } : {}),
      });
      end();
      go(async () => {
        S.day = null;
        await load();
        const id = r.split(" ").pop();
        S.sel = $("#stage") ? N.find((m) => m.id.startsWith(id))?.id || null : null;
        await look();
        redraw();
        say("Saved");
      });
    } catch (err) {
      saving = false;
      if (!err) return;
      // Sent too long ago: once more, and then it is saved.
      if (files && tray.refresh(err.message)) return tray.tell();
      waiting = false;
      tray.tell();
      say(err.message, 8000);
    }
  };
  on("submit", (v) => {
    v.preventDefault();
    v.submitter?.value === "no" ? leave() : save();
  });
  on("cancel", (v) => {
    if (v.target !== d) return;
    v.preventDefault();
    if (!P0) leave();
  });
  on("keydown", (v) => {
    if (v.key === "Enter" && (v.ctrlKey || v.metaKey)) {
      v.preventDefault();
      save();
    } else if (v.key === "Escape" && !P0) {
      v.preventDefault();
      leave();
    }
  });
  // The system may close it without asking, as the second Back of a phone.
  on("close", () => {
    if (!d.open && T.isConnected && tray.running()) {
      d.showModal();
      leave();
    } else end();
  });
}
const places = () => [
  { v: "", l: t("General"), c: color(GENERAL) },
  ...paths()
    .filter((p) => p !== GENERAL)
    .map((v) => ({ v, l: v, c: color(v) })),
];
const move = (n, to) => {
  if (!n || S.day || full(n) === to) return;
  go(async () => {
    await api("remember", {
      text: n.text,
      space: to,
      tags: n.g,
      private: n.p,
      data: Object.fromEntries(n.data),
      until: n.until ?? null,
      from: n.from || [],
      replaces: n.id,
    });
    await reload("Moved");
  });
};

/* Opening a note */
function pick(id) {
  if (!N.some((n) => n.id === id)) return;
  S.sel = id;
  /* Opening an old note is using it. */
  if (!S.day && N.find((m) => m.id === id)?.d < D0 - 30) api("seen", { id }).catch(() => {});
  if (!$("#stage")) {
    S.at = "memories";
    draw();
    return;
  }
  side();
  mark();
  V?.focus?.();
}
const mark = () => $$("[data-note]").forEach((b) => b.classList.toggle("sel", b.dataset.note === S.sel));
const spill = (s) => `<span class="pill"><i class="dot" style="--c:${color(s)}"></i>${esc(s)}</span>`;
function side() {
  const old = $("aside");
  const n = S.sel && all().find((n) => n.id === S.sel);
  if (!n) {
    old?.remove();
    return;
  }
  const el = old || document.createElement("aside"),
    x = n.x;
  const seen = all().filter((m) => m.id !== n.id),
    from = seen.filter((m) => n.from?.includes(m.id)),
    made = seen.filter((m) => m.from?.includes(n.id)),
    near = seen
      .filter((m) => !from.includes(m) && !made.includes(m))
      .map((m) => [m, m.g.filter((g) => n.g.includes(g)).length])
      .filter((m) => m[1])
      .sort((a, b) => b[1] - a[1] || b[0].d - a[0].d)
      .slice(0, 5)
      .map((m) => m[0]);
  const r = (i, a, b) => `<dt>${ic(i)}${t(a)}</dt><dd>${b}</dd>`,
    ib = (a, i, l, k = "ib") =>
      `<button class="${k}" data-do="${a}" title="${t(l)}" aria-label="${t(l)}">${ic(i)}</button>`;
  el.innerHTML = `<div class="top">${ib("close", "x", "Close")}<span class="grow"></span>${n.h.length && !S.day ? ib("versions", "hist", "History") : ""}${S.day ? `<button class="btn" data-do="bring">${ic("hist")}${t("Restore")}</button>` : ib("pin", "pin", n.pin ? "Unpin" : "Never gets old", n.pin ? "ib on" : "ib") + ib("fix", "vault", n.fix ? "Unlock note" : "Lock against changes", n.fix ? "ib on" : "ib") + (n.fix ? "" : ib("edit", "pen", "Edit") + ib("forget", "bin", "Forget"))}</div><div class="body">${n.bare ? "" : `<div class="text ${x.length > 160 ? "long" : ""}">${esc(x)}</div>`}${FILES.details(n)}
 <dl>${r("space", "Folder", `<button class="pill" data-folder="${esc(full(n) || GENERAL)}"><i class="dot" style="--c:${SP[n.s][2]}"></i>${esc(SP[n.s][0])}${n.sub ? " / " + esc(n.sub) : ""}</button>`)}${n.g.length ? r("tag", "Tags", n.g.map((g) => `<button class="pill" data-tag="${esc(g)}">${esc(g)}</button>`).join("")) : ""}${r("by", "Author", `<span class="pill">${esc(who(n.by))}</span>`)}${n.o || n.out ? r("down", "Origin", origin(n)) : ""}${r("cal", "Date", dd(n.d))}${n.end ? r("bin", "Erased on", `<span class="pill hot">${dd(dayOf(n.end))}</span>`) : ""}${n.until ? r("time", "Until", dd(dayOf(n.until))) : ""}${n.data.length && !n.data.some(([k]) => k === "session") ? r("sum", "Data", n.data.map(([k, v]) => `<span class="pill">${esc(k)}: ${esc(v)}</span>`).join("")) : ""}${n.c ? r("copy", "Conflict", `<button class="pill hot" data-do="versions">${n.c + 1} ${t("versions")}</button>`) : ""}${n.p ? r("vault", "Access", `<span class="pill hot">${ic("vault")}${t("Private")}</span>`) : ""}</dl>
 ${[
   ["Came from", from],
   ["Led to", made],
   ["Linked", near],
 ]
   .filter((x) => x[1].length)
   .map(
     ([l, c], i, z) =>
       `<div class="near" ${i < z.length - 1 ? 'style="margin-bottom:0"' : ""}><h2>${t(l)}</h2>${c.map((m) => `<button data-open="${m.id}"><i class="dot" style="--c:${SP[m.s][2]}"></i><span class="cut">${esc(m.x)}</span></button>`).join("")}</div>`,
   )
   .join("")}</div>`;
  if (!old) $("#stage").append(el);
}

/* Views */
const CLIP = new Path2D(P.clip);
let V = null;
const VIEWS = {
  list(el, L) {
    const H = small() ? 62 : 42;
    const busy = S.q.trim() || F.a || Object.keys(KEY).some((k) => F[k].size),
      c = {};
    if (!busy && !S.path.includes("/")) for (const n of all()) for (const k of KEY.s(n)) c[k] = (c[k] || 0) + 1;
    const fo =
      busy || S.path.includes("/") || S.path === GENERAL
        ? []
        : S.path
          ? paths()
              .filter((k) => k.startsWith(S.path + "/"))
              .map((k) => [k, LOOK.get(k)?.icon || "space", color(k)])
          : Object.entries(SP).map(([k, v]) => [k, v[3], v[2]]);
    el.innerHTML = `<div class="rows" tabindex="0" aria-label="${t("Memories")}">${!busy && !S.path.includes("/") && S.path !== GENERAL && !S.day ? `<div class="fold">${fo.map(([k, i, h]) => `<button class="fo" data-folder="${esc(k)}" style="--c:${h}">${ic(i)}<span class="cut">${esc(NAME.s(k))}</span><em>${c[k] || 0}</em></button>`).join("")}<button class="fo add" data-do="folder">${ic("plus")}${t("New folder")}</button></div>` : ""}<div class="body" style="height:${L.length * H}px"></div></div>`;
    const R = $(".rows", el),
      B = $(".body", el),
      top = () => R.scrollTop - B.offsetTop;
    let was = "";
    const draw = () => {
      const a = Math.max(0, ((top() / H) | 0) - 6),
        b = Math.min(L.length, a + Math.ceil(R.clientHeight / H) + 14),
        k = a + "-" + b;
      if (k === was) return;
      was = k;
      $$(".r", R).forEach((x) => x.remove());
      B.insertAdjacentHTML(
        "beforeend",
        L.slice(a, b)
          .map(
            (n, i) =>
              `<button draggable="true" class="r ${S.sel === n.id ? "sel" : ""}" tabindex="-1" data-note="${n.id}" style="top:${(a + i) * H}px"><i class="dot" style="--c:${SP[n.s][2]}"></i><span class="cut">${esc(n.x)}<small class="sub cut">${esc(SP[n.s][0])}${n.sub ? " / " + esc(n.sub) : ""}, ${esc(who(n.by))}</small></span><span class="tg">${FILES.sign(n, small() ? 1 : 2)}${n.g
                .slice(0, 2)
                .map((g) => `<span class="pill">${esc(g)}</span>`)
                .join(
                  "",
                )}</span><span class="by cut">${esc(who(n.by))}</span><time>${dd(n.d, small() && n.d > D0 - 330 ? { day: "numeric", month: "short" } : undefined)}</time><span class="hc">${n.h.length ? ic("hist") + n.h.length : ""}</span></button>`,
          )
          .join(""),
      );
    };
    R.onscroll = draw;
    const ro = new ResizeObserver(() => {
      was = "";
      draw();
    });
    ro.observe(R);
    draw();
    R.onkeydown = (e) => {
      const s = { ArrowDown: 1, ArrowUp: -1 }[e.key];
      if (!s) return;
      e.preventDefault();
      let i = L.findIndex((n) => n.id === S.sel) + s;
      if (!L[i]) return;
      if (i * H < top()) R.scrollTop = i * H + B.offsetTop;
      if ((i + 1) * H > top() + R.clientHeight) R.scrollTop = (i + 1) * H + B.offsetTop - R.clientHeight;
      pick(L[i].id);
    };
    return {
      end() {
        ro.disconnect();
      },
    };
  },
  board(el, L) {
    const P = S.path.split("/")[0],
      subs = P ? [...new Set(L.map((n) => n.sub))].filter(Boolean).sort() : [],
      by = (
        subs.length
          ? [...subs.map((b) => [P + "/" + b, L.filter((n) => n.sub === b)]), [P, L.filter((n) => !n.sub)]]
          : Object.keys(SP).map((s) => [s, L.filter((n) => n.s === s)])
      ).filter((c) => c[1].length),
      card = (n) =>
        `<button draggable="true" class="k ${S.sel === n.id ? "sel" : ""}" data-note="${n.id}">${n.bare ? "" : `<p>${esc(n.x)}</p>`}${FILES.card(n)}<small>${esc(who(n.by))}, ${dd(n.d, { day: "numeric", month: "short" })}</small></button>`;
    el.innerHTML = `<div class="cols">${by.map(([s, c]) => `<section class="col" data-drop="${esc(s)}"><header><i class="dot" style="--c:${color(s)}"></i><h2>${esc(NAME.s(s))}</h2><span class="mute">${c.length}</span></header><div data-c="${esc(s)}">${c.slice(0, 40).map(card).join("")}</div></section>`).join("")}</div>`;
    $$("[data-c]", el).forEach((d, i) => {
      let n = 40;
      d.onscroll = () => {
        if (d.scrollTop + d.clientHeight > d.scrollHeight - 300 && n < by[i][1].length) {
          d.insertAdjacentHTML(
            "beforeend",
            by[i][1]
              .slice(n, (n += 40))
              .map(card)
              .join(""),
          );
        }
      };
    });
    return {};
  },
  /* Time: the whole period as a chart to drag, and the days to read under it. */
  time(el, L) {
    const sm = small(),
      D = [...L].sort((a, b) => b.d - a.d),
      lo = Math.min(D[D.length - 1].d - 3, D0 - 27),
      hi = D0 + 1,
      DX = sm ? 58 : 112,
      CH = sm ? 90 : 84,
      GAP = 8,
      HEAD = 46,
      ids = Object.keys(SP);
    el.innerHTML = `<div class="tl"><div class="span"><canvas tabindex="0" role="slider" aria-label="${t("Period")}"></canvas></div><div class="days" tabindex="0"><div class="body"></div></div></div>`;
    const cv = $("canvas", el),
      c = cv.getContext("2d"),
      R = $(".days", el),
      B = $(".body", el);
    let M = [],
      cols = 0,
      was = "",
      W = 0,
      H = 0,
      now = D0,
      alive = true,
      due = false;
    const share = (ns) =>
      ids
        .map((s) => [s, ns.filter((n) => n.s === s).length])
        .filter((x) => x[1])
        .sort((a, b) => b[1] - a[1]);
    function lay() {
      const w = R.clientWidth - DX - (sm ? 12 : 16);
      cols = sm ? 1 : Math.max(1, Math.floor((w + GAP) / 272));
      M = [];
      let y = 0,
        m = null,
        day = null;
      for (const n of D) {
        const u = new Date(n.d * 864e5),
          k = u.getUTCFullYear() * 12 + u.getUTCMonth();
        if (m?.k !== k) {
          m = { k, d: n.d, y: 0, days: [], all: [] };
          M.push(m);
          day = null;
        }
        if (day?.d !== n.d) {
          day = { d: n.d, ns: [] };
          m.days.push(day);
        }
        day.ns.push(n);
        m.all.push(n);
      }
      for (const m of M) {
        m.y = y;
        let q = HEAD + 12;
        for (const x of m.days) {
          x.y = q;
          q += Math.ceil(x.ns.length / cols) * (CH + GAP) + 14;
        }
        m.h = q + 10;
        y += m.h;
        m.sh = share(m.all);
      }
      B.style.height = y + "px";
      was = "";
    }
    const card = (n) => {
      return `<button class="tc${S.sel === n.id ? " sel" : ""}" data-note="${n.id}" style="--c:${SP[n.s][2]}">${ic(SP[n.s][3])}<span class="x">${esc(n.x)}</span>${FILES.sign(n, 1)}<span class="by"><span class="cut">${esc(SP[n.s][0])}${n.sub ? " / " + esc(n.sub) : ""}</span>${n.h.length ? `<span class="ed">${ic("hist")}${n.h.length}</span>` : ""}${av(n.by)}</span></button>`;
    };
    const label = (x) => (x.d === D0 ? t("today") : x.d === D0 - 1 ? t("yesterday") : dd(x.d, { weekday: "short" }));
    function show() {
      const y = R.scrollTop,
        z = y + R.clientHeight,
        vis = [];
      for (const m of M) {
        if (m.y > z + 300 || m.y + m.h < y - 300) continue;
        for (const x of m.days) {
          const a = m.y + x.y,
            b = a + Math.ceil(x.ns.length / cols) * (CH + GAP);
          if (a < z + 300 && b > y - 300) vis.push([m, x]);
        }
      }
      const key = vis.length + ":" + vis[0]?.[1].d + ":" + cols;
      if (key !== was) {
        was = key;
        const by = new Map();
        for (const [m, x] of vis) by.has(m) ? by.get(m).push(x) : by.set(m, [x]);
        B.innerHTML = [...by]
          .map(
            ([m, xs]) =>
              `<section style="top:${m.y}px;height:${m.h}px"><header><h2>${dd(m.d, { month: "long", year: "numeric" })}</h2><em>${m.all.length}</em><span class="mix">${m.sh.map(([s, v]) => `<i style="flex:${v};background:${SP[s][2]}"></i>`).join("")}</span></header>${xs
                .map((x) => {
                  const top = share(x.ns)[0][0],
                    r = Math.min(15, 9 + x.ns.length);
                  return `<div class="day${x.d === D0 ? " now" : ""}" style="top:${x.y}px"><time><b>${new Date(x.d * 864e5).getUTCDate()}</b>${label(x)}</time><i class="knot" style="--c:${SP[top][2]};--r:${r}px"></i><div class="cs" style="grid-template-columns:repeat(${cols},minmax(0,1fr));grid-auto-rows:${CH}px">${x.ns.map(card).join("")}</div></div>`;
                })
                .join("")}</section>`,
          )
          .join("");
      }
      let d = D0;
      for (const m of M) {
        if (m.y > y + HEAD) break;
        for (const x of m.days) {
          if (m.y + x.y > y + HEAD + 14) break;
          d = x.d;
        }
      }
      if (R.scrollTop >= R.scrollHeight - R.clientHeight - 2 && R.scrollTop > 0) d = D[D.length - 1].d;
      if (d !== now || H) {
        now = d;
        paint();
      }
    }
    /* The chart: one bar for some days, a colour for each folder. */
    const X = (d) => 10 + ((d - lo) / (hi - lo)) * (W - 20);
    function paint() {
      if (due || !alive || !W) return;
      due = true;
      requestAnimationFrame(() => {
        due = false;
        if (!alive) return;
        const p = devicePixelRatio || 1;
        if (cv.width !== ((W * p) | 0) || cv.height !== ((H * p) | 0)) {
          cv.width = W * p;
          cv.height = H * p;
        }
        c.setTransform(p, 0, 0, p, 0, 0);
        c.clearRect(0, 0, W, H);
        const st = Math.max(1, Math.ceil((hi - lo) / ((W - 20) / (sm ? 6 : 9)))),
          bins = new Map();
        for (const n of D) {
          const b = Math.floor((hi - 1 - n.d) / st);
          (bins.get(b) || bins.set(b, {}).get(b))[n.s] = (bins.get(b)[n.s] || 0) + 1;
        }
        const top = Math.max(...[...bins.values()].map((o) => Object.values(o).reduce((a, b) => a + b, 0))),
          base = H - 25,
          px = X(now + 0.5),
          at = Math.floor((hi - 1 - now) / st);
        c.font = '13px "Host Grotesk",sans-serif';
        let last = -99;
        for (let d = Math.ceil(lo); d < hi; d++) {
          const u = new Date(d * 864e5);
          if (u.getUTCDate() !== 1) continue;
          const jan = u.getUTCMonth() === 0,
            x = X(d);
          if (!jan && ((hi - lo) / 30) * 46 > W && u.getUTCMonth() % 3) continue;
          const s = dd(d, jan ? { year: "numeric" } : { month: "short" });
          if (x < last || x + c.measureText(s).width > W - 6) continue;
          c.fillStyle = jan ? "#e0e0e0" : "#969696";
          c.fillText(s, x, H - 8);
          last = x + c.measureText(s).width + 12;
        }
        for (const [b, o] of bins) {
          const x = X(hi - (b + 1) * st),
            w = Math.max(1.5, X(hi - b * st) - x - 2);
          let y = base;
          const v = Object.values(o).reduce((a, b) => a + b, 0),
            h = Math.max(3, (v / top) * (base - 28));
          c.save();
          c.beginPath();
          c.roundRect(x, base - h, w, h, Math.min(3, w / 2));
          c.clip();
          c.globalAlpha = b === at ? 1 : 0.62;
          for (const s of ids) {
            if (!o[s]) continue;
            const q = (o[s] / v) * h;
            c.fillStyle = SP[s][2];
            c.fillRect(x, y - q, w, q + 0.5);
            y -= q;
          }
          c.restore();
        }
        const s = dd(now, { day: "numeric", month: "short", year: "numeric" }),
          q = c.measureText(s).width + 18,
          lx = Math.max(4, Math.min(W - q - 4, px - q / 2));
        c.fillStyle = "#fff";
        c.fillRect(px - 0.75, 22, 1.5, base - 22);
        c.beginPath();
        c.roundRect(lx, 3, q, 21, 10.5);
        c.fill();
        c.fillStyle = "#111";
        c.fillText(s, lx + 9, 18);
      });
    }
    function jump(d) {
      let best = null;
      for (const m of M)
        for (const x of m.days) if (!best || Math.abs(x.d - d) < Math.abs(best[1].d - d)) best = [m, x];
      if (best) R.scrollTop = best[1].d === D[0].d ? 0 : best[0].y + best[1].y - HEAD - 12;
    }
    const from = (e) =>
      jump(Math.round(lo + ((e.clientX - cv.getBoundingClientRect().left - 10) / (W - 20)) * (hi - lo) - 0.5));
    let hold = false;
    cv.onpointerdown = (e) => {
      hold = true;
      try {
        cv.setPointerCapture(e.pointerId);
      } catch {}
      from(e);
    };
    cv.onpointermove = (e) => hold && from(e);
    cv.onpointerup = cv.onpointercancel = () => (hold = false);
    cv.onkeydown = (e) => {
      const s = { ArrowLeft: -7, ArrowRight: 7, Home: -9999, End: 9999 }[e.key];
      if (s) {
        e.preventDefault();
        jump(now + s);
      }
    };
    R.onscroll = show;
    const ro = new ResizeObserver(() => {
      const d = now,
        first = !W;
      W = cv.clientWidth;
      H = cv.clientHeight;
      if (!W) return;
      const old = cols;
      lay();
      if (!first && old !== cols) jump(d);
      show();
      paint();
    });
    ro.observe(R);
    ro.observe(cv);
    document.fonts?.ready.then(paint);
    return {
      paint() {
        was = "";
        show();
      },
      end() {
        alive = false;
        ro.disconnect();
      },
    };
  },
  /* What led to what. Where no note says it, a dashed line comes from the most
   alike of the day before. */
  flow(el, L) {
    const on = [...L].sort((a, b) => a.at - b.at).slice(-60),
      ids = new Map(on.map((n) => [n.id, { n }])),
      B = [...ids.values()],
      tall = el.clientWidth < el.clientHeight * 0.85,
      CW = tall ? 186 : 216,
      CH = 66;
    for (const b of B) b.from = (b.n.from || []).map((i) => ids.get(i)).filter(Boolean);
    {
      const days = [...new Set(on.map((n) => n.d))];
      for (const b of B) {
        const i = days.indexOf(b.n.d);
        if (b.from.length || !i) continue;
        const like = (m) =>
          m.n.g.filter((g) => b.n.g.includes(g)).length * 2 + (m.n.s === b.n.s) + (m.n.sub === b.n.sub && !!b.n.sub);
        b.from = [B.filter((m) => m.n.d === days[i - 1]).reduce((x, m) => (like(m) > like(x) ? m : x))];
        b.soft = true;
      }
    }
    const dep = (b) => (b.c ??= ((b.c = 0), b.from.length ? 1 + Math.max(...b.from.map(dep)) : 0));
    B.forEach(dep);
    const cols = [];
    for (const b of B) (cols[b.c] ??= []).push(b);
    cols.forEach((c, i) => {
      for (const b of c) b.w = b.from.length ? b.from.reduce((s, f) => s + f.y, 0) / b.from.length : 0;
      c.sort((a, b) => a.w - b.w);
      c.forEach((b, j) => {
        if (tall) {
          b.y = i * (CH + 58);
          b.x = (j - (c.length - 1) / 2) * (CW + 14);
        } else {
          b.x = i * (CW + 78);
          b.y = (j - (c.length - 1) / 2) * (CH + 20);
        }
      });
    });
    if (tall) {
      const m = Math.min(...B.map((b) => b.x));
      B.forEach((b) => (b.x -= m));
    }
    const X2 = Math.max(...B.map((b) => b.x)) + CW,
      Y1 = Math.min(...B.map((b) => b.y)),
      Y2 = Math.max(...B.map((b) => b.y)) + CH;
    let k = 0,
      ox,
      oy,
      W,
      H;
    const C = surface(el, {
      draw,
      hit(x, y) {
        const a = (x - ox) / k,
          b = (y - oy) / k;
        return B.find((q) => a > q.x && a < q.x + CW && b > q.y && b < q.y + CH)?.n.id;
      },
      zoom(f, x, y) {
        const n = Math.max(0.12, Math.min(2.2, k * f));
        ox = x - ((x - ox) * n) / k;
        oy = y - ((y - oy) * n) / k;
        k = n;
      },
      pan(x, y) {
        ox += x;
        oy += y;
      },
      fit() {
        k = Math.min((W - 60) / X2, (H - 130) / (Y2 - Y1), 1.2);
        ox = (W - X2 * k) / 2;
        oy = H / 2 - ((Y1 + Y2) / 2) * k;
      },
    });
    $(".zoom", el).style.cssText = "right:auto;left:12px";
    el.insertAdjacentHTML(
      "beforeend",
      `<div class="leg">${[...new Set(on.map((n) => n.s))].map((s) => `<span style="--c:${SP[s][2]}"><i></i>${esc(SP[s][0])}</span>`).join("")}</div>`,
    );
    function draw(c, w, h, over) {
      const first = !k;
      W = w;
      H = h;
      if (first) {
        k = tall ? Math.max(0.8, Math.min(1, (w - 24) / (CW * 2 + 14))) : 0.8;
        const e = ids.get(S.sel);
        ox = e ? w / 2 - (e.x + CW / 2) * k : tall ? w / 2 - (X2 / 2) * k : w - 36 - X2 * k;
        oy = e ? h / 2 - (e.y + CH / 2) * k : tall ? h - 76 - Y2 * k : h / 2 + 16 - ((Y1 + Y2) / 2) * k;
      }
      const F = over || S.sel,
        foc = ids.get(F),
        near = (b) => !foc || b === foc || foc.from.includes(b) || b.from.includes(foc);
      c.setTransform(c.dpr * k, 0, 0, c.dpr * k, c.dpr * ox, c.dpr * oy);
      for (const b of B)
        for (const f of b.from) {
          const hot = foc && (f === foc || b === foc);
          c.globalAlpha = foc ? (hot ? 1 : 0.16) : 0.55;
          c.strokeStyle = SP[b.n.s][2];
          c.setLineDash(b.soft ? [5, 5] : []);
          c.lineWidth = hot ? 2.2 : 1.3;
          if (tall) {
            const x = f.x + CW / 2,
              y = f.y + CH,
              u = b.x + CW / 2,
              v = b.y,
              m = Math.max(26, (v - y) / 2);
            c.beginPath();
            c.moveTo(x, y);
            c.bezierCurveTo(x, y + m, u, v - m, u, v - 3);
            c.stroke();
            c.fillStyle = c.strokeStyle;
            c.beginPath();
            c.moveTo(u, v);
            c.lineTo(u - 4, v - 7);
            c.lineTo(u + 4, v - 7);
            c.fill();
            continue;
          }
          const x = f.x + CW,
            y = f.y + CH / 2,
            u = b.x,
            v = b.y + CH / 2,
            m = Math.max(34, (u - x) / 2);
          c.beginPath();
          c.moveTo(x, y);
          c.bezierCurveTo(x + m, y, u - m, v, u - 3, v);
          c.stroke();
          c.fillStyle = c.strokeStyle;
          c.beginPath();
          c.moveTo(u, v);
          c.lineTo(u - 7, v - 4);
          c.lineTo(u - 7, v + 4);
          c.fill();
        }
      c.setLineDash([]);
      for (const b of B) {
        const q = SP[b.n.s],
          me = b.n.id === S.sel || b.n.id === over;
        c.globalAlpha = near(b) ? 1 : 0.34;
        const g = c.createLinearGradient(b.x, b.y, b.x + CW * 0.7, b.y + CH);
        g.addColorStop(0, "#343434");
        g.addColorStop(1, "#202020");
        c.fillStyle = g;
        c.strokeStyle = me ? "#f0f0f0" : "#474747";
        c.lineWidth = me ? 1.8 : 1;
        c.beginPath();
        c.roundRect(b.x, b.y, CW, CH, 11);
        c.fill();
        c.stroke();
        c.fillStyle = q[2];
        c.beginPath();
        c.roundRect(b.x + 11, b.y + 12, 10, 10, 3);
        c.fill();
        if (k > 0.42) {
          c.font = '13px "Host Grotesk",sans-serif';
          c.fillStyle = "#a2a2a2";
          c.fillText(who(b.n.by), b.x + 28, b.y + 21.5);
          const dt = dd(b.n.d, { day: "numeric", month: "short" });
          const dx = b.x + CW - 12 - c.measureText(dt).width;
          c.fillText(dt, dx, b.y + 21.5);
          if (b.n.files.length) {
            c.save();
            c.translate(dx - 20, b.y + 9);
            c.scale(0.65, 0.65);
            c.lineWidth = 2;
            c.strokeStyle = "#a2a2a2";
            c.stroke(CLIP);
            c.restore();
          }
          c.font = '14px "Host Grotesk",sans-serif';
          c.fillStyle = "#f0f0f0";
          c.fillText(fit(c, b.n.x, CW - 24), b.x + 12, b.y + 47);
        } else {
          c.fillStyle = "#8a8a8a";
          c.fillRect(b.x + 12, b.y + 34, CW * 0.72, 5);
          c.fillRect(b.x + 12, b.y + 46, CW * 0.45, 5);
        }
      }
      // The whole flow, small, with the part on the screen.
      c.setTransform(c.dpr, 0, 0, c.dpr, 0, 0);
      c.globalAlpha = 1;
      if (w > 620) {
        const mw = 196,
          mh = 84,
          mx = w - mw - 12,
          my = h - mh - 12,
          z = Math.min((mw - 20) / X2, (mh - 20) / (Y2 - Y1)),
          a = mx + (mw - X2 * z) / 2,
          b0 = my + mh / 2 - ((Y1 + Y2) / 2) * z;
        c.fillStyle = "#1b1b1bf2";
        c.strokeStyle = "#3a3a3a";
        c.lineWidth = 1;
        c.beginPath();
        c.roundRect(mx, my, mw, mh, 11);
        c.fill();
        c.stroke();
        for (const b of B) {
          c.fillStyle = SP[b.n.s][2];
          c.fillRect(a + b.x * z, b0 + b.y * z, Math.max(2, CW * z), Math.max(1.5, CH * z));
        }
        c.save();
        c.beginPath();
        c.roundRect(mx, my, mw, mh, 11);
        c.clip();
        c.strokeStyle = "#f0f0f0";
        c.fillStyle = "#ffffff14";
        c.beginPath();
        c.roundRect(a - (ox / k) * z, b0 - (oy / k) * z, (w / k) * z, (h / k) * z, 4);
        c.fill();
        c.stroke();
        c.restore();
      }
    }
    return C;
  },
  graph(el, L) {
    let A = [],
      E = [],
      near = [],
      X,
      Y,
      VX,
      VY,
      R0,
      far,
      wire = new Float32Array(0),
      fx = -1,
      a = 1,
      k = 0,
      ox = 0,
      oy = 0,
      W = 0,
      H = 0,
      free = true,
      hl = 0,
      foc = null,
      held = null,
      ch = new Int32Array(64),
      cm,
      cx,
      cy,
      cs,
      lab = [];
    const calm = matchMedia("(prefers-reduced-motion:reduce)").matches,
      O = S.g;
    const ix = new Map();
    function build() {
      if (X) save();
      A = [];
      E = [];
      ix.clear();
      const put = (id, o) => {
        let i = ix.get(id);
        if (i == null) {
          i = A.length;
          ix.set(id, i);
          A.push({ id, deg: 0, ...o });
        }
        return i;
      };
      for (const n of L) put(n.id, { n, c: O.color ? SP[n.s][2] : "#a9a9a9" });
      for (const n of L) {
        const i = ix.get(n.id);
        if (O.tags) for (const g of n.g) E.push([i, put("#" + g, { tag: g, c: "#e6e6e6" })]);
        for (const f of n.from || []) if (ix.has(f)) E.push([ix.get(f), i, 1]);
      }
      for (const [i, j] of E) {
        A[i].deg++;
        A[j].deg++;
      }
      if (!O.orphans) {
        const keep = A.map((n) => n.deg > 0),
          m = [];
        let q = 0;
        A.forEach((n, i) => (m[i] = keep[i] ? q++ : -1));
        A = A.filter((n, i) => keep[i]);
        E = E.map((e) => [m[e[0]], m[e[1]], e[2]]);
        ix.clear();
        A.forEach((n, i) => ix.set(n.id, i));
      }
      const N = A.length;
      [X, Y, VX, VY, R0] = [0, 0, 0, 0, 0].map(() => new Float64Array(N));
      near = A.map(() => []);
      for (const [i, j] of E) {
        near[i].push(j);
        near[j].push(i);
      }
      /* Small groups apart from the rest are pulled closer, whole. */ far = new Uint8Array(N);
      const seen = new Uint8Array(N);
      for (let i = 0; i < N; i++) {
        if (seen[i]) continue;
        const g = [i];
        seen[i] = 1;
        for (let q = 0; q < g.length; q++)
          for (const j of near[g[q]])
            if (!seen[j]) {
              seen[j] = 1;
              g.push(j);
            }
        if (g.length < N / 4) for (const j of g) far[j] = 1;
      }
      let fresh = 0;
      for (let i = 0; i < N; i++)
        if (A[i].tag) {
          const p = POS.get(A[i].id);
          if (p) [X[i], Y[i]] = p;
          else {
            fresh++;
            const z = 30 * Math.sqrt((i % 60) + 1),
              w = i * 2.4;
            X[i] = Math.cos(w) * z;
            Y[i] = Math.sin(w) * z;
          }
        }
      for (let i = 0; i < N; i++)
        if (!A[i].tag) {
          const p = POS.get(A[i].id);
          if (p) [X[i], Y[i]] = p;
          else {
            fresh++;
            const h = near[i].find((j) => A[j].tag),
              w = i * 2.4,
              z = h == null ? 8 * Math.sqrt(i + 1) : 14 + (i % 23);
            X[i] = (h == null ? 0 : X[h]) + Math.cos(w) * z;
            Y[i] = (h == null ? 0 : Y[h]) + Math.sin(w) * z;
          }
        }
      size();
      lab = A.map((n, i) => i).sort((p, q) => A[q].deg - A[p].deg);
      a = fresh > N / 2 ? 1 : fresh ? 0.5 : 0.12;
      for (let i = calm ? 280 : fresh > N / 2 ? 70 : 0; i--;) tick();
    }
    const size = () => A.forEach((n, i) => (R0[i] = (2.3 + Math.sqrt(n.deg) * (n.tag ? 0.95 : 0.62)) * O.size));
    const save = () => A.forEach((n, i) => POS.set(n.id, [X[i], Y[i]]));
    /* Repulsion by groups of far nodes (Barnes-Hut), springs on the links, and a pull to the centre that follows the shape of the screen. */
    function tick() {
      const N = A.length;
      if (!N) return;
      let x0 = 1e9,
        y0 = 1e9,
        x1 = -1e9,
        y1 = -1e9;
      for (let i = 0; i < N; i++) {
        x0 = Math.min(x0, X[i]);
        x1 = Math.max(x1, X[i]);
        y0 = Math.min(y0, Y[i]);
        y1 = Math.max(y1, Y[i]);
      }
      const S0 = Math.max(x1 - x0, y1 - y0) + 1,
        cap = N * 8 + 64;
      if (ch.length < cap * 4) {
        ch = new Int32Array(cap * 4);
        cm = new Float64Array(cap);
        cx = new Float64Array(cap);
        cy = new Float64Array(cap);
        cs = new Float64Array(cap);
      }
      let nc = 1;
      ch.fill(0);
      cs[0] = S0;
      for (let i = 0; i < N; i++) {
        let c = 0,
          px = x0,
          py = y0,
          z = S0;
        for (let d = 0; d < 26; d++) {
          z /= 2;
          const q = (X[i] > px + z ? 1 : 0) | (Y[i] > py + z ? 2 : 0);
          if (q & 1) px += z;
          if (q & 2) py += z;
          const at = c * 4 + q,
            v = ch[at];
          if (!v) {
            ch[at] = -i - 1;
            break;
          }
          if (v > 0) {
            c = v;
            continue;
          }
          if (nc >= cap - 1) break;
          const j = -v - 1,
            n = nc++,
            h = z / 2;
          cs[n] = z;
          ch[at] = n;
          ch[n * 4 + ((X[j] > px + h ? 1 : 0) | (Y[j] > py + h ? 2 : 0))] = -j - 1;
          c = n;
        }
      }
      for (let c = nc; c--;) {
        let m = 0,
          sx = 0,
          sy = 0;
        for (let q = 0; q < 4; q++) {
          const v = ch[c * 4 + q];
          if (v > 0) {
            m += cm[v];
            sx += cx[v] * cm[v];
            sy += cy[v] * cm[v];
          } else if (v < 0) {
            m++;
            sx += X[-v - 1];
            sy += Y[-v - 1];
          }
        }
        cm[c] = m;
        cx[c] = m ? sx / m : 0;
        cy[c] = m ? sy / m : 0;
      }
      const F = -52 * O.repel * a,
        st = STACK;
      for (let i = 0; i < N; i++) {
        let n = 1;
        st[0] = 0;
        while (n) {
          const c = st[--n];
          for (let q = 0; q < 4; q++) {
            const v = ch[c * 4 + q];
            if (!v) continue;
            let m = 1,
              dx,
              dy;
            if (v > 0) {
              dx = cx[v] - X[i];
              dy = cy[v] - Y[i];
              const d = dx * dx + dy * dy;
              if (cs[v] * cs[v] > d * 0.9) {
                st[n++] = v;
                continue;
              }
              m = cm[v];
            } else {
              const j = -v - 1;
              if (j === i) continue;
              dx = X[j] - X[i] || 0.01;
              dy = Y[j] - Y[i] || 0.01;
            }
            const d = Math.max(30, dx * dx + dy * dy);
            if (d > 490000) continue;
            VX[i] += (dx * m * F) / d;
            VY[i] += (dy * m * F) / d;
          }
        }
      }
      const D = 30 * O.dist;
      for (const [i, j] of E) {
        const p = A[i].deg,
          q = A[j].deg;
        let dx = X[j] + VX[j] - X[i] - VX[i] || 0.01,
          dy = Y[j] + VY[j] - Y[i] - VY[i] || 0.01,
          d = Math.hypot(dx, dy),
          f = (((d - D - R0[j]) / d) * a * O.link) / Math.min(p, q);
        dx *= f;
        dy *= f;
        const b = p / (p + q);
        VX[j] -= dx * b;
        VY[j] -= dy * b;
        VX[i] += dx * (1 - b);
        VY[i] += dy * (1 - b);
      }
      const r = W && H ? Math.max(0.4, Math.min(2.2, (W / H) ** 1.3)) : 1.4,
        g = 0.055 * O.center * a;
      for (let i = 0; i < N; i++) {
        const u = far[i] ? g * 1.9 : g;
        VX[i] -= (X[i] * u) / r;
        VY[i] -= Y[i] * u * r;
        if (i === fx) {
          VX[i] = VY[i] = 0;
          continue;
        }
        X[i] += VX[i] *= 0.6;
        Y[i] += VY[i] *= 0.6;
      }
      a += ((fx >= 0 ? 0.3 : 0) - a) * 0.023;
    }
    const at = (x, y) => {
      const gx = (x - ox) / k,
        gy = (y - oy) / k,
        m = (coarse ? 13 : 5) / k;
      let b = -1,
        bd = 1e9;
      for (let i = 0; i < A.length; i++) {
        const d = Math.hypot(X[i] - gx, Y[i] - gy) - R0[i];
        if (d < m && d < bd) {
          bd = d;
          b = i;
        }
      }
      return b;
    };
    const C = surface(el, {
      draw,
      hit(x, y) {
        return A[at(x, y)]?.id;
      },
      zoom(f, x, y) {
        free = false;
        const n = Math.max(0.12, Math.min(8, k * f));
        ox = x - ((x - ox) * n) / k;
        oy = y - ((y - oy) * n) / k;
        k = n;
      },
      pan(dx, dy) {
        free = false;
        ox += dx;
        oy += dy;
      },
      fit() {
        free = true;
      },
      grab(id) {
        fx = ix.get(id) ?? -1;
        foc = null;
      },
      drag(x, y) {
        free = false;
        X[fx] = (x - ox) / k;
        Y[fx] = (y - oy) / k;
        a = Math.max(a, 0.3);
      },
      drop() {
        fx = -1;
      },
      tip(id) {
        if (id[0] !== "#") return;
        return `${esc(id.slice(1))}<small>${A[ix.get(id)]?.deg}</small>`;
      },
      click(id) {
        if (id?.[0] !== "#") {
          hold(null);
          return !id;
        }
        hold(id);
        return true;
      },
    });
    function hold(id) {
      held = id;
      const i = $("#info", el);
      if (!i) return;
      i.innerHTML = id
        ? `<span>${esc(id.slice(1))} <span class="mute">${A[ix.get(id)]?.deg || 0}</span></span><button class="btn" data-tagf="${esc(id.slice(1))}">${t("Open")}</button>`
        : "";
      C.paint();
    }
    C.hold = (k) => hold("#" + k);
    C.conf = (b) => {
      if (b) build();
      else {
        size();
        a = Math.max(a, 0.35);
      }
      C.paint();
    };
    C.probe = () => ({ k, ox, oy, W, H, a, n: A.map((n, i) => [n.id, X[i] * k + ox, Y[i] * k + oy]) });
    const stop = C.end;
    C.end = () => {
      save();
      stop();
    };
    $(".zoom", el).insertAdjacentHTML(
      "afterbegin",
      `<button class="ib" data-gear aria-label="${t("Graph settings")}">${ic("cog")}</button>`,
    );
    el.insertAdjacentHTML("beforeend", '<div id="info"></div>');
    function draw(c, w, h, over) {
      const first = !W;
      W = w;
      H = h;
      if (first) build();
      const run = a > 0.004 || fx >= 0;
      if (run) tick();
      if (free && A.length) {
        let x0 = 1e9,
          y0 = 1e9,
          x1 = -1e9,
          y1 = -1e9;
        for (let i = 0; i < A.length; i++) {
          x0 = Math.min(x0, X[i] - R0[i]);
          x1 = Math.max(x1, X[i] + R0[i]);
          y0 = Math.min(y0, Y[i] - R0[i]);
          y1 = Math.max(y1, Y[i] + R0[i]);
        }
        const z = Math.min((w - 36) / (x1 - x0 + 1), (h - 64) / (y1 - y0 + 1), 3),
          q = first || !k || !run ? 1 : 0.14,
          u = w / 2 - ((x0 + x1) / 2) * z,
          v = h / 2 - 6 - ((y0 + y1) / 2) * z;
        k += (z - k) * q;
        ox += (u - ox) * q;
        oy += (v - oy) * q;
      }
      const now = fx >= 0 ? A[fx].id : over || held || (ix.has(S.sel) ? S.sel : null);
      if (now) foc = now;
      const want = now ? 1 : 0;
      hl += (want - hl) * (calm ? 1 : 0.22);
      if (Math.abs(want - hl) < 0.01) hl = want;
      const f = hl ? (ix.get(foc) ?? -1) : -1,
        nb = f >= 0 ? new Set(near[f]) : null,
        lit = (i) => !nb || i === f || nb.has(i);
      c.setTransform(c.dpr * k, 0, 0, c.dpr * k, c.dpr * ox, c.dpr * oy);
      const gpu = WIRE.on(c.canvas),
        al0 = Math.min(0.17, 0.05 + k * 0.1) * (1 - hl * 0.8);
      if (gpu) {
        if (wire.length < E.length * 4) wire = new Float32Array(E.length * 4);
        let q = 0;
        for (const [i, j] of E) {
          wire[q++] = X[i];
          wire[q++] = Y[i];
          wire[q++] = X[j];
          wire[q++] = Y[j];
        }
        const p = c.dpr;
        WIRE.size(c.canvas.width, c.canvas.height);
        WIRE.draw(wire, E.length, ox * p, oy * p, k * p, 0.9 * O.line * p, 1, 1, 1, al0 * 0.8);
      } else {
        c.lineWidth = (0.9 * O.line) / k;
        c.strokeStyle = "#fff";
        c.globalAlpha = al0;
        c.beginPath();
        for (const [i, j] of E) {
          c.moveTo(X[i], Y[i]);
          c.lineTo(X[j], Y[j]);
        }
        c.stroke();
      }
      if (f >= 0) {
        c.globalAlpha = 0.85 * hl;
        c.strokeStyle = "#a58bff";
        c.lineWidth = (1.3 * O.line) / k;
        c.beginPath();
        for (const j of near[f]) {
          c.moveTo(X[f], Y[f]);
          c.lineTo(X[j], Y[j]);
        }
        c.stroke();
      }
      if (O.arrows && k > 0.5) {
        c.globalAlpha = 0.5 * (1 - hl * 0.7);
        c.fillStyle = "#fff";
        const z = 4.5 / Math.sqrt(k);
        c.beginPath();
        for (const [i, j, d] of E) {
          if (!d) continue;
          const w = Math.atan2(Y[j] - Y[i], X[j] - X[i]),
            x = X[j] - Math.cos(w) * (R0[j] + 1),
            y = Y[j] - Math.sin(w) * (R0[j] + 1);
          c.moveTo(x, y);
          c.lineTo(x - Math.cos(w - 0.4) * z, y - Math.sin(w - 0.4) * z);
          c.lineTo(x - Math.cos(w + 0.4) * z, y - Math.sin(w + 0.4) * z);
        }
        c.fill();
      }
      for (let i = 0; i < A.length; i++) {
        const sx = X[i] * k + ox,
          sy = Y[i] * k + oy;
        if (sx < -30 || sx > w + 30 || sy < -30 || sy > h + 30) continue;
        c.globalAlpha = lit(i) ? 1 : 1 - hl * 0.84;
        c.fillStyle = i === f && hl > 0.3 ? "#b9a5ff" : A[i].c;
        c.beginPath();
        c.arc(X[i], Y[i], R0[i], 0, 7);
        c.fill();
        if (A[i].id === S.sel) {
          c.globalAlpha = 1;
          c.strokeStyle = "#fff";
          c.lineWidth = 1.6 / k;
          c.beginPath();
          c.arc(X[i], Y[i], R0[i] + 3 / k, 0, 7);
          c.stroke();
        }
      }
      /* Names appear as the nodes grow on the screen. */
      c.setTransform(c.dpr, 0, 0, c.dpr, 0, 0);
      c.textAlign = "center";
      const put = [];
      let n = 0;
      const order = f >= 0 ? [f, ...lab.filter((i) => i !== f)] : lab;
      const lead = new Set(lab.filter((i) => A[i].tag).slice(0, w < 500 ? 9 : 16));
      for (const i of order) {
        if (n > 150) break;
        const q = A[i],
          near2 = nb && lit(i),
          z = R0[i] * k;
        let al = i === f ? 1 : Math.max(0, Math.min(1, (z * (q.tag ? 1.5 : 1) - O.text) / 3));
        if (near2 && near[f].length < 40) al = Math.max(al, hl);
        if (lead.has(i) && O.text < 9) al = Math.max(al, 0.92);
        if (!lit(i)) al *= 1 - hl * 0.9;
        if (al < 0.06) continue;
        const x = X[i] * k + ox,
          y = Y[i] * k + oy + z + 14;
        if (x < -40 || x > w + 40 || y < 0 || y > h + 10) continue;
        c.font = `${q.tag ? 500 : 400} ${q.tag ? 14 : 13}px "Host Grotesk",sans-serif`;
        const s = q.tag ? q.tag : fit(c, q.n.x, i === f ? 260 : 150),
          u = c.measureText(s).width / 2 + 4;
        if (i !== f && put.some((p) => Math.abs(p[0] - x) < p[2] + u && Math.abs(p[1] - y) < 16)) continue;
        put.push([x, y, u]);
        n++;
        c.globalAlpha = al;
        c.lineWidth = 3.5;
        c.lineJoin = "round";
        c.strokeStyle = "#161616cc";
        c.strokeText(s, x, y);
        c.fillStyle = q.tag ? "#f2f2f2" : "#c9c9c9";
        c.fillText(s, x, y);
      }
      c.textAlign = "left";
      c.globalAlpha = 1;
      if (a > 0.004 || fx >= 0 || hl !== want) C.paint();
    }
    return C;
  },
};
/* The links are drawn by the graphics card, and by the canvas where there is none. */
const WIRE = (() => {
  let cv,
    gl,
    pr,
    u,
    buf,
    lost = false;
  const sh = (t, x) => {
    const s = gl.createShader(t);
    gl.shaderSource(s, x);
    gl.compileShader(s);
    gl.attachShader(pr, s);
  };
  function start() {
    cv = document.createElement("canvas");
    cv.className = "wire";
    cv.addEventListener("webglcontextlost", () => {
      lost = true;
    });
    gl = cv.getContext("webgl2", { alpha: true, antialias: false, depth: false, premultipliedAlpha: true });
    if (!gl) return;
    pr = gl.createProgram();
    sh(
      gl.VERTEX_SHADER,
      `#version 300 es
in vec4 e;uniform vec3 v;uniform vec2 z;uniform float w;out float s;void main(){vec2 a=e.xy*v.z+v.xy,b=e.zw*v.z+v.xy,d=normalize(b-a+1e-5),n=vec2(-d.y,d.x);float q=float(gl_VertexID%2)*2.-1.;s=q*(w*.5+1.);vec2 p=(gl_VertexID<2?a:b)+n*s;gl_Position=vec4(p/z*2.-1.,0,1);gl_Position.y*=-1.;}`,
    );
    sh(
      gl.FRAGMENT_SHADER,
      `#version 300 es
precision highp float;in float s;uniform float w;uniform vec4 k;out vec4 o;void main(){o=k*clamp(w*.5+.5-abs(s),0.,1.);}`,
    );
    gl.linkProgram(pr);
    if (!gl.getProgramParameter(pr, gl.LINK_STATUS)) {
      gl = null;
      return;
    }
    gl.useProgram(pr);
    u = (n) => gl.getUniformLocation(pr, n);
    u = { v: u("v"), z: u("z"), w: u("w"), k: u("k") };
    buf = gl.createBuffer();
    gl.bindBuffer(gl.ARRAY_BUFFER, buf);
    const e = gl.getAttribLocation(pr, "e");
    gl.enableVertexAttribArray(e);
    gl.vertexAttribPointer(e, 4, gl.FLOAT, false, 0, 0);
    gl.vertexAttribDivisor(e, 1);
    gl.enable(gl.BLEND);
    gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_ALPHA);
  }
  return {
    on(over) {
      if (!cv) start();
      if (!gl || lost) return false;
      if (cv.nextSibling !== over) over.before(cv);
      return true;
    },
    size(w, h) {
      if (cv.width !== w || cv.height !== h) {
        cv.width = w;
        cv.height = h;
      }
      gl.viewport(0, 0, w, h);
      gl.clearColor(0, 0, 0, 0);
      gl.clear(gl.COLOR_BUFFER_BIT);
      gl.uniform2f(u.z, w, h);
    },
    draw(d, n, x, y, k, w, r, g, b, a) {
      gl.uniform3f(u.v, x, y, k);
      gl.uniform1f(u.w, w);
      gl.uniform4f(u.k, r * a, g * a, b * a, a);
      gl.bufferData(gl.ARRAY_BUFFER, d.subarray(0, n * 4), gl.DYNAMIC_DRAW);
      gl.drawArraysInstanced(gl.TRIANGLE_STRIP, 0, 4, n);
    },
  };
})();
const POS = new Map(),
  STACK = new Int32Array(4096);
function gear(b) {
  const O = S.g,
    sw = (k, l) =>
      `<div class="row"><span class="grow">${t(l)}</span><button class="sw" role="switch" data-k="${k}" aria-checked="${O[k]}" aria-label="${t(l)}"></button></div>`,
    ra = (k, l, a, z) =>
      `<label>${t(l)}<input type="range" id="g-${k}" data-k="${k}" min="${a}" max="${z}" step="0.05" value="${k === "text" ? 10 - O.text : O[k]}"></label>`;
  const el = pop(
    b,
    `<div class="gs">${sw("tags", "Tags")}${sw("orphans", "Orphans")}${sw("color", "Folder colours")}${sw("arrows", "Arrows")}${ra("text", "Labels", 0, 10)}${ra("size", "Nodes", 0.4, 2.5)}${ra("line", "Lines", 0.3, 3)}${ra("center", "Centre", 0.1, 3)}${ra("repel", "Repel", 0.1, 4)}${ra("link", "Link force", 0.1, 1.6)}${ra("dist", "Distance", 0.3, 5)}</div><button class="act mute">${ic("hist")}${t("Reset")}</button>`,
  );
  if (!el) return;
  el.style.maxHeight = small() ? "" : "calc(100vh - 20px)";
  place();
  el.oninput = (e) => {
    const k = e.target.dataset.k;
    O[k] = k === "text" ? 10 - e.target.value : +e.target.value;
    V.conf();
  };
  el.onclick = (e) => {
    const x = e.target.closest("button");
    if (!x) return;
    if (x.dataset.k) {
      x.setAttribute("aria-checked", (O[x.dataset.k] = !O[x.dataset.k]));
      V.conf(1);
    } else {
      Object.assign(O, {
        tags: true,
        orphans: true,
        color: true,
        arrows: false,
        text: 5,
        size: 1,
        line: 1,
        center: 1,
        repel: 1,
        link: 1,
        dist: 1,
      });
      shut();
      V.conf(1);
    }
  };
}
const fit = (c, s, w) => {
  s = s.replace(/\s+/g, " ").slice(0, 90);
  if (c.measureText(s).width <= w) return s;
  while (s && c.measureText(s + "…").width > w) s = s.slice(0, -1);
  return s + "…";
};
const near = (H, x, y, r) => {
  let b = null,
    m = 1e9;
  for (const [a, c, id, w, h] of H) {
    const d = w ? (Math.abs(a - x) < w && Math.abs(c - y) < h ? 0 : 99) : Math.hypot(a - x, c - y);
    if (d < r && d < m) {
      m = d;
      b = id;
    }
  }
  return b;
};
/* A canvas to drag, zoom and point at. */
function surface(el, o) {
  el.innerHTML = `<canvas tabindex="0" aria-label="${t({ time: "Timeline", flow: "Flow" }[S.view] || "Graph")}"></canvas><div class="zoom"><button class="ib" data-z="0.7" aria-label="${t("Zoom out")}">${ic("minus")}</button><button class="ib" data-z="0" aria-label="${t("Fit")}">${ic("fit")}</button><button class="ib" data-z="1.43" aria-label="${t("Zoom in")}">${ic("plus")}</button></div>`;
  const cv = $("canvas", el),
    c = cv.getContext("2d"),
    tip = $("#tip"),
    pt = new Map();
  let over = null,
    moved = 0,
    took = null,
    w = 0,
    h = 0,
    alive = true,
    due = false;
  const paint = () => {
    if (due || !alive || !w || !h) return;
    due = true;
    requestAnimationFrame(() => {
      due = false;
      if (!alive) return;
      c.dpr = devicePixelRatio || 1;
      if (cv.width !== ((w * c.dpr) | 0) || cv.height !== ((h * c.dpr) | 0)) {
        cv.width = w * c.dpr;
        cv.height = h * c.dpr;
      }
      c.setTransform(c.dpr, 0, 0, c.dpr, 0, 0);
      c.clearRect(0, 0, w, h);
      o.draw(c, w, h, over);
    });
  };
  const ro = new ResizeObserver(() => {
    const dx = (el.clientWidth - w) / 2;
    if (w && o.click) o.pan(dx, 0);
    w = el.clientWidth;
    h = el.clientHeight;
    if (w && h) paint();
  });
  ro.observe(el);
  const xy = (e) => {
    const r = cv.getBoundingClientRect();
    return [e.clientX - r.left, e.clientY - r.top];
  };
  const point = (e) => {
    const [x, y] = xy(e);
    over = o.hit(x, y);
    cv.classList.toggle("hit", !!over);
    if (!over) tip.innerHTML = "";
    else {
      const n = N.find((n) => n.id === over);
      tip.innerHTML =
        o.tip?.(over) ||
        ((n) => (n ? `${esc(n.x.slice(0, 150))}<small>${esc(who(n.by))}, ${dd(n.d)}${n.files.length ? `, ${FILES.count(n.files.length)}` : ""}</small>` : ""))(n && then(n));
      tip.style.left = Math.min(e.clientX + 14, innerWidth - 300) + "px";
      tip.style.top = Math.min(e.clientY + 16, innerHeight - 90) + "px";
    }
    paint();
  };
  cv.onpointerdown = (e) => {
    try {
      cv.setPointerCapture(e.pointerId);
    } catch {}
    pt.set(e.pointerId, xy(e));
    moved = 0;
    if (o.grab) {
      if (took) {
        o.drop();
        took = null;
      }
      if (pt.size === 1) {
        took = o.hit(...xy(e));
        if (took) o.grab(took);
      }
    }
  };
  cv.onpointermove = (e) => {
    const a = pt.get(e.pointerId);
    if (!a) {
      point(e);
      return;
    }
    const b = xy(e);
    if (pt.size === 2) {
      const q = [...pt].find((p) => p[0] !== e.pointerId)[1];
      o.zoom(
        Math.hypot(b[0] - q[0], b[1] - q[1]) / (Math.hypot(a[0] - q[0], a[1] - q[1]) || 1),
        (b[0] + q[0]) / 2,
        (b[1] + q[1]) / 2,
      );
      moved = 99;
    } else {
      moved += Math.hypot(b[0] - a[0], b[1] - a[1]);
      if (moved > 4 && took) {
        o.drag(...b);
        cv.classList.add("drag");
        tip.innerHTML = "";
      } else if (moved > 4) {
        o.pan(b[0] - a[0], b[1] - a[1]);
        cv.classList.add("drag");
        tip.innerHTML = "";
      }
    }
    pt.set(e.pointerId, b);
    paint();
  };
  cv.onpointerup = cv.onpointercancel = (e) => {
    const had = pt.delete(e.pointerId);
    if (took) {
      o.drop();
      took = null;
    }
    cv.classList.remove("drag");
    if (had && moved <= 4 && e.type === "pointerup") {
      const [x, y] = xy(e),
        id = o.hit(x, y);
      if (!o.click?.(id, x, y) && id) {
        tip.innerHTML = "";
        over = null;
        pick(id);
      }
      paint();
    }
  };
  cv.onpointerleave = () => {
    over = null;
    tip.innerHTML = "";
    paint();
  };
  cv.addEventListener(
    "wheel",
    (e) => {
      e.preventDefault();
      const [x, y] = xy(e);
      if (Math.abs(e.deltaX) > Math.abs(e.deltaY)) o.pan(-e.deltaX, 0);
      else o.zoom(Math.exp(-e.deltaY * 0.0016), x, y);
      point(e);
    },
    { passive: false },
  );
  cv.onkeydown = (e) => {
    const m = { ArrowLeft: [60, 0], ArrowRight: [-60, 0], ArrowUp: [0, 60], ArrowDown: [0, -60] }[e.key];
    if (m) o.pan(...m);
    else if (e.key === "+" || e.key === "=") o.zoom(1.3, w / 2, h / 2);
    else if (e.key === "-") o.zoom(0.77, w / 2, h / 2);
    else return;
    e.preventDefault();
    paint();
  };
  $(".zoom", el).onclick = (e) => {
    const b = e.target.closest("button");
    if (!b) return;
    if ("gear" in b.dataset) {
      e.stopPropagation();
      gear(b);
      return;
    }
    +b.dataset.z ? o.zoom(+b.dataset.z, w / 2, h / 2) : o.fit();
    paint();
  };
  document.fonts?.ready.then(paint);
  return {
    paint,
    focus: paint,
    end() {
      alive = false;
      ro.disconnect();
      tip.innerHTML = "";
    },
  };
}

/* Screens */
const TABS = [
    ["list", "note", "List"],
    ["board", "board", "Board"],
  ],
  burger = () => "";
const tint = (n) => `hsl(${hash(n) % 360} 45% 22%)`,
  av = (b) =>
    `<span class="av" style="background:${b === "owner" ? "#3a3a3a" : tint(b)}">${esc([...who(b)][0] || "?")}</span>`;
const sel = (k, lab) =>
  `<button class="btn" data-sel="${k}" aria-haspopup="listbox" aria-label="${t(lab)}: ${esc(label(k, S[k]))}">${esc(label(k, S[k]))}${ic("down", "v")}</button>`;
const SETS = {
  idle: ["5m", "15m", "30m", "1h", "never"],
  max: ["1h", "8h", "1d", "never"],
  sessions: ["30d", "90d", "365d", "never", "off"],
  window: ["1m", "2m", "5m", "off"],
  every: ["10m", "30m", "2h", "12h", "1d", "never"],
  aging: ["less", "hide", "off"],
  erase: ["180d", "365d", "730d", "off"],
  old: ["30d", "90d", "180d", "365d"],
  versions: ["7/4/12", "14/8/12", "30/12/24", "off"],
  language: ["", ...Object.keys(LANGUAGES)],
  sort: ["new", "old", "az", "edits"],
};
const SORT = { new: "Newest", old: "Oldest", az: "A–Z", edits: "Most edited" },
  label = (k, v) =>
    k === "sort"
      ? t(SORT[v])
      : k === "language"
        ? LANGUAGES[v]?.name || t("From the browser")
        : v === "never"
          ? t({ sessions: "Always", every: "On opening and closing" }[k] || "Never")
          : k === "aging" && v !== "off"
            ? t(v === "hide" ? "Left out" : "Weigh less")
            : v === "off"
              ? t(
                  { sessions: "Do not record", window: "Never", erase: "Never", aging: "Same as the others" }[k] ||
                    "None",
                )
              : v
                  .replace(/^(\d+)m$/, "$1 min")
                  .replace(/^(\d+)h$/, "$1 h")
                  .replace(/^1d$/, "24 h")
                  .replace(/^(\d+)d$/, `$1 ${t("days")}`)
                  .replaceAll("/", " / ");
const SKILLS = skills({
  ...{ $, $$, esc, t, ic, tint, who, api, go, say, dlg, ask, secret, inp, history, ago, dayOf },
  here: () => S.open && S.at === "skills",
});
const SECRETS = secrets({
  ...{ $, esc, t, ic, tint, who, api, go, say, dlg, secret, inp, clip, ago },
  ais: () => A.map((a) => a.n),
  here: () => S.open && S.at === "secrets",
});
const FILES = files({
  ...{ $, $$, S, esc, t, ic, all, who, dd, loc, api, go, say, pick, editor, gone, locked, pop, shut, coarse },
  key: () => KEYS,
  later: () => (S.stale = true),
});
const WIKI = wiki({
  ...{ FILES, $, $$, S, F, esc, t, ic, all, full, color, who, dd, fold, loc, editor, draw, redraw, pick, origin, GENERAL },
  icon: (p) => LOOK.get(p)?.icon || SP[split(p)[0]]?.[3] || "space",
});
const PAGE = {
  wiki: () => WIKI.page(),
  secrets: () => SECRETS.page(),
  skills: () => SKILLS.page(),
  home() {
    const m = all(),
      soon = m.filter((n) => n.end).sort((a, b) => a.end - b.end),
      wk = m.filter((n) => n.d > D0 - 7).length,
      pw = m.filter((n) => n.d > D0 - 14 && n.d <= D0 - 7).length,
      ed = m.filter((n) => n.h.length && n.d > D0 - 30).length,
      bad = K.filter((k) => k.error),
      off = bad.length,
      day = new Map();
    for (const n of m) day.set(n.d, (day.get(n.d) || 0) + 1);
    const top = Math.max(1, ...day.values()),
      sp = Object.keys(SP)
        .map((s) => [s, m.filter((n) => n.s === s).length])
        .filter((x) => x[1])
        .sort((a, b) => b[1] - a[1]),
      mx = sp[0]?.[1] || 1,
      st = D0 - ((D0 + 3) % 7) - 51 * 7,
      num = (v) => v.toLocaleString(loc());
    const stat = (go, h, v, s, k = "") =>
      `<button class="tile stat ${k}" data-go="${go}"><h2>${t(h)}</h2><b>${v}</b><small>${s}</small></button>`;
    return `<main class="page"><div class="head">${burger()}<h1 style="margin-right:auto">${t("Home")}</h1>${small() ? seek() : `<div class="field" style="width:min(270px,40vw)">${ic("find")}<input id="hq" type="search" placeholder="${t("Search")}" aria-label="${t("Search")}"></div><button class="btn main" data-do="new">${ic("plus")}<span>${t("New")}</span></button>`}</div>${
      soon.length
        ? `<section class="sheet soon"><details><summary>${ic("bin")}<span class="grow">${t("Old notes to be erased soon")}: ${soon.length}</span>${ic("down")}</summary>${soon
            .slice(0, 50)
            .map(
              (n) =>
                `<button class="li" data-note="${n.id}"><span class="what cut">${esc(n.x.split("\n")[0])}</span><span class="meta"><small>${dd(dayOf(n.end))}</small></span></button>`,
            )
            .join("")}</details></section>`
        : ""
    }<div class="dash">
 ${stat("memories", "Memories", num(m.length), `${Object.keys(SP).length} ${t("folders")}`, "pale")}${stat("time", "This week", wk, `${wk >= pw ? "+" : "−"}${Math.abs(wk - pw)} ${t("on the last")}`)}${stat("flow", "Edited this month", ed, `${m.filter((n) => n.h.length).length} ${t("with history")}`)}${stat("copies", "Copies", `${K.length - off}/${K.length}`, !K.length ? t("None yet") : off ? `<i class="dot" style="--c:var(--amber)"></i><span class="cut">${esc(bad[0].a)}</span>` : t("Up to date"), "")}
 <section class="tile feed"><h2>${t("Activity")}</h2>${[...m]
   .sort((a, b) => b.at - a.at)
   .slice(0, 10)
   .map(
     (n) =>
       `<button class="ev" data-note="${n.id}">${av(n.by)}<span><p>${esc(n.x.split("\n")[0])}</p><small>${n.d === D0 ? t("today") : dd(n.d, { day: "numeric", month: "short" })}</small></span>${FILES.sign(n, 1)}</button>`,
   )
   .join("")}</section>
 <section class="tile net"><h2><span class="grow">${t("Graph")}</span><button class="ib" data-go="graph" aria-label="${t("Open graph")}">${ic("fit")}</button></h2><div class="in" id="net"></div></section>
 <section class="tile pace"><h2>${t("Folders")}</h2><div class="bars">${sp
   .slice(0, 8)
   .map(
     ([s, v]) =>
       `<button data-folder="${esc(s)}"><span class="cut">${esc(SP[s][0])}</span><em>${v}</em><i style="--c:${SP[s][2]};--w:${(v / mx) * 100}%"></i></button>`,
   )
   .join("")}</div></section>
 <section class="tile heat"><h2>${t("One year")}</h2><div class="yr">${[...Array(D0 - st + 1)]
   .map((_, i) => {
     const d = st + i,
       v = day.get(d) || 0;
     return `<button data-day="${d}" style="--v:${v ? (0.16 + 0.84 * Math.min(1, v / Math.min(top, 11))).toFixed(2) : 0.05}" title="${dd(d)}: ${v}" aria-label="${dd(d)}: ${v}"></button>`;
   })
   .join("")}</div></section></div></main>`;
  },
  memories: () =>
    `<main><div class="head">${burger()}<h1 id="ttl"></h1><span class="n" id="n"></span>${S.at !== "memories" ? "" : `<div class="seg">${TABS.map(([k, i, l]) => `<button data-view="${k}" aria-pressed="${S.mode === k}" title="${t(l)}" aria-label="${t(l)}">${ic(i)}<span>${t(l)}</span></button>`).join("")}</div>`}${small() ? '<span class="tools" id="fl"></span>' + seek() : `<button class="ib" data-do="past" title="${t("Vault history")}" aria-label="${t("Vault history")}">${ic("hist")}</button><button class="btn main" data-do="new">${ic("plus")}<span>${t("New")}</span></button>`}</div><div id="bar"></div><div id="past"></div><div id="stage"><div id="view"></div></div></main>`,
  llms() {
    const m = all(),
      T = 30;
    return `<main class="page"><div class="head">${burger()}<h1>LLMs</h1><span class="n">${A.length}</span><button class="btn main" data-do="connect">${ic("plus")}<span>${t("Connect")}</span></button></div>${
      A.length
        ? `<section class="sheet">${A.map((a, i) => {
            const b = Array(T / 2).fill(0),
              mine = m.filter((n) => n.by === a.n),
              last = Math.max(0, ...mine.map((n) => n.at));
            for (const n of mine) if (n.d > D0 - T) b[T / 2 - 1 - ((D0 - n.d) >> 1)]++;
            const mx = Math.max(1, ...b);
            return `<div class="li"><div class="ico" style="background:${tint(a.n)}">${esc([...who(a.n)][0])}</div><div class="what"><h2>${esc(who(a.n))}</h2><small>${last ? ago(last) : t("Nothing saved")}</small></div><div class="spark" title="${t("Saved in 30 days")}">${b.map((v) => `<i style="height:${(v / mx) * 100}%"></i>`).join("")}</div><div class="meta">${S.allowed?.includes(a.n) ? `<span class="pill hot">${ic("vault")}${t("Private notes")}</span>` : ""}${[...a.sp].map(spill).join("")}<span class="pill"><i class="dot" style="--c:${a.w ? "var(--lime)" : "var(--amber)"}"></i>${t(a.w ? "Reads and writes" : "Read only")}</span></div><button class="ib" data-ai="${i}" title="${t("Adjust")}" aria-label="${t("Adjust")} ${esc(who(a.n))}">${ic("cog")}</button></div>`;
          }).join("")}</section>`
        : `<p class="mute">${t("None connected")}</p>`
    }</main>`;
  },
  copies: () =>
    `<main class="page"><div class="head">${burger()}<h1>${t("Copies")}</h1><span class="n">${K.length}</span>${K.length ? `<button class="btn" data-do="sync">${t("Update")}</button>` : ""}<button class="btn main" data-do="place">${ic("plus")}<span>${t("Add")}</span></button></div>${K.length ? `<section class="sheet">${K.map((k, i) => `<div class="li"><div class="ico">${ic(k.i)}</div><div class="what"><h2>${t(k.n)}</h2><small style="overflow-wrap:anywhere">${esc(k.a)}</small></div><div class="meta">${k.error ? `<span class="pill" style="height:auto;white-space:normal;border-radius:12px"><i class="dot" style="--c:var(--amber)"></i>${esc(k.error)}</span>` : `<span class="pill"><i class="dot" style="--c:${k.at ? "var(--lime)" : "#888"}"></i>${t(k.at ? "Up to date" : "Updating")}</span>${k.at ? `<span class="pill">${ago(k.at)}</span>` : ""}`}</div>${k.e ? `<button class="btn" data-every="${i}" aria-haspopup="listbox" aria-label="${t("How often")}: ${esc(label("every", k.e))}">${esc(label("every", k.e))}${ic("down", "v")}</button>` : ""}<button class="ib" data-off="${i}" title="${t("Remove")}" aria-label="${t("Remove")}">${ic("bin")}</button></div>`).join("")}</section>` : `<p class="mute">${t("No copies. If this disk fails, the vault is lost.")}</p>`}</main>`,
  options() {
    const r = (a, c) => `<div class="li"><div class="what">${t(a)}</div>${c}</div>`,
      b = (a, x) => `<button class="btn" data-do="${a}">${t(x)}</button>`;
    return `<main class="page"><div class="head">${burger()}<h1>${t("Settings")}</h1></div><section class="sheet">${r("Lock when unused", sel("idle", "Lock when unused"))}${r("Longest time open", sel("max", "Longest time open"))}${r("Ask for the password in a window", sel("window", "Ask for the password in a window"))}${r("Password", b("pass", "Change"))}${r("Recovery key", b("key", "Create"))}${r("Vault code", S.code ? `<code>${esc(S.vcode)}</code><button class="ib" data-do="copycode" aria-label="${t("Copy")}">${ic("copy")}</button><button class="ib" data-do="code" aria-label="${t("Hide")}">${ic("x")}</button>` : `<button class="ib" data-do="code" aria-label="${t("Show")}">${ic("eye")}</button>`)}</section><section class="sheet">${r("Keep sessions for", sel("sessions", "Keep sessions for"))}${r("Old notes in the search", sel("aging", "Old notes in the search"))}${S.aging === "off" ? "" : r("Old after", sel("old", "Old after"))}${r("Erase notes not used for", sel("erase", "Erase notes not used for"))}${r("Search by meaning, in any language", `<button class="sw" role="switch" aria-checked="${S.meaning === "on"}" data-do="meaning" aria-label="${t("Search by meaning, in any language")}"></button>`)}${r("Tell the profile to LLMs", `<button class="sw" role="switch" aria-checked="${S.profile === "on"}" data-do="profile" aria-label="${t("Tell the profile to LLMs")}"></button>`)}${r("Versions: days, weeks, months", sel("versions", "Versions"))}${r("Language", sel("language", "Language"))}</section><p class="mute" style="padding:16px 4px;font-size:13.5px">Personal AI OS ${esc(S.version)}</p></main>`;
  },
};
function bar() {
  const B = $("#bar");
  if (!B) return;
  if (S.at === "flow") subject();
  const on = Object.keys(KEY).some((k) => F[k].size) || F.a;
  const k0 = Object.keys(KEY).reduce((s, k) => s + F[k].size, 0) + (F.a ? 1 : 0);
  const html = small()
    ? (S.at === "flow"
        ? `<button class="btn on" data-sel="subject">${ic("flow")}${esc(S.subject ?? t("Tag"))}</button>`
        : "") +
      `<button class="ib ${k0 ? "on" : ""}" data-do="filters" aria-label="${t("Filters")}">${ic("filter")}${k0 || ""}</button>`
    : (S.at === "flow"
        ? `<button class="btn on" data-sel="subject">${ic("flow")}${esc(S.subject ?? t("Tag"))}${ic("down", "v")}</button>`
        : "") +
      Object.entries(FL)
        .filter(([k]) => !(k === "acc" && !S.priv))
        .map(([k, [l, i]]) => {
          const v = [...F[k]];
          return `<button class="btn ${v.length ? "on" : ""}" data-filter="${k}" aria-haspopup="listbox">${ic(i)}${v.length ? esc(NAME[k](v[0])) + (v.length > 1 ? ` +${v.length - 1}` : "") : t(l)}${ic("down", "v")}</button>`;
        })
        .join("") +
      `<button class="btn ${F.a ? "on" : ""}" data-do="date">${ic("cal")}${span(F) || t("Date")}${ic("down", "v")}</button>${on ? `<button class="ib" data-do="clear" title="${t("Clear filters")}" aria-label="${t("Clear filters")}">${ic("x")}</button>` : ""}<button class="btn" data-sel="sort" ${S.view === "list" || S.view === "board" ? "" : 'hidden style="display:none"'}>${ic("sort")}${label("sort", S.sort)}</button>`;
  if (!$("#q"))
    B.innerHTML = `<div class="field">${ic("find")}<input id="q" type="search" placeholder="${t("Search")}" aria-label="${t("Search")}" value="${esc(S.q)}"></div>${small() ? `<button class="ib" data-do="unfind" aria-label="${t("Close search")}">${ic("x")}</button>` : '<div id="fl" style="display:contents"></div>'}`;
  $("#app").classList.toggle("finding", small() && !!(S.finding || S.q));
  $("#fl").innerHTML = html;
  $("#past").innerHTML = S.day
    ? `${ic("hist")}<span class="grow">${dd(S.day, { day: "numeric", month: "long", year: "numeric" })}</span><button class="btn" data-do="today">${t("Today")}</button>`
    : "";
}
/* The subject of the flow: the tag with most links, at first. */
function subject() {
  const u = used();
  if (S.subject in u) return;
  const linked = {};
  for (const n of all()) if (n.from) for (const g of n.g) linked[g] = (linked[g] || 0) + 50;
  S.subject = Object.keys(u).sort((a, b) => u[b] + (linked[b] || 0) - u[a] - (linked[a] || 0))[0] ?? null;
}
function view() {
  const el = $("#view");
  if (!el) return;
  V?.end?.();
  V = null;
  S.view = S.at === "memories" ? S.mode : S.at;
  let L = found();
  if (S.at === "flow") {
    subject();
    L = L.filter((n) => n.g.includes(S.subject));
  }
  $("#n").textContent = L.length.toLocaleString(loc());
  el.innerHTML = "";
  if (!L.length) {
    el.innerHTML = N.length
      ? `<div class="none">${t("Nothing found")}<button class="btn" data-do="clear">${t("Clear filters")}</button></div>`
      : `<div class="none">${t("No memories")}<button class="btn main" data-do="new">${ic("plus")}${t("New")}</button></div>`;
    return;
  }
  V = VIEWS[S.view](el, L);
}
function title() {
  const el = $("#ttl");
  if (!el) return;
  const n = t(NAV.find((n) => n[0] === S.at)[2]),
    p = S.at === "memories" && S.path ? split(S.path).filter(Boolean) : [];
  if (!p.length) {
    el.textContent = n;
    return;
  }
  el.innerHTML =
    (small() ? "" : `<button data-path="">${n}</button><i>/</i>`) +
    (p[1]
      ? `<button data-path="${esc(p[0])}">${esc(t(SP[p[0]]))}</button><i>/</i>${esc(NAME.s(S.path))}`
      : `${esc(t(SP[p[0]]))}`);
  if (small())
    el.insertAdjacentHTML(
      "afterbegin",
      `<button data-path="${p[1] ? p[0] : ""}" aria-label="${t("Back")}" style="padding-right:10px;vertical-align:-3px">${ic("left")}</button>`,
    );
}
const ROOMS = ["memories", "graph", "time", "flow"];
function refresh() {
  if (ROOMS.includes(S.at) && $("#stage")) {
    S.view = S.at === "memories" ? S.mode : S.at;
    title();
    bar();
    view();
    side();
  } else draw();
}
const NAV = [
  ["home", "dash", "Home"],
  ["wiki", "book", "Wiki"],
  ["graph", "graph", "Graph"],
  ["memories", "note", "Memories"],
  ["time", "time", "Timeline"],
  ["flow", "flow", "Flow"],
  ["llms", "ai", "LLMs"],
  ["secrets", "key", "Secrets"],
  ["skills", "star", "Skills"],
  ["copies", "copy", "Copies"],
  ["options", "cog", "Settings"],
];
/* Before the vault is open. */
function door() {
  if (!S.ready && !S.gone) return '<div id="lock"></div>';
  const f = (id, l) =>
      `<div class="field"><input id="${id}" type="password" autocomplete="off" placeholder="${t(l)}" aria-label="${t(l)}">`,
    enterb = `<button class="ib on" aria-label="${t("Open")}">${ic("go")}</button></div>`,
    w = (h, x) => `<div id="lock"><div class="safe"><h1>${h}</h1>${x}</div></div>`;
  if (S.gone)
    return w(
      "Personal AI OS",
      `<div class="code"><code class="grow">paios ui</code><button class="ib" data-do="again" aria-label="${t("Copy")}">${ic("copy")}</button></div><p class="mute">${t("Run it again in the terminal.")}</p>`,
    );
  if (!S.vault)
    return w(
      t("Create a vault"),
      `<form id="f-new" style="display:grid;gap:10px">${f("np", "Password, 8 characters or more")}</div>${f("nq", "Repeat")}${enterb}</form><div class="links"><button data-do="bringvault">${t("Bring a copy")}</button></div>`,
    );
  return w(
    "Personal AI OS",
    `${S.warning ? `<p class="pill hot" style="height:auto;white-space:pre-wrap;border-radius:12px;padding:10px 13px">${esc(S.warning)}</p>` : ""}<form id="f-open">${f("pw", "Password")}${enterb}</form><div class="links"><button data-do="recover">${t("Forgot password")}</button></div>`,
  );
}
function draw() {
  shut();
  V?.end?.();
  V = null;
  document.documentElement.lang = loc();
  document.body.classList.toggle("open", S.open);
  const nb = (at, i, l, k = "") =>
      `<button class="nb ${k}" ${at} data-tip="${t(l)}" aria-label="${t(l)}">${ic(i)}<span>${t(l)}</span></button>`,
    go = ([a, i, x], k = "") =>
      nb(
        `data-go="${a}" ${S.at === a ? 'aria-current="page"' : ""}`,
        i,
        small() && a === "time" ? "Time" : x,
        k + (S.at === a ? " on" : ""),
      );
  $("#root").innerHTML = S.open
    ? `<div id="app" data-at="${S.at}" class="${S.slim ? "slim" : ""}"><nav><div class="row brand"><b>Personal AI OS</b><button class="ib" id="slim" data-do="slim" aria-label="Menu">${ic("panel")}</button></div>${NAV.slice(0, 4).map((n) => go(n)).join("")}${NAV.slice(4, 6).map((n) => go(n, "lg")).join("")}<hr>${NAV.slice(
        6,
      )
        .map((n) => go(n, "lg"))
        .join(
          "",
        )}<button class="nb more ${["time", "flow", "llms", "secrets", "skills", "copies", "options"].includes(S.at) ? "on" : ""}" data-do="more">${ic("more")}<span>${t("More")}</span></button><div class="gap"></div>${S.hidden || S.priv ? nb(`data-do="priv" aria-pressed="${S.priv}"`, "eye", S.priv ? "Hide private" : "Show private", "lg " + (S.priv ? "lit" : "")) : ""}${nb('data-do="lock"', "vault", "Lock", "lg")}</nav>${PAGE[ROOMS.includes(S.at) ? "memories" : S.at]()}</div>`
    : door();
  if (S.open) {
    if (ROOMS.includes(S.at)) refresh();
    else if (S.at === "wiki") {
      side();
      WIKI.ready();
    } else if (S.at === "home") {
      V = VIEWS.graph($("#net"), all());
      const y = $(".tile.heat");
      y.scrollLeft = y.scrollWidth;
    }
  }
}
const cur = () => N.find((n) => n.id === S.sel);
async function enter() {
  await load();
  await look();
  await state();
  S.open = true;
  S.at = "home";
  draw();
}
const open = (password) =>
  go(async () => {
    document.body.classList.add("opening");
    try {
      await api("unlock", { password });
      await enter();
    } finally {
      document.body.classList.remove("opening");
    }
  });
const clear = () => {
  for (const k in KEY) F[k].clear();
  F.a = F.b = null;
  S.q = "";
  if ($("#q")) $("#q").value = "";
  refresh();
};
const DO = {
  find() {
    if (S.at === "home") {
      S.at = "memories";
      S.path = "";
      S.sel = null;
      S.home = true;
    }
    S.finding = true;
    if ($("#q")) $("#app").classList.add("finding");
    else draw();
    $("#q").focus();
  },
  unfind() {
    S.finding = false;
    const back = S.home;
    S.home = false;
    S.q = "";
    clearTimeout(wait);
    if (back) S.at = "home";
    draw();
  },
  more(b) {
    const L = [
        ["new", "plus", "New memory"],
        ...NAV.slice(4),
        ["past", "hist", "History"],
        ...(S.hidden || S.priv ? [["priv", "eye", S.priv ? "Hide private" : "Show private"]] : []),
        ["lock", "vault", "Lock"],
      ],
      el = pop(
        b,
        `<div class="opts">${L.map(([a, i, x]) => `<button data-a="${a}">${ic(i)}${t(x)}</button>`).join("")}</div>`,
      );
    if (el)
      el.onclick = (e) => {
        const a = e.target.closest("button")?.dataset.a;
        if (!a) return;
        shut();
        if (DO[a]) DO[a](b);
        else {
          S.at = a;
          S.finding = false;
          S.home = false;
          S.q = "";
          S.sel = null;
          draw();
        }
      };
  },
  filters(b) {
    const el = pop(
      b,
      `<div class="fs"></div><div class="end"><button class="btn" data-x>${t("Clear")}</button><button class="btn main" data-ok></button></div>`,
    );
    if (!el) return;
    const cnt = () => ($("[data-ok]", el).textContent = `${t("View")} ${$("#n").textContent}`);
    const paint = () => {
      const fs = $(".fs", el);
      fs.innerHTML = "";
      const sec = (l, f) => {
        const d = document.createElement("section");
        d.innerHTML = `<h2>${t(l)}</h2><div></div>`;
        fs.append(d);
        f(d.lastChild);
      };
      const up = () => {
        refresh();
        cnt();
      };
      for (const k of ["s", "g", "by", "acc"]) {
        if (k === "acc" && !S.priv) continue;
        const c = {};
        for (const n of all()) if (pass(n, k)) for (const v of KEY[k](n)) c[v] = (c[v] || 0) + 1;
        for (const v of F[k]) c[v] ??= 0;
        sec(FL[k][0], (d) =>
          cloud(d, {
            opts: Object.keys(c)
              .filter((v) => k !== "s" || !v.includes("/"))
              .map((v) => ({ v, l: NAME[k](v), n: c[v], c: k === "s" ? SP[v][2] : null })),
            sel: F[k],
            pick: up,
          }),
        );
      }
      sec("Date", (d) => {
        const P = [
          ["Today", 0],
          ["7 days", 6],
          ["30 days", 29],
          ["12 months", 364],
        ];
        const p = () =>
          (d.innerHTML = `<div class="cloud">${P.map(([l, n]) => `<button class="pill" data-n="${n}" aria-pressed="${F.a === D0 - n && F.b === D0}">${t(l)}</button>`).join("")}<button class="pill" data-cal aria-pressed="${!!F.a && !P.some((x) => F.a === D0 - x[1] && F.b === D0)}">${ic("cal")}${span(F) || t("Pick")}</button></div><div class="m"></div>`);
        p();
        d.onclick = (e) => {
          const b = e.target.closest("[data-n],[data-cal]");
          if (!b) return;
          if (b.dataset.n != null) {
            const on = b.getAttribute("aria-pressed") === "true";
            F.a = on ? null : D0 - b.dataset.n;
            F.b = on ? null : D0;
            p();
            up();
          } else
            month($(".m", d), F, () => {
              p();
              up();
            });
        };
      });
      if (S.at === "memories")
        sec("Order", (d) => {
          const s = new Set([S.sort]);
          cloud(d, {
            opts: SETS.sort.map((v) => ({ v, l: t(SORT[v]) })),
            sel: s,
            pick(v) {
              S.sort = v;
              s.clear();
              s.add(v);
              $$("button", d).forEach((x) => x.setAttribute("aria-pressed", x.dataset.v === v));
              up();
            },
          });
        });
      cnt();
    };
    paint();
    el.addEventListener("click", (e) => {
      if (e.target.closest("[data-ok]")) shut();
      else if (e.target.closest("[data-x]")) {
        for (const k in KEY) F[k].clear();
        F.a = F.b = null;
        refresh();
        paint();
      }
    });
  },
  slim() {
    S.slim = !S.slim;
    draw();
  },
  folder() {
    let i = "star",
      c = "#9a7bff";
    const IC = [
        "star",
        "house",
        "bag",
        "heart",
        "plane",
        "coin",
        "book",
        "pot",
        "bulb",
        "music",
        "cam",
        "code",
        "game",
        "gift",
        "leaf",
        "moon",
      ],
      HU = ["#ff7138", "#ffae35", "#d9e04a", "#3ddc5a", "#35d6c5", "#3db4ff", "#9a7bff", "#ee4aa8"];
    const d = ask(
      "New folder",
      inp("fn", "Name") + `<div id="fp" style="display:grid;gap:16px"></div>`,
      "Create",
      () => {
        const n = $("#fn").value.trim();
        if (n)
          go(async () => {
            await api("folder", { name: S.at === "memories" && S.path ? S.path + "/" + n : n, icon: i, color: c });
            await reload();
          });
      },
    );
    const paint = () =>
      ($("#fp").innerHTML =
        `<div class="icons" style="--c:${c}">${IC.map((x) => `<button type="button" data-i="${x}" aria-label="${x}" aria-pressed="${x === i}">${ic(x)}</button>`).join("")}</div><div class="hues">${HU.map((x) => `<button type="button" data-c="${x}" aria-label="${x}" style="--c:${x}" aria-pressed="${x === c}"></button>`).join("")}</div>`);
    paint();
    $("#fp").onclick = (e) => {
      const b = e.target.closest("button");
      if (!b) return;
      i = b.dataset.i || i;
      c = b.dataset.c || c;
      paint();
    };
  },

  lock() {
    go(async () => {
      await api("lock");
      locked();
    });
  },
  profile: () =>
    go(async () => {
      await api("settings", { profile: S.profile === "on" ? "off" : "on" });
      await state();
      draw();
    }),
  meaning() {
    const set = (on, x) =>
      go(async () => {
        say(x, 6e5);
        await api("meaning", { on });
        await state();
        draw();
        say(on ? "Search by meaning is on" : "Search by meaning is off");
      });
    if (S.meaning === "on") return set(false, "Checking");
    ask(
      "Search by meaning",
      `<p class="mute">${t("Finds notes that say the same with other words, or in another language. It downloads a public model of 76 MB from huggingface.co and keeps it on this computer. Nothing of yours is sent.")}</p>`,
      "Download",
      () => set(true, "Downloading"),
    );
  },
  priv() {
    if (S.priv)
      return go(async () => {
        await api("hide");
        S.priv = false;
        F.acc.clear();
        await reload();
      });
    secret("Show private", "Show", async (password) => {
      await api("reveal", { password });
      S.priv = true;
      await reload();
    });
  },
  close() {
    S.sel = null;
    side();
    mark();
    V?.paint?.();
  },
  today() {
    S.day = null;
    go(reload);
  },
  clear,
  new: () => {
    if (S.day) {
      S.day = null;
      go(async () => {
        await reload();
        editor();
      });
    } else editor();
  },
  edit: () => editor(cur()),
  pin: () =>
    go(async () => {
      await api("mark", { id: S.sel, pinned: !cur().pin });
      await reload();
    }),
  fix() {
    const save = async (password) => {
      await api("mark", { id: S.sel, locked: !cur().fix, password });
      await reload();
    };
    cur().fix ? secret("Unlock note", "Open", save) : go(() => save());
  },
  again: () => clip("paios ui"),
  date(b) {
    dates(b, F, refresh);
  },
  versions(b) {
    const n = cur();
    go(async () => {
      const all = (await api("revisions", { id: n.id })).split("\n").map(JSON.parse),
        v = all
          .map((j, k) => ({
            k,
            by: j.by,
            d: dayOf(j.at),
            tag: j.files?.length ? FILES.count(j.files.length) : "",
            text:
              j.text ||
              Object.entries(j.data || {})
                .map((x) => x.join("="))
                .join(" ") ||
              named(j.files || []),
            diff() {
              return diff(n.x, this.text);
            },
          }))
          .slice(0, n.c ? undefined : -1)
          .reverse();
      if (b.isConnected)
        history(b, v, {
          by: 1,
          use(v) {
            go(async () => {
              await api("revert", { id: n.id, version: v.k + 1 });
              await reload("Restored");
            });
          },
        });
    });
  },
  past(b) {
    history(
      b,
      [D0, ...S.days.filter((d) => d < D0)].map((d) => ({ d, k: d, text: "" })),
      {
        now: 1,
        use(v) {
          S.day = v.d === D0 ? null : v.d;
          if (!ROOMS.includes(S.at)) S.at = "memories";
          go(async () => {
            try {
              await load();
            } catch (e) {
              S.day = null;
              throw e;
            }
            draw();
          });
        },
      },
    );
  },
  bring() {
    const n = cur();
    go(async () => {
      await api("revert", { id: n.id, at: new Date(S.day * 864e5).toISOString().slice(0, 10) });
      S.day = null;
      await reload("Restored");
    });
  },
  forget() {
    let all = false;
    const d = ask(
      "Forget this memory?",
      `<div class="row"><span class="grow">${t("Also erase from versions")}</span><button type="button" class="sw" role="switch" aria-checked="false" aria-label="${t("Also erase from versions")}"></button></div>`,
      "Forget",
      () =>
        go(async () => {
          await api("forget", { id: S.sel, everywhere: all });
          S.sel = null;
          await reload("Forgotten");
        }),
      1,
    );
    $(".sw", d).onclick = (e) => {
      all = !all;
      e.target.setAttribute("aria-checked", all);
    };
  },
  code() {
    S.code = !S.code;
    draw();
  },
  copycode() {
    clip(S.vcode);
  },
  sync() {
    say("Updating", 6e5);
    go(async () => {
      await api("sync");
      await look();
      await state();
      draw();
      say(K.some((k) => k.error) ? "Not all of them" : "Updated");
    });
  },
  connect() {
    const x = "paios connect";
    dlg(
      `<form method="dialog"><h1>${t("Paste into the AI")}</h1><div class="code"><code class="grow">${t("Connect to Personal AI OS:")} ${x}</code><button type="button" class="ib" id="cp" aria-label="${t("Copy")}">${ic("copy")}</button></div><div class="foot"><button class="btn">${t("Close")}</button></div></form>`,
    );
    $("#cp").onclick = () => clip(t("Connect to Personal AI OS:") + " " + x);
  },
  place: () =>
    whereto("New copy", "Add", "", async (place) => {
      say("Checking", 6e5);
      await api("copy", { place });
      await state();
      draw();
      say("Added");
      setTimeout(turn, 4000);
    }),
  pass() {
    ask(
      "Change password",
      inp("p1", "Current password", "password") + inp("p2", "New password", "password"),
      "Change",
      () => {
        const password = $("#p1").value,
          n = $("#p2").value;
        go(async () => {
          await api("password", { password, new: n });
          say("Password changed");
        });
      },
    );
  },
  key() {
    secret("New recovery key", "Create", async (password) => paper(await api("recovery", { password })));
  },
  recover() {
    ask("Forgot password", inp("rk", "Recovery key") + inp("p2", "New password", "password"), "Open", () => {
      const key = $("#rk").value,
        n = $("#p2").value;
      go(async () => {
        await api("recover", { key, new: n });
        await open(n);
      });
    });
  },
  bringvault: () =>
    whereto(
      "Bring a copy",
      "Bring",
      `<label class="asof"><span class="mute">${t("As it was on, if not the latest")}</span><div class="field"><input id="at" type="date"></div></label>`,
      async (place, at) => {
        say("Bringing", 6e5);
        const r = await api("bring", { place, at });
        await state();
        draw();
        say(r.code ? t("Vault code") + ": " + r.code : "The vault in the copy was altered", 15e3);
      },
    ),
};
/* Where a copy goes, or comes from. */
function whereto(title, ok, more, fn) {
  const ready = (name, field, put = (x) => x) =>
      ask(name, field + more, ok, () => {
        const a = $("#addr").value.trim(),
          at = $("#at")?.value || "";
        if (a) go(() => fn(put(a), at));
      }),
    pick = (d, f) => {
      $(".pick", d).onclick = (e) => {
        const b = e.target.closest("button");
        if (b) go(() => f(b.dataset.i));
      };
    },
    choose = (name, list, f) =>
      pick(
        ask(
          name,
          `<div class="pick">${list.map(([i, icon, l]) => `<button type="button" data-i="${esc(i)}">${ic(icon)}${esc(l)}</button>`).join("")}</div>`,
        ),
        f,
      ),
    site = (x) => `<a class="btn main" href="${x}" target="_blank" rel="noopener noreferrer">${t("Open the page")}</a>`,
    repo = (user) =>
      ready(
        user ? `GitHub: ${user}` : "GitHub",
        inp("addr", "Name of the private repository", "text", user ? "memory" : "https://"),
        (a) => (a.startsWith("git:") ? a : a.includes("/") ? "git:" + a : "github:" + a),
      ),
    github = async () => {
      say("Checking", 6e5);
      const g = await api("github");
      say("", 1);
      if (!g.git || !g.gh) {
        const x = g.git ? "https://cli.github.com" : "https://git-scm.com/downloads";
        ask(
          g.git ? "Install GitHub CLI" : "Install Git",
          `<p class="mute">${t("It keeps your account. Then come back here.")}</p>${site(x)}`,
        );
        return;
      }
      if (g.user) return repo(g.user);
      const s = await api("signin"),
        d = ask(
          "Sign in to GitHub",
          `<p class="mute">${t("Type this code on the page of GitHub:")}</p><div class="code"><code class="grow">${esc(s.code)}</code><button type="button" class="ib" id="cp" aria-label="${t("Copy")}">${ic("copy")}</button></div>${site(s.address)}`,
        ),
        box = $("form", d);
      $("#cp").onclick = () => clip(s.code);
      while (d.open && box.isConnected) {
        await new Promise((r) => setTimeout(r, 3000));
        if (!d.open || !box.isConnected) return;
        const user = (await api("github").catch(() => ({}))).user;
        if (user && d.open && box.isConnected) return repo(user);
      }
    },
    cloud = async () => {
      const list = await api("clouds");
      if (!list.length) {
        ask(
          "Cloud",
          `<p class="mute">${t("Install rclone and add your account with: rclone config")}</p>${site("https://rclone.org/downloads/")}`,
        );
        return;
      }
      choose(
        "Cloud",
        list.map((n) => [n, "cloud", n]),
        (n) => ready(n, inp("addr", "Address", "text", `rclone:${n}:memory`)),
      );
    };
  choose(
    title,
    [
      ["usb", "usb", t("Folder")],
      ["cloud", "cloud", t("Cloud")],
      ["repo", "repo", "GitHub"],
    ],
    (i) => ({ usb: () => ready("Folder", inp("addr", "Address")), cloud, repo: github })[i](),
  );
}
/* What must be written down. Shown once. */
function paper({ key, code }, then) {
  const row = (l, x, id) =>
    `<div><p class="mute" style="margin-bottom:6px">${t(l)}</p><div class="code"><code class="grow">${esc(x)}</code><button type="button" class="ib" data-c="${id}" aria-label="${t("Copy")}">${ic("copy")}</button></div></div>`;
  const d = dlg(
    `<form method="dialog"><h1>${t("Write this on paper")}</h1>${row("Recovery key", key, "k")}${row("Vault code", code, "c")}<p class="mute">${t("Without the key, a forgotten password means losing the vault.")}</p><div class="foot"><button class="btn main">${t("I kept it")}</button></div></form>`,
  );
  d.onclick = (e) => {
    const b = e.target.closest("[data-c]");
    if (b) clip(b.dataset.c === "k" ? key : code);
  };
  d.oncancel = (e) => e.preventDefault();
  d.onclose = () => {
    d.oncancel = null;
    d.innerHTML = "";
    then?.();
  };
}
let eat = 0;
document.addEventListener(
  "click",
  (e) => {
    if (eat && performance.now() - eat < 600) {
      e.stopPropagation();
      e.preventDefault();
    }
    eat = 0;
  },
  true,
);
document.addEventListener(
  "pointerdown",
  (e) => {
    eat = 0;
    if (!P0 || e.target.closest(".pop") || P0.from.contains(e.target)) return;
    const sub = P0.sub?.el.isConnected;
    if (sub) P0.sub.back();
    if (small()) eat = performance.now();
    if (!sub || !small()) shut();
  },
  true,
);
document.addEventListener("click", (e) => {
  const b = e.target.closest("button");
  if (!b || b.closest(".pop") || b.closest("dialog")) return;
  const d = b.dataset;
  if (S.at === "wiki" && (d.folder || d.tag)) return WIKI.subject(d.folder ? "f" : "t", d.folder || d.tag);
  if (d.folder) {
    S.path = d.folder;
    S.sel = null;
    if (S.at === "memories") {
      S.q = "";
      if ($("#q")) $("#q").value = "";
      refresh();
    } else {
      S.at = "memories";
      S.mode = "list";
      draw();
    }
    return;
  }
  if (d.tagf) {
    F.g.clear();
    F.g.add(d.tagf);
    S.at = "memories";
    S.path = "";
    S.sel = null;
    draw();
    return;
  }
  if (d.day) {
    F.a = F.b = +d.day;
    S.at = "memories";
    S.path = "";
    draw();
    return;
  }

  if (d.do) DO[d.do](b);
  else if (d.go) {
    if (d.go === "memories") S.path = "";
    if (small()) {
      S.q = "";
      S.finding = S.home = false;
    }
    S.at = d.go;
    S.sel = null;
    S.code = false;
    draw();
  } else if (d.view) {
    S.view = S.mode = d.view;
    $$("[data-view]").forEach((x) => x.setAttribute("aria-pressed", x === b));
    bar();
    view();
  } else if (d.note || d.open) pick(d.note || d.open);
  else if (d.tag) {
    if (S.view === "graph" && V?.hold) V.hold(d.tag);
    else {
      F.g.clear();
      F.g.add(d.tag);
      refresh();
    }
  } else if (d.path != null) {
    S.path = d.path;
    S.sel = null;
    refresh();
  } else if (d.filter) {
    const k = d.filter,
      c = {};
    for (const n of all()) if (pass(n, k)) for (const v of KEY[k](n)) c[v] = (c[v] || 0) + 1;
    for (const v of F[k]) c[v] ??= 0;
    if (k === "g") {
      tagmenu(
        b,
        Object.keys(c).map((v) => ({ v, l: NAME.g(v), n: c[v] })),
        {
          sel: F.g,
          pick() {
            refresh();
            P0.from = $("[data-filter=g]");
          },
        },
      );
      return;
    }
    menu(
      b,
      Object.keys(c)
        .map((v) => ({ v, l: NAME[k](v), n: c[v], c: k === "s" ? SP[v.split("/")[0]][2] : null }))
        .sort((x, y) => y.n - x.n),
      {
        sel: F[k],
        multi: 1,
        pick() {
          refresh();
          P0.from = $(`[data-filter=${k}]`);
          place();
        },
        clear: F[k].size
          ? () => {
              F[k].clear();
              refresh();
            }
          : null,
      },
    );
  } else if (d.sel) {
    const k = d.sel;
    if (k === "subject") {
      const u = used();
      menu(
        b,
        Object.keys(u)
          .sort((x, y) => u[y] - u[x])
          .map((v) => ({ v, l: v, n: u[v] })),
        {
          sel: new Set([S.subject]),
          pick(v) {
            S.subject = v;
            refresh();
          },
        },
      );
      return;
    }
    menu(
      b,
      [...new Set([...SETS[k], S[k]])].map((v) => ({ v, l: label(k, v) })),
      {
        sel: new Set([S[k]]),
        pick(v) {
          if (k === "sort") {
            S.sort = v;
            refresh();
            return;
          }
          if (k === "erase") {
            const days = (x) => parseInt(x) || Infinity,
              save = async (password) => {
                await api("choose", { value: v, password });
                await reload();
              };
            return days(v) < days(S.erase) ? secret("Erase old notes", "Save", save) : go(() => save());
          }
          go(async () => {
            await api("settings", { [k]: v });
            await state();
            draw();
            if (k === "idle" || k === "max") say("From the next time it opens");
          });
        },
      },
    );
  } else if (d.every) {
    const k = K[+d.every];
    menu(
      b,
      [...new Set([...SETS.every, k.e])].map((v) => ({ v, l: label("every", v) })),
      {
        sel: new Set([k.e]),
        pick: (time) =>
          go(async () => {
            await api("every", { place: k.a, time });
            await state();
            draw();
          }),
      },
    );
  } else if (d.off)
    ask(
      "Stop updating this copy?",
      "",
      "Remove",
      () =>
        go(async () => {
          await api("uncopy", { place: K[+d.off].a });
          await state();
          draw();
        }),
      1,
    );
  else if (d.ai) ai(A[d.ai]);
});
function ai(a) {
  const q = { w: a.w, r: false, sp: new Set(a.sp) },
    on = S.allowed?.includes(a.n),
    sw = (k, l) =>
      `<div class="row" style="min-height:36px"><span class="grow">${t(l)}</span><button type="button" class="sw" role="switch" data-k="${k}" aria-checked="${q[k]}" aria-label="${t(l)}"></button></div>`,
    names = () => (q.sp.size ? [...q.sp].join(", ") : t("All"));
  /* More than it had takes the password. */
  const more = () => q.r || (q.w && !a.w) || (a.sp.size && (!q.sp.size || [...q.sp].some((s) => !a.sp.has(s)))),
    save = async (password) => {
      await api("ai", { name: a.n, write: q.w, spaces: q.sp.size ? [...q.sp] : null, password });
      if (q.r) await api("allow", { name: a.n, seconds: 600, password });
      await look();
      await state();
      draw();
    };
  const D = ask(
    esc(who(a.n)),
    sw("w", "Can write") +
      (on ? "" : sw("r", "Private for 10 min")) +
      `<div class="row"><span class="grow">${t("Folders")}</span><button type="button" class="btn" id="aisp" style="max-width:220px"><span class="cut">${esc(names())}</span>${ic("down", "v")}</button></div><button type="button" class="act" id="aioff" style="color:#ff8984">${ic("x")}${t("Disconnect")}</button>`,
    "Save",
    () => (more() ? secret(esc(who(a.n)), "Save", save) : go(save)),
  );
  $$(".sw", D).forEach((x) => (x.onclick = () => x.setAttribute("aria-checked", (q[x.dataset.k] = !q[x.dataset.k]))));
  $("#aisp").onclick = () =>
    menu(
      $("#aisp"),
      paths()
        .filter((p) => p !== GENERAL)
        .map((v) => ({ v, l: v, c: color(v) })),
      {
        sel: q.sp,
        multi: 1,
        pick() {
          $("#aisp .cut").textContent = names();
        },
      },
    );
  $("#aioff").onclick = () => {
    D.close();
    go(async () => {
      await api("disconnect", { name: a.n });
      await state();
      draw();
    });
  };
}
document.addEventListener("submit", (e) => {
  if (e.target.id === "f-open") {
    e.preventDefault();
    const p = $("#pw").value;
    $("#pw").value = "";
    if (p) open(p);
  } else if (e.target.id === "f-new") {
    e.preventDefault();
    const a = $("#np").value;
    if (a !== $("#nq").value) {
      say("The passwords are different");
      return;
    }
    go(async () => {
      const r = await api("create", { password: a });
      S.vault = true;
      paper(r, () => open(a));
    });
  }
});
document.addEventListener("dragstart", (e) => {
  const b = e.target.closest?.("[data-note]");
  if (b) {
    e.dataTransfer.setData("text/plain", b.dataset.note);
    e.dataTransfer.effectAllowed = "move";
  }
});
document.addEventListener("dragover", (e) => {
  $$(".over").forEach((x) => x.classList.remove("over"));
  const f = e.target.closest?.(".fo[data-folder],[data-drop]");
  if (f) {
    e.preventDefault();
    f.classList.add("over");
  }
});
document.addEventListener("drop", (e) => {
  const f = e.target.closest?.(".fo[data-folder],[data-drop]");
  if (!f) return;
  e.preventDefault();
  f.classList.remove("over");
  const to = f.dataset.folder || f.dataset.drop;
  move(
    N.find((n) => n.id === e.dataTransfer.getData("text/plain")),
    to === GENERAL ? "" : to,
  );
});
let wait;
document.addEventListener("keydown", (e) => {
  if (e.target.id === "hq" && e.key === "Enter") {
    S.q = e.target.value;
    S.at = "memories";
    draw();
  }
});
document.addEventListener("input", (e) => {
  if (e.target.id === "q") {
    S.q = e.target.value;
    clearTimeout(wait);
    wait = setTimeout(view, S.view === "graph" ? 220 : 60);
  }
});
document.addEventListener("keydown", (e) => {
  if (e.key === "Escape") {
    if (P0) {
      e.preventDefault();
      if (P0.sub?.el.isConnected) P0.sub.back();
      else {
        const f = P0.from;
        shut();
        f.isConnected && f.focus();
      }
    } else if (S.sel && !$("dialog[open]")) DO.close();
  } else if (e.key === "/" && !/INPUT|TEXTAREA/.test(document.activeElement.tagName) && $("#q")) {
    e.preventDefault();
    $("#q").focus();
  } else if ((e.key === "ArrowDown" || e.key === "ArrowUp") && P0) {
    const o = $$(".opts button", P0.sub?.el.isConnected ? P0.sub.el : P0.el),
      i = o.indexOf(document.activeElement);
    if (o.length) {
      e.preventDefault();
      o[(i + (e.key === "ArrowDown" ? 1 : -1) + o.length) % o.length].focus();
    }
  }
});
$("#dlg").addEventListener("cancel", (e) => {
  if (P0) e.preventDefault();
});
let wide = small();
addEventListener("resize", () => {
  place();
  if (wide !== small()) {
    wide = small();
    draw();
  }
});
const vv = window.visualViewport,
  vh = () => document.documentElement.style.setProperty("--vh", vv.height + "px");
if (vv) {
  vv.addEventListener("resize", vh);
  vh();
}
/* The address brings a ticket, good for one use. */
(async () => {
  const ticket = location.hash.slice(1);
  if (ticket) {
    window.history.replaceState(null, "", "/");
    try {
      const r = await fetch("/ask", {
        method: "POST",
        headers: { "content-type": "application/json" },
        body: JSON.stringify({ op: "enter", ticket }),
      });
      if (r.ok) {
        KEYS = (await r.json()).ok;
        sessionStorage.setItem("key", KEYS);
      }
    } catch {}
  }
  draw();
  try {
    if (await state()) await enter();
    else {
      draw();
      $("#pw,#np")?.focus();
    }
  } catch {}
  asking = setTimeout(turn, 15e3);
})();
