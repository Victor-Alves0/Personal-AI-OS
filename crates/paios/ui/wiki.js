// The notes as an encyclopedia. Each folder and each tag is an article, put
// together here from the notes it has. Nothing is written in the vault, no AI
// is asked, and no rule depends on a language.
const PARTS = 8, // sections of an article, before "Other notes"
  SHOWN = 12, // notes in each section
  WALL = 24, // pictures of a gallery, and files of a list, at each time
  LONG = 700, // characters of a note, before "Read more"
  // Scripts that do not put spaces between words.
  DENSE = /[\p{sc=Han}\p{sc=Hiragana}\p{sc=Katakana}\p{sc=Thai}\p{sc=Lao}\p{sc=Khmer}\p{sc=Myanmar}]/u;

export function wiki(ui) {
  const { FILES, $, $$, S, F, esc, t, ic, all, full, color, icon, who, dd, fold, loc, editor, draw, pick, GENERAL } = ui;
  let here = { k: "main" },
    past = [],
    light = false,
    W = null,
    jump = false;

  const key = (s) => s.normalize("NFC").toLowerCase(),
    capital = (s) => {
      const [a = "", ...rest] = s;
      return a.toLocaleUpperCase(loc()) + rest.join("");
    },
    num = (v) => v.toLocaleString(loc()),
    count = (v) => `${num(v)} ${t(v === 1 ? "note" : "notes")}`,
    many = (v) => `${num(v)} ${t(v === 1 ? "article" : "articles")}`,
    first = (n) => n.x.split("\n").find((l) => l.trim()) || "",
    short = (s, max = 180) => ([...s].length > max ? [...s].slice(0, max).join("").trimEnd() + "…" : s),
    quiet = (a) => a.path === "sessions" || a.path === "profile",
    link = (a, text = a.title) => `<a href="#" data-wk="open" data-v="${esc(a.id)}">${esc(text)}</a>`,
    act = (op, text, v = "") => `<a href="#" data-wk="${op}" data-v="${esc(v)}">${text}</a>`;

  /* Pictures and documents */
  const at = (n, f) => `${esc(n.id)}/${f.n}`,
    pics = (n) => n.files.filter((f) => FILES.picture(f) && f.here),
    others = (n) => n.files.filter((f) => !FILES.picture(f) || !f.here),
    // What the note says of it. If it says nothing, the name without its end.
    legend = (n, f, max = 110) => (n.bare ? FILES.shown(f.name).replace(/(?<=.)\.[^.\s]{1,5}$/, "") : short(first(n), max)),
    shot = (n, f, k = "") =>
      `<a href="#" class="shot ${k}" data-file="${at(n, f)}" aria-label="${esc(`${t("Picture")}: ${FILES.shown(f.name)}`)}">${FILES.face(n, f, "m", "whole")}</a>`,
    figure = (n, f, k = "thumb", more = "") => `<figure class="${k}">${shot(n, f)}<figcaption dir="auto">${more}${esc(legend(n, f))}</figcaption></figure>`,
    doc = (n, f) =>
      `<span class="file">${FILES.face(n, f)}<a href="#" data-file="${at(n, f)}" dir="auto">${esc(FILES.shown(f.name))}</a> <span class="sub">(${FILES.about(f)}${f.here ? "" : `, ${t("Not on this computer")}`})</span></span>`,
    wall = (l) => l.map(([n, f]) => `<li>${figure(n, f, "", outside(n) ? `<span class="sub">[${t("outside content")}]</span> ` : "")}</li>`).join(""),
    papers = (l) => l.map(([n, f]) => `<li>${doc(n, f)}${n.bare ? "" : ` <span class="sub" dir="auto">${esc(short(first(n), 90))}</span>`}</li>`).join("");
  let rest = {};
  // Some at first, and the others when asked.
  const some = (k, l, draw) => {
    rest[k] = [l.slice(WALL), draw];
    return draw(l.slice(0, WALL)) + (l.length > WALL ? `<li class="all">${act("rest", `${t("Show more")}: ${num(l.length - WALL)}`, k)}</li>` : "");
  };

  /* Articles */
  function build() {
    const arts = new Map(),
      names = new Map(),
      of = new Map(),
      notes = all();
    const folder = (p) => {
      if (!arts.has("f:" + p)) {
        const i = p.lastIndexOf("/"),
          up = i < 0 ? null : folder(p.slice(0, i)),
          a = { id: "f:" + p, path: p, up, kids: [], tags: new Set(), notes: new Set() };
        a.name = p === GENERAL ? t("General") : p.slice(i + 1);
        a.title = capital(a.name);
        up?.kids.push(a);
        arts.set(a.id, a);
      }
      return arts.get("f:" + p);
    };
    const put = (a, n) => {
      a.notes.add(n);
      if (!of.has(n.id)) of.set(n.id, new Set());
      of.get(n.id).add(a);
    };
    for (const n of notes) for (let a = folder(full(n) || GENERAL); a; a = a.up) put(a, n);
    for (const a of arts.values()) {
      const k = key(a.name);
      names.set(k, [...(names.get(k) || []), a]);
    }
    // Two folders of the same name say where each one is.
    for (const same of names.values())
      if (same.length > 1) for (const a of same) if (a.up) a.title += ` (${a.up.title})`;
    // A tag with the name of a folder is the same subject.
    for (const n of notes)
      for (const g of n.g) {
        const k = key(g),
          same = names.get(k);
        let a = same?.length === 1 ? same[0] : arts.get("t:" + k);
        if (!a) {
          a = { id: "t:" + k, up: null, kids: [], tags: new Set(), notes: new Set(), name: g, title: capital(g) };
          arts.set(a.id, a);
          if (!same) names.set(k, [a]);
        }
        a.tags.add(g);
        put(a, n);
      }
    // The names to turn into links, the longest first.
    const words = [...names]
        .filter(([k, v]) => v.length === 1 && !quiet(v[0]) && v[0].path !== GENERAL)
        .filter(([k]) => [...k].length >= (DENSE.test(k) ? 2 : 3))
        .sort((a, b) => b[0].length - a[0].length)
        .slice(0, 3000),
      safe = (s) => s.replace(/[\\^$.*+?()[\]{}|/-]/g, "\\$&"),
      whole = words.map(([k]) =>
        DENSE.test(k) ? safe(k) : `(?<![\\p{L}\\p{M}\\p{N}])${safe(k)}(?![\\p{L}\\p{M}\\p{N}])`,
      );
    const list = [...arts.values()].sort((a, b) => a.title.localeCompare(b.title, loc()));
    const led = new Map();
    for (const n of notes) for (const id of n.from || []) led.set(id, (led.get(id) || 0) + 1);
    return { arts, list, names, of, notes, led, find: whole.length ? new RegExp(whole.join("|"), "giu") : null };
  }

  /* The text of a note */
  function words(text, a, seen) {
    const one = (s) => {
      if (!W.find) return esc(s);
      let out = "",
        from = 0;
      for (const m of s.matchAll(W.find)) {
        const to = W.names.get(key(m[0]))?.[0];
        if (!to) continue;
        out += esc(s.slice(from, m.index));
        // The subject in bold, and each link once, as in an encyclopedia.
        if (to === a) out += seen.has(to) ? esc(m[0]) : `<b>${esc(m[0])}</b>`;
        else out += seen.has(to) ? esc(m[0]) : link(to, m[0]);
        seen.add(to);
        from = m.index + m[0].length;
      }
      return out + esc(s.slice(from));
    };
    return text
      .split(/(https?:\/\/\S+|`[^`\n]+`)/)
      .map((s, i) => (i % 2 ? (s[0] === "`" ? `<code>${esc(s.slice(1, -1))}</code>` : esc(s)) : one(s)))
      .join("")
      .replace(/\*\*([^*\n]+)\*\*/g, "<b>$1</b>");
  }
  function body(n, a, seen, end) {
    if (n.bare)
      return `<p>${n.files
        .slice(0, 5)
        .map((f) => (pics(n).includes(f) ? `<a href="#" data-file="${at(n, f)}" dir="auto">${esc(FILES.shown(f.name))}</a>` : doc(n, f)))
        .join(", ")}${n.files.length > 5 ? ` ${act("note", `+${FILES.count(n.files.length - 5)}`, n.id)}` : ""}${end}</p>`;
    const cut = [...n.x].length > LONG,
      blocks = [];
    for (const l of (cut ? short(n.x, LONG) : n.x).split("\n")) {
      const item = /^\s*(?:[-*•]|\d+[.)])\s+(.*)/.exec(l),
        head = /^\s*#{1,6}\s+(.*)/.exec(l);
      if (!l.trim()) continue;
      if (item) {
        if (blocks.at(-1)?.ul) blocks.at(-1).ul.push(item[1]);
        else blocks.push({ ul: [item[1]] });
      } else blocks.push({ p: head ? head[1] : l, head: !!head });
    }
    const figures = n.data.length && !n.data.some(([k]) => k === "session") && n.text,
      tail =
        (figures ? ` <span class="sub">(${n.data.map(([k, v]) => `${esc(k)}: ${esc(v)}`).join(", ")})</span>` : "") +
        (cut ? ` ${act("note", t("Read more"), n.id)}` : "") +
        end;
    return blocks
      .map((b, i) => {
        const z = i === blocks.length - 1 ? tail : "";
        return b.ul
          ? `<ul>${b.ul.map((x, j) => `<li dir="auto">${words(x, a, seen)}${j === b.ul.length - 1 ? z : ""}</li>`).join("")}</ul>`
          : `<p dir="auto">${b.head ? `<b>${words(b.p, a, seen)}</b>` : words(b.p, a, seen)}${z}</p>`;
      })
      .join("");
  }
  const late = (n) => n.until && n.until * 1000 < Date.now(),
    outside = (n) => n.out || n.o === "web" || n.o === "imported";

  /* The picture of an article: one named as it, or the first of the notes that
     say what it is. */
  function portrait(a, notes) {
    const names = [key(a.name), ...[...a.tags].map(key)];
    let one = null;
    for (const n of notes)
      for (const f of pics(n)) {
        if (names.some((w) => key(f.name).includes(w))) return [n, f];
        one ||= [n, f];
      }
    return one;
  }
  /* One article */
  function article(a) {
    const refs = [],
      seen = new Set(),
      notes = [...a.notes].sort((x, y) => x.at - y.at),
      left = new Set(notes);
    const cite = (n) => {
      refs.push(n);
      const i = refs.length,
        flag = (x) => `<sup class="flag">[${t(x)}]</sup>`;
      return (
        `<sup id="wc${i}">${act("ref", `[${num(i)}]`, i)}</sup>` +
        (outside(n) ? flag("outside content") : n.o === "inferred" ? flag("concluded by an AI") : "") +
        (late(n) ? flag("out of date") : "")
      );
    };
    const used = new Set();
    // Beside the text, one picture for each four notes. The others have their gallery.
    const tell = (list) => {
      let room = 1 + (list.length >> 2);
      return list
        .map((n) => {
          left.delete(n);
          const f = room && n !== face?.[0] && !outside(n) && !late(n) && pics(n).find((f) => !used.has(f));
          if (f) {
            used.add(f);
            room--;
          }
          const text = body(n, a, seen, cite(n));
          return (f ? figure(n, f) : "") + text;
        })
        .join("");
    };
    const more = (list, v) => (list.length > SHOWN ? `<p>${act("list", `${t("All")}: ${count(list.length)}`, v)}</p>` : "");

    // First what the person pinned, or what led to the most notes.
    const best = (x, y) => (W.led.get(y.id) || 0) - (W.led.get(x.id) || 0) || (y.by === "owner") - (x.by === "owner") || y.at - x.at,
      usable = notes.filter((n) => !late(n) && !outside(n)),
      pinned = usable.filter((n) => n.pin),
      // The one that says what the subject is: in it, naming it, and the first.
      names = [key(a.name), ...[...a.tags].map(key)],
      about = (n) => (!a.path || (full(n) || GENERAL) === a.path) + 2 * names.some((w) => key(n.x).includes(w)),
      intro = [...usable].sort((x, y) => about(y) - about(x) || x.at - y.at),
      face = portrait(a, pinned.length ? [...pinned, ...intro] : intro);
    if (face) used.add(face[1]);
    const lead = tell((pinned.length ? pinned : notes.length > 3 ? intro : []).slice(0, pinned.length ? 3 : 1));

    const parts = [];
    for (const k of a.kids.sort((x, y) => y.notes.size - x.notes.size)) {
      const mine = [...k.notes].filter((n) => left.has(n));
      if (!mine.length) continue;
      const some = mine.sort(best).slice(0, 3);
      parts.push([k.title, `<p class="hat">${t("Main article")}: ${link(k)}</p>${tell(some)}`]);
      for (const n of mine) left.delete(n);
    }
    // Then by tag in a folder, and by folder in a tag. Each note once.
    const group = (n) => (a.path ? n.g.filter((g) => !a.tags.has(g)) : [full(n) || GENERAL]),
      size = new Map();
    for (const n of left) for (const g of group(n)) size.set(g, (size.get(g) || 0) + 1);
    for (const [g] of [...size].sort((x, y) => y[1] - x[1])) {
      if (parts.length >= PARTS) break;
      const mine = [...left].filter((n) => group(n).includes(g));
      if (mine.length < (a.path ? 2 : 1)) continue;
      const to = a.path ? W.arts.get("t:" + key(g)) || W.names.get(key(g))?.[0] : W.arts.get("f:" + g);
      parts.push([
        to?.title || capital(g),
        `${to && to !== a && to.notes.size > mine.length ? `<p class="hat">${t("See also")}: ${link(to)}</p>` : ""}${tell(mine.slice(0, SHOWN))}${more(mine, a.id)}`,
      ]);
      for (const n of mine) left.delete(n);
    }
    if (left.size) {
      const mine = [...left],
        text = tell(mine.slice(0, SHOWN)) + more(mine, a.id);
      parts.push([parts.length ? t("Other notes") : t("Notes"), text]);
    }

    const shots = notes.flatMap((n) => pics(n).map((f) => [n, f])).filter(([, f]) => !used.has(f)),
      docs = notes.flatMap((n) => others(n).map((f) => [n, f]));
    rest = {};
    if (shots.length) parts.push([t("Gallery"), `<ul class="wall">${some("wall", shots, wall)}</ul>`]);
    if (docs.length) parts.push([t("Files"), `<ul class="papers">${some("papers", docs, papers)}</ul>`]);

    // Subjects that share notes, or whose notes led to these.
    const near = new Map(),
      meet = (id, v) => {
        for (const b of W.of.get(id) || []) if (b !== a && !quiet(b) && b.path !== GENERAL) near.set(b, (near.get(b) || 0) + v);
      };
    for (const n of notes) {
      meet(n.id, 1);
      for (const id of n.from || []) meet(id, 2);
    }
    for (let u = a.up; u; u = u.up) near.delete(u);
    for (const k of a.kids) near.delete(k);
    const also = [...near].sort((x, y) => y[1] - x[1]).slice(0, 8);
    if (also.length) parts.push([t("See also"), `<ul class="duo">${also.map(([b]) => `<li>${link(b)}</li>`).join("")}</ul>`]);
    parts.push([
      t("References"),
      `<ol class="refs">${refs
        .map(
          (n, i) =>
            `<li id="wr${i + 1}">${act("back", "↑", i + 1)} <span dir="auto">${esc(who(n.by))}</span>, ${dd(n.d)}. ${n.o || n.out ? ui.origin(n) + " " : ""}${act("note", t("Open note"), n.id)}</li>`,
        )
        .join("")}</ol>`,
    ]);

    const by = new Map(),
      tags = new Map();
    for (const n of notes) {
      by.set(n.by, (by.get(n.by) || 0) + 1);
      for (const g of n.g) if (!a.tags.has(g)) tags.set(g, (tags.get(g) || 0) + 1);
    }
    const top = [...tags].sort((x, y) => y[1] - x[1]).map(([g]) => W.names.get(key(g))?.find((b) => b.tags.has(g)) || W.arts.get("t:" + key(g))),
      cats = [...new Set([a.up, ...top])].filter((b) => b && b !== a),
      row = (l, v) => (v ? `<tr><th>${t(l)}</th><td>${v}</td></tr>` : ""),
      last = notes.reduce((m, n) => (n.at > m.at ? n : m)),
      clash = notes.filter((n) => n.c).length,
      box = `<table class="info"><caption>${esc(a.title)}</caption>${face ? `<tr><td colspan="2" class="pic">${shot(...face)}<div class="cap" dir="auto">${esc(legend(...face))}</div></td></tr>` : `<tr><td colspan="2" class="art" style="--c:${a.path ? color(a.path) : "#8a8f98"}">${ic(a.path ? icon(a.path) : "tag")}</td></tr>`}${row("Type", t(a.path ? "Folder" : "Tag"))}${row("Inside", a.up && link(a.up))}${row("Notes", num(notes.length))}${row("Files", (shots.length || docs.length || used.size) && num(notes.reduce((s, n) => s + n.files.length, 0)))}${row(
        "Authors",
        [...by]
          .sort((x, y) => y[1] - x[1])
          .slice(0, 4)
          .map(([b, v]) => `${esc(who(b))} (${num(v)})`)
          .join("<br>"),
      )}${row("First note", dd(notes[0].d))}${row("Last change", dd(last.d))}</table>`;
    const toc = [[t("Top"), 0], ...parts.map(([h], i) => [h, i + 1])];
    return {
      toc,
      html: `${heading(a, "read")}<p class="from">${t("From your notes")}</p>${clash ? `<div class="amb">${ic("copy")}<span>${t("Some notes here have versions that disagree.")} <a href="#" data-wk="tab" data-v="log">${t("History")}</a></span></div>` : ""}${box}${lead}${parts.map(([h, x], i) => `<section id="ws${i + 1}"><h2 dir="auto">${esc(h)}</h2>${x}</section>`).join("")}${cats.length ? `<div class="cats"><b>${t("Categories")}</b>: ${cats.slice(0, 14).map((b) => link(b)).join(" | ")}</div>` : ""}`,
    };
  }
  const heading = (a, on) =>
    `<h1 dir="auto">${esc(a.title)}</h1><div class="tabs">${[
      ["read", "Article"],
      ["log", "History"],
    ]
      .map(([k, l]) => `<a href="#" data-wk="tab" data-v="${k}" ${k === on ? 'aria-current="page"' : ""}>${t(l)}</a>`)
      .join("")}<span class="grow"></span>${S.day ? "" : act("add", t("Add note"))}${act("list", t("See as list"), a.id)}</div>`;
  const change = (n, from) =>
    `<li><span class="sub">${dd(n.d)}</span> · ${from ? `${from} · ` : ""}${act("note", esc(short(first(n), 110)), n.id)} <span class="sub">(${esc(who(n.by))}${n.h.length ? `, ${t("edited")}` : ""})</span></li>`;
  const home = (n) => W.arts.get("f:" + (full(n) || GENERAL));

  /* The main page */
  function main() {
    const good = W.list.filter((a) => !quiet(a) && a.path !== GENERAL),
      plain = W.notes.filter((n) => !quiet(home(n)) && !outside(n) && !late(n) && n.text),
      day = Math.floor(Date.now() / 864e5),
      rich = good.filter((a) => a.notes.size >= 3),
      star = (rich.length ? rich : good)[day % ((rich.length ? rich : good).length || 1)],
      old = plain.filter((n) => n.d < day - 30),
      pool = old.length >= 4 ? old : plain,
      know = [...new Set([0, 1, 2, 3].map((i) => pool[(day * 7919 + i * 104729) % (pool.length || 1)]))].filter(Boolean),
      md = (d) => new Date(d * 864e5).toISOString().slice(5, 10),
      // Of earlier years, or of earlier months while there are none.
      years = plain.filter((n) => n.d < day - 300 && md(n.d) === md(day)),
      then = (years.length ? years : plain.filter((n) => n.d < day - 20 && md(n.d).slice(3) === md(day).slice(3))).slice(0, 5),
      news = [...W.notes].sort((a, b) => b.at - a.at).slice(0, 8),
      roots = good.filter((a) => a.path && !a.up).sort((a, b) => b.notes.size - a.notes.size),
      tile = (k, h, x) => (x ? `<section class="tilew ${k}"><h2>${t(h)}</h2>${x}</section>` : "");
    const taste = (a) => {
      const own = [...a.notes].filter((n) => !n.bare && !outside(n) && !late(n)).sort((x, y) => y.pin - x.pin || y.at - x.at).slice(0, 3),
        seen = new Set();
      const face = portrait(a, [...a.notes].filter((n) => !outside(n) && !late(n)));
      return `${face ? shot(...face, "left") : ""}<h3>${link(a)}</h3>${own.map((n) => `<p dir="auto">${words(short(first(n), 260), a, seen)}</p>`).join("")}<p>${link(a, t("Read the article"))}</p>`;
    };
    // Of the best ones: what the person kept with words of their own.
    const shown = W.notes.filter((n) => !quiet(home(n)) && !outside(n) && !late(n) && pics(n).length),
      told = shown.filter((n) => !n.bare),
      from = told.length ? told : shown,
      frame = from.length && from[(day * 7919) % from.length],
      still = frame && pics(frame)[day % pics(frame).length];
    return {
      html: `<div class="hello"><h1>${t("Welcome to your Wiki")}</h1><p>${t("Made of your own notes.")} ${act("index", many(W.list.length))} · ${count(W.notes.length)}</p></div><div class="mosaic"><div>${tile("green", "Featured article", star && taste(star))}${tile("green", "Did you know…", know.length && `<ul>${know.map((n) => `<li dir="auto">${words(short(first(n), 200), null, new Set())} ${act("note", t("Open note"), n.id)}</li>`).join("")}</ul>`)}</div><div>${tile("blue", "Recent changes", news.length && `<ul>${news.map((n) => change(n, link(home(n)))).join("")}</ul>`)}${tile("blue", "On this day", then.length && `<ul>${then.map((n) => change(n)).join("")}</ul>`)}</div></div>${tile(
        "violet",
        "Featured picture",
        frame &&
          `<div class="frame">${shot(frame, still)}<div><p dir="auto">${frame.bare ? esc(legend(frame, still)) : words(short(frame.x, 420), null, new Set())}</p><p class="sub">${dd(frame.d)} · ${link(home(frame))} · ${act("note", t("Open note"), frame.id)}</p></div></div>`,
      )}${tile(
        "plain",
        "Portals",
        roots.length &&
          `<div class="ports">${roots.map((a) => `<a href="#" data-wk="open" data-v="${esc(a.id)}"><i style="--c:${color(a.path)}">${ic(icon(a.path))}</i><span><b>${esc(a.title)}</b><small>${count(a.notes.size)}</small></span></a>`).join("")}</div>`,
      )}`,
    };
  }
  function index() {
    const by = new Map();
    for (const a of W.list) {
      const c = [...a.title][0]?.normalize("NFD")[0].toLocaleUpperCase(loc()) || "#";
      by.set(c, [...(by.get(c) || []), a]);
    }
    return {
      html: `<h1>${t("All articles")}</h1><p class="from">${many(W.list.length)}</p><div class="az">${[...by].map(([c, l]) => `<section><h3>${esc(c)}</h3><ul>${l.map((a) => `<li>${link(a)} <span class="sub">(${num(a.notes.size)})</span></li>`).join("")}</ul></section>`).join("")}</div>`,
    };
  }
  const match = (q) => {
    const k = fold(q.trim());
    return W.list
      .filter((a) => fold(a.title).includes(k))
      .sort((a, b) => fold(b.title).startsWith(k) - fold(a.title).startsWith(k) || b.notes.size - a.notes.size);
  };
  function results(q) {
    const parts = fold(q).split(/\s+/).filter(Boolean),
      arts = match(q).slice(0, 12),
      notes = W.notes.filter((n) => parts.every((w) => n.k.includes(w))).sort((a, b) => b.at - a.at),
      kept = notes.flatMap((n) => n.files.filter((f) => parts.every((w) => fold(f.name).includes(w))).map((f) => [n, f]));
    rest = {};
    return {
      html: `<h1>${t("Search results")}</h1><p class="from" dir="auto">${esc(q)}</p>${arts.length ? `<h2>${t("Articles")}</h2><ul>${arts.map((a) => `<li>${link(a)} <span class="sub">(${count(a.notes.size)})</span></li>`).join("")}</ul>` : ""}${kept.length ? `<h2>${t("Files")}</h2><ul class="papers">${some("papers", kept, papers)}</ul>` : ""}${notes.length ? `<h2>${t("Notes")}</h2><ul class="hits">${notes.slice(0, 50).map((n) => change(n, link(home(n)))).join("")}</ul>` : ""}${arts.length || notes.length ? "" : `<p>${t("Nothing found")}</p>`}`,
    };
  }
  const log = (a) => ({
    html: `${heading(a, "log")}<ul class="hits">${[...a.notes]
      .sort((x, y) => y.at - x.at)
      .slice(0, 200)
      .map((n) => change(n))
      .join("")}</ul>`,
  });

  function page() {
    W = build();
    let a = here.k === "art" && W.arts.get(here.v);
    if (here.k === "art" && !a) here = { k: "main" };
    const x = !W.notes.length
      ? { html: `<h1>${t("Wiki")}</h1><p>${t("No memories")}</p>` }
      : a
        ? here.tab === "log"
          ? log(a)
          : article(a)
        : here.k === "index"
          ? index()
          : here.k === "find"
            ? results(here.v)
            : main();
    return `<main><div id="stage"><div class="wk ${light ? "light" : ""}" tabindex="-1"><div class="wtop">${past.length ? `<button class="ib" data-wk="prev" title="${t("Back")}" aria-label="${t("Back")}">${ic("left")}</button>` : ""}<button class="logo" data-wk="main">${ic("book")}<span>${t("Wiki")}</span></button><form class="wfind">${ic("find")}<input id="wq" type="search" autocomplete="off" placeholder="${t("Search")}" aria-label="${t("Search")}" value="${here.k === "find" ? esc(here.v) : ""}"><div id="wsug"></div></form><span class="grow"></span><button class="ib" data-wk="random" title="${t("Random article")}" aria-label="${t("Random article")}">${ic("mix")}</button><button class="ib" data-wk="light" title="${t(light ? "Dark" : "Light")}" aria-label="${t(light ? "Dark" : "Light")}">${ic(light ? "moon" : "bulb")}</button></div><div class="wbody ${x.toc ? "" : "one"}">${x.toc ? `<div role="navigation" class="toc" aria-label="${t("Contents")}"><b>${t("Contents")}</b>${x.toc.map(([h, i]) => `<a href="#" data-wk="go" data-v="${i}" ${i ? "" : 'class="on"'} dir="auto">${esc(h)}</a>`).join("")}</div>` : ""}<article>${x.html}</article></div></div></div></main>`;
  }
  /* A picture goes to the other side when the box of the article would push it
     away from its text. */
  let beside = null;
  const aside = () => {
    const l = $$(".wk .thumb");
    for (const x of l) x.classList.remove("flip");
    for (const x of l) {
      const text = x.nextElementSibling;
      if (text && x.offsetTop > text.offsetTop + 60) x.classList.add("flip");
    }
  };
  /* After the page is on the screen. */
  function ready() {
    const el = $(".wk");
    if (!el) return;
    if (jump) el.scrollTop = 0;
    jump = false;
    beside?.disconnect();
    if ($(".thumb", el)) (beside = new ResizeObserver(aside)).observe($("article", el));
    const toc = $$(".toc a", el),
      parts = $$("article section[id]", el);
    if (toc.length)
      el.onscroll = () => {
        const y = el.getBoundingClientRect().top + 110,
          end = el.scrollTop + el.clientHeight >= el.scrollHeight - 4,
          i = end && el.scrollTop ? parts.length : parts.filter((s) => s.getBoundingClientRect().top < y).length;
        toc.forEach((x, j) => x.classList.toggle("on", j === i));
      };
  }
  const visit = (to) => {
    past.push(here);
    if (past.length > 50) past.shift();
    here = to;
    S.sel = null;
    jump = true;
    draw();
  };
  const OPS = {
    main: () => visit({ k: "main" }),
    index: () => visit({ k: "index" }),
    open: (v) => visit({ k: "art", v }),
    tab: (v) => visit({ ...here, tab: v }),
    prev() {
      here = past.pop() || { k: "main" };
      S.sel = null;
      jump = true;
      draw();
    },
    random() {
      const l = W.list.filter((a) => !quiet(a) && a.id !== here.v);
      if (l.length) OPS.open(l[Math.floor(Math.random() * l.length)].id);
    },
    rest(k, b) {
      const [l, draw] = rest[k],
        li = b.closest("li"),
        to = li.parentElement,
        n = to.children.length - 1;
      li.remove();
      to.insertAdjacentHTML("beforeend", some(k, l, draw));
      $("a", to.children[n])?.focus();
    },
    light() {
      light = !light;
      ui.redraw();
    },
    go: (i) => (+i ? $("#ws" + i) : $(".wk h1"))?.scrollIntoView({ block: "start" }),
    ref: (i) => mark("#wr" + i),
    back: (i) => mark("#wc" + i),
    note: (id) => pick(id),
    add() {
      const a = W.arts.get(here.v);
      editor(null, "", { f: a.path && a.path !== GENERAL ? a.path : "", g: new Set(a.path ? [] : a.tags), p: false });
    },
    list(v) {
      const a = W.arts.get(v);
      for (const k of ["s", "g", "by", "acc"]) F[k].clear();
      F.a = F.b = null;
      S.q = "";
      S.path = a.path || "";
      if (!a.path) for (const g of a.tags) F.g.add(g);
      S.sel = null;
      S.at = "memories";
      draw();
    },
  };
  const mark = (q) => {
    $$(".wk .lit").forEach((x) => x.classList.remove("lit"));
    $(q)?.scrollIntoView({ block: "center" });
    $(q)?.classList.add("lit");
  };
  document.addEventListener("click", (e) => {
    const b = e.target.closest("[data-wk]");
    if (!b) {
      if ($("#wsug")) $("#wsug").innerHTML = "";
      return;
    }
    e.preventDefault();
    OPS[b.dataset.wk](b.dataset.v, b);
  });
  document.addEventListener("input", (e) => {
    if (e.target.id !== "wq") return;
    const q = e.target.value.trim();
    $("#wsug").innerHTML = q
      ? match(q)
          .slice(0, 7)
          .map(
            (a) =>
              `<a href="#" data-wk="open" data-v="${esc(a.id)}"><b dir="auto">${esc(a.title)}</b><small>${t(a.path ? "Folder" : "Tag")} · ${count(a.notes.size)}</small></a>`,
          )
          .join("")
      : "";
  });
  document.addEventListener("submit", (e) => {
    if (!e.target.matches(".wfind")) return;
    e.preventDefault();
    const q = $("#wq").value.trim(),
      same = W.names.get(key(q));
    if (q) visit(same?.length === 1 ? { k: "art", v: same[0].id } : { k: "find", v: q });
  });
  return {
    page,
    ready,
    /* A folder or a tag chosen in the details of a note. */
    subject(k, v) {
      const a = k === "f" ? W.arts.get("f:" + v) : W.names.get(key(v))?.find((b) => b.tags.has(v)) || W.arts.get("t:" + key(v));
      if (a) OPS.open(a.id);
    },
    forget() {
      here = { k: "main" };
      past = [];
      W = null;
      beside?.disconnect();
      rest = {};
    },
  };
}
