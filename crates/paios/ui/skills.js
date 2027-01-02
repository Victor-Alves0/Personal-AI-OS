// The skills of the AIs: what each one is, who uses it, and bringing more.
// Everything in a skill comes from outside, and is shown as text.
export function skills(ui) {
  const { $, $$, esc, t, ic, tint, who, api, go, say, dlg, ask, secret, inp, history, ago, dayOf, here } = ui;
  let L = null,
    was = "",
    q = "",
    at = null,
    one = null;

  const name = (a) => (a === "agy" ? "Antigravity" : a ? who(a) : "~/.agents"),
    size = (n) => (n < 1e3 ? `${n} B` : n < 1e6 ? `${Math.ceil(n / 1e3)} KB` : `${(n / 1e6).toFixed(1)} MB`),
    pill = (x, hot) => `<span class="pill ${hot ? "hot" : ""}"><span class="cut">${esc(x)}</span></span>`,
    odd = (a) => a.state === "failed" || a.state === "edited" || (a.on && a.state === "theirs");
  /* What to know before accepting it. */
  const facts = (s) => {
    const p = s.files.filter((f) => f.program).length;
    return (
      pill(`${t("Files")}: ${s.files.length}`) +
      pill(size(s.size)) +
      (p ? pill(`${t("Programs")}: ${p}`, 1) : "") +
      (s.runs ? pill(t("Runs commands when used"), 1) : "") +
      (s.tools ? pill(t("Uses tools without asking"), 1) : "") +
      s.secrets.map((f) => pill(`${t("Password or key?")} ${f}`, 1)).join("") +
      s.unseen.map((f) => pill(`${t("Hidden characters")}: ${f}`, 1)).join("")
    );
  };
  const reader = (s, file, text) =>
    `<div class="files">${s.files.map((f) => `<button type="button" class="pill ${f.path === file ? "on" : ""}" data-sk="file" data-v="${esc(f.path)}"><span class="cut">${esc(f.path)}</span></button>`).join("")}</div><pre class="skill">${text == null ? `<span class="mute">${t("Not text")}</span>` : esc(text)}</pre>`;
  const button = (act, icon, label, k = "ib") =>
    `<button type="button" class="${k}" data-sk="${act}" title="${t(label)}" aria-label="${t(label)}">${ic(icon)}</button>`;

  const rows = () => {
    const words = q.toLowerCase().split(/\s+/).filter(Boolean),
      found = L.filter((s) => words.every((w) => (s.name + " " + s.about).toLowerCase().includes(w)));
    if (!found.length) return `<p class="mute">${t(L.length ? "Nothing found" : "No skills")}</p>`;
    return `<section class="sheet">${found
      .map((s) => {
        const state = s.id
          ? pill(`${t("Proposed by")} ${name(s.by)}`, 1)
          : (s.conflict ? pill(t("Conflict"), 1) : "") +
            s.ais.filter(odd).map((a) => pill(`${name(a.ai)}: ${t(word(a))}`, 1)).join("") +
            `<span class="who">${s.ais.filter((a) => a.on).map((a) => `<span class="av" title="${esc(name(a.ai))}" style="background:${tint(a.ai)}">${esc([...name(a.ai)][0])}</span>`).join("") || `<span class="pill">${t("Off")}</span>`}</span>`;
        return `<button class="li skill" data-sk="open" data-v="${L.indexOf(s)}"><span class="what"><b class="cut">${esc(s.name)}</b><small class="cut">${esc(s.about)}</small></span><span class="meta">${state}</span></button>`;
      })
      .join("")}</section>`;
  };
  const word = (a) =>
    ({ edited: "Changed there", theirs: "Has its own", failed: "Not written", bridge: "On request" })[a.state] || "";

  const list = () =>
    `<div class="head"><h1>Skills</h1><span class="n">${L ? L.filter((s) => !s.id).length : ""}</span><button class="btn main" data-sk="add">${ic("plus")}<span>${t("Add")}</span></button></div>${
      L?.length > 6 ? `<div class="field" id="skq">${ic("find")}<input type="search" placeholder="${t("Search")}" aria-label="${t("Search")}" value="${esc(q)}"></div>` : ""
    }<div id="skl">${L ? rows() : ""}</div>${L?.length ? `<p class="mute note">${t("Programs on this computer can read the skills that are on, also with the vault locked.")}</p>` : ""}`;

  const detail = () => {
    const s = one,
      ais = s.ais
        .map((a) => {
          const choose = odd(a) && a.state !== "failed",
            n = esc(name(a.ai));
          return `<div class="li"><div class="ico" style="background:${tint(a.ai)}">${esc([...name(a.ai)][0])}</div><div class="what"><h2>${n}</h2>${word(a) ? `<small>${t(word(a))}${a.state === "failed" ? ": " + esc(a.more) : ""}</small>` : ""}</div>${
            choose
              ? `<button class="btn" data-sk="pull" data-v="${esc(a.ai)}">${t("Keep that")}</button><button class="btn" data-sk="push" data-v="${esc(a.ai)}">${t("Use the vault's")}</button>`
              : ""
          }<button class="sw" role="switch" aria-checked="${a.on}" data-sk="use" data-v="${esc(a.ai)}" aria-label="${n}"></button></div>`;
        })
        .join("");
    return `<div class="head">${button("back", "left", "Back")}<h1 class="cut grow">${esc(s.name)}</h1>${
      s.id
        ? `<button class="btn" data-sk="reject">${t("Reject")}</button><button class="btn main" data-sk="accept">${t("Accept")}</button>`
        : button("past", "hist", "History") + button("remove", "bin", "Remove")
    }</div><p class="about">${esc(s.about)}</p><div class="facts">${s.id ? pill(`${t("Proposed by")} ${name(s.by)}`, 1) : ""}${s.conflict ? pill(t("Changed in two computers: choose in History"), 1) : ""}${facts(s)}${pill(ago(s.at))}</div>${ais ? `<section class="sheet">${ais}</section>` : ""}${reader(s, s.file, s.text)}`;
  };

  const main = () => $("#skills"),
    paint = () => {
      if (!main()) return;
      const typing = document.activeElement?.closest?.("#skq");
      main().innerHTML = one ? detail() : list();
      if (typing && $("#skq input")) {
        $("#skq input").focus();
        $("#skq input").setSelectionRange(q.length, q.length);
      }
    };
  const key = (s) => (s.id ? { id: s.id } : { name: s.name });
  const load = async () => {
    const text = await api("skills");
    const now = one && at ? await api("skills", { ...at, file: one.file }).catch((e) => (e ? null : Promise.reject(e))) : null;
    if (text === was && (!one || now === one.raw)) return;
    was = text;
    L = JSON.parse(text);
    one = now ? { ...JSON.parse(now), file: one.file, raw: now } : null;
    if (!one) at = null;
    paint();
  };
  const show = async (k, file = "SKILL.md") => {
    const raw = await api("skills", { ...k, file });
    at = k;
    one = { ...JSON.parse(raw), file, raw };
  };
  const change = async (x, done) => {
    await api("skill", x);
    await load();
    if (done) say(done);
  };

  /* Those found outside the vault, to choose from. */
  const shelf = (found, from) => {
    const on = new Set(),
      open = new Map(),
      left = found.map((s, n) => ({ ...s, n })).filter((s) => from || s.same !== true);
    if (left.length === 1 && !left[0].error) on.add(left[0].n);
    const draw = () => {
      $("#shelf").innerHTML =
        left
          .map((s) => {
            const o = open.get(s.n),
              ok = !s.error && s.same !== true;
            return `<div class="one"><button type="button" class="li" data-sk="pick" data-v="${s.n}" ${ok ? "" : "disabled"} role="checkbox" aria-checked="${on.has(s.n)}"><span class="tick">${ic("ok")}</span><span class="what"><b class="cut">${esc(s.name)}</b><small class="cut">${esc(s.about || s.error)}</small></span></button>${s.error ? "" : button(`eye:${s.n}`, "eye", "Read")}<div class="facts">${s.from.map((a) => pill(name(a))).join("")}${s.same ? pill(t("Already here")) : s.same === false ? pill(t("Replaces yours"), 1) : ""}${s.error ? "" : facts(s)}</div>${o ? reader(s, o.file, o.text) : ""}</div>`;
          })
          .join("") || `<p class="mute">${t("Nothing new in your AIs")}</p>`;
      $("#skadd").disabled = !on.size;
    };
    const d = dlg(
      `<form method="dialog"><h1>${t("Add skills")}</h1><div class="row"><div class="grow">${inp("skfrom", "Folder or address", "text", from)}</div>${button("find", "find", "Search")}</div><div id="shelf"></div><div class="foot"><button class="btn" value="no">${t("Cancel")}</button><button type="button" class="btn main" id="skadd" data-sk="save">${t("Add")}</button></div></form>`,
      "shelf",
    );
    const read = async (n, file) => {
      open.set(n, { file, text: await api("skill-read", { n, file }) });
      draw();
    };
    draw();
    const look = () => {
      const from = $("#skfrom").value.trim();
      say("Searching", 6e5);
      go(async () => {
        const f = await api("skill-find", { from });
        say("");
        shelf(f, from);
      });
    };
    $("form", d).onsubmit = (e) => {
      if (e.submitter?.value === "no") return;
      e.preventDefault();
      look();
    };
    $("#skfrom").onkeydown = (e) => {
      if (e.key === "Enter") {
        e.preventDefault();
        look();
      }
    };
    d.onclick = (e) => {
      const b = e.target.closest("[data-sk]");
      if (!b) return;
      const [act, n] = b.dataset.sk.split(":"),
        v = b.dataset.v;
      if (act === "find") look();
      else if (act === "pick") {
        on.has(+v) ? on.delete(+v) : on.add(+v);
        b.setAttribute("aria-checked", on.has(+v));
        $("#skadd").disabled = !on.size;
      } else if (act === "eye") open.delete(+n) ? draw() : go(() => read(+n, "SKILL.md"));
      else if (act === "file") {
        const i = $$(".one", d).indexOf(b.closest(".one"));
        go(() => read(left[i].n, v));
      } else if (act === "save")
        secret("Add skills", "Add", async (password) => {
          await api("skill-add", { picks: [...on], password });
          await load();
          say("Added");
        });
    };
  };

  const ACT = {
    open: (v) =>
      go(async () => {
        await show(key(L[+v]));
        paint();
        main().scrollTop = 0;
      }),
    back() {
      one = at = null;
      paint();
    },
    file: (v) =>
      go(async () => {
        await show(at, v);
        paint();
      }),
    add() {
      say("Searching", 6e5);
      go(async () => {
        const f = await api("skill-find", {});
        say("");
        shelf(f, "");
      });
    },
    use(ai, b) {
      const on = b.getAttribute("aria-checked") !== "true",
        x = { do: "use", ...at, ais: [ai], on };
      on ? secret(esc(name(ai)), "Turn on", (password) => change({ ...x, password })) : go(() => change(x));
    },
    pull: (ai) =>
      go(async () => {
        const f = await api("skill-find", { ai, name: one.name });
        shelf(f, "");
      }),
    push: (ai) =>
      secret(esc(name(ai)), "Use the vault's", (password) => change({ do: "replace", ai, ...at, password }, "Updated")),
    accept: () =>
      secret(esc(one.name), "Accept", async (password) => {
        const n = one.name;
        await api("skill", { do: "accept", ...at, password });
        await show({ name: n });
        await load();
        paint();
      }),
    reject: () => go(() => change({ do: "reject", ...at })),
    remove: () =>
      ask(esc(one.name), "", "Remove", () => go(() => change({ do: "remove", ...at }, "Removed")), 1),
    past: (_, b) =>
      go(async () => {
        const all = JSON.parse(await api("skills", { do: "history", ...at }));
        history(
          b,
          all.map((x) => ({ k: x.n, d: dayOf(x.at), by: x.by, text: x.changed.join(", ") || t("Added") })).reverse(),
          {
            now: 1,
            use: (i) =>
              secret(esc(one.name), "Restore", (password) => change({ do: "revert", ...at, version: i.k, password }, "Restored")),
          },
        );
      }),
  };
  document.addEventListener("click", (e) => {
    const b = e.target.closest("#skills [data-sk]");
    if (b) ACT[b.dataset.sk](b.dataset.v, b);
  });
  document.addEventListener("input", (e) => {
    if (!e.target.closest("#skq")) return;
    q = e.target.value;
    $("#skl").innerHTML = rows();
  });
  return {
    page() {
      setTimeout(() => here() && go(load));
      return `<main class="page" id="skills">${one ? detail() : list()}</main>`;
    },
    /* Nothing stays in the page with the vault locked. */
    forget() {
      L = one = at = null;
      was = q = "";
    },
  };
}
