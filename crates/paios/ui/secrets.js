// Passwords and keys that the AIs use without reading.
export function secrets(ui) {
  const { $, esc, t, ic, tint, who, api, go, say, dlg, secret, inp, clip, ago, here } = ui;
  let L = null,
    U = [],
    was = "",
    at = null;
  const MODES = { off: "Off", ask: "Ask", free: "Free" },
    name = (a) => (a === "terminal" ? t("Terminal") : who(a)),
    pill = (x) => `<span class="pill"><span class="cut">${esc(x)}</span></span>`,
    button = (act, icon, label, k = "ib") =>
      `<button type="button" class="${k}" data-key="${act}" title="${t(label)}" aria-label="${t(label)}">${ic(icon)}</button>`,
    face = (a) =>
      `<span class="av" title="${esc(name(a))}" style="background:${tint(a)}">${esc([...name(a)][0])}</span>`,
    host = (s) => s.replace("https://", "");

  const uses = (all) =>
    all.length
      ? `<section class="sheet past">${all
          .slice(0, 50)
          .map(
            (u) =>
              `<div class="li">${face(u.ai)}<div class="what"><b>${esc(at ? name(u.ai) : u.name)}</b><small>${esc(u.what)}</small></div><span class="meta">${pill(u.result)}<small>${ago(u.at)}</small></span></div>`,
          )
          .join("")}</section>`
      : `<p class="mute">${t("Never used")}</p>`;
  const list = () =>
    `<div class="head"><h1>${t("Secrets")}</h1><span class="n">${L?.length || ""}</span><button class="btn main" data-key="add">${ic("plus")}<span>${t("Add")}</span></button></div>${
      !L
        ? ""
        : L.length
          ? `<section class="sheet keys">${L.map((s) => {
              const on = Object.entries(s.ais).filter(([, m]) => m !== "off");
              return `<button class="li skill" data-key="open" data-v="${esc(s.name)}"><span class="what"><b class="cut">${esc(s.name)}</b><small class="cut">${esc(s.about || s.sites.map(host).join(", ") || s.env)}</small></span><span class="meta"><span class="who">${on.map(([a]) => face(a)).join("") || pill(t("Off"))}</span></span></button>`;
            }).join("")}</section>`
          : `<p class="mute">${t("No secrets")}. ${t("The AIs use it without reading it.")}</p>`
    }`;
  const detail = (s) =>
    `<div class="head">${button("back", "left", "Back")}<h1 class="cut grow">${esc(s.name)}</h1>${button("copy", "copy", "Copy secret")}${button("edit", "pen", "Edit secret")}${button("remove", "bin", "Remove")}</div>${s.about ? `<p class="about">${esc(s.about)}</p>` : ""}<div class="facts">${s.sites.map((x) => pill(host(x))).join("")}${s.sites.length ? pill(s.how) : ""}${s.env ? pill(`${t("Terminal")}: ${s.env}`) : ""}</div>${
      Object.keys(s.ais).length
        ? `<section class="sheet keys">${Object.entries(s.ais)
            .map(
              ([a, m]) =>
                `<div class="li"><div class="ico" style="background:${tint(a)}">${esc([...name(a)][0])}</div><div class="what"><h2>${esc(name(a))}</h2>${a === "terminal" ? `<small>${t("The command can read it")}</small>` : ""}</div><div class="seg" role="group" aria-label="${esc(name(a))}">${Object.entries(
                  MODES,
                )
                  .map(
                    ([k, l]) =>
                      `<button type="button" data-key="use" data-ai="${esc(a)}" data-v="${k}" aria-pressed="${k === m}">${t(l)}</button>`,
                  )
                  .join("")}</div></div>`,
            )
            .join("")}</section>`
        : `<p class="mute">${t("Connect an AI first")}</p>`
    }<h2 class="uses">${t("Uses")}</h2>${uses(U.filter((u) => u.name === s.name))}`;

  const cur = () => L?.find((s) => s.name === at),
    body = () => (cur() ? detail(cur()) : list()),
    paint = () => $("#keys") && ($("#keys").innerHTML = body());
  const load = async () => {
    const a = await api("secrets"),
      b = await api("secrets", { do: "log" });
    if (a + b === was) return;
    was = a + b;
    L = JSON.parse(a);
    U = JSON.parse(b);
    if (!cur()) at = null;
    paint();
  };

  /* One form for a new one and for changes. */
  const form = (old) => {
    const how = old?.how || "",
      kind = how.startsWith("?")
        ? "query"
        : how.startsWith("user:")
          ? "user"
          : !how || how === "Authorization: Bearer {}"
            ? "bearer"
            : "header",
      more = { query: how.slice(1), user: how.slice(5), header: how, bearer: "" }[kind],
      LABEL = { query: "Name in the address, like key", user: "User", header: "Header, like X-Api-Key" };
    const d = dlg(
      `<form method="dialog"><h1>${t(old ? "Edit secret" : "New secret")}</h1>${inp("kn", "Name", "text", old?.name)}${inp("kv", old ? "Empty keeps the current one" : "API key, token or password", "password")}${inp("ks", "Site, like openrouter.ai", "text", (old?.sites || []).map(host).join(", "))}<label class="two"><span class="mute">${t("Goes in")}</span><select id="kh">${Object.entries(
        { bearer: "Standard (Bearer)", header: "Header", user: "User and password", query: "In the address" },
      )
        .map(([k, l]) => `<option value="${k}" ${k === kind ? "selected" : ""}>${t(l)}</option>`)
        .join(
          "",
        )}</select></label><div id="kmore"></div>${inp("ke", "Variable in the terminal, like OPENROUTER_API_KEY", "text", old?.env)}${inp("ka", "What it is for", "text", old?.about)}${inp("kp", "Vault password", "password")}<div class="foot"><button class="btn" value="no">${t("Cancel")}</button><button class="btn main" value="ok">${t("Save")}</button></div></form>`,
    );
    const extra = () => {
      const k = $("#kh").value;
      $("#kmore").innerHTML = k === "bearer" ? "" : inp("kx", LABEL[k], "text", k === kind ? more : "");
    };
    $("#kh").onchange = extra;
    extra();
    $("#kn").focus();
    $("form", d).onsubmit = (e) => {
      if (e.submitter?.value === "no") return;
      // It stays open, for a mistake not to lose what was typed.
      e.preventDefault();
      const v = (id) => $(id)?.value.trim() || "",
        k = $("#kh").value,
        x = v("#kx"),
        r = {
          do: "save",
          name: v("#kn"),
          value: $("#kv").value.trim(),
          sites: v("#ks")
            .split(/[\s,]+/)
            .filter(Boolean),
          env: v("#ke"),
          about: v("#ka"),
          how: {
            bearer: "Authorization: Bearer {}",
            header: x.includes("{}") ? x : `${x}: {}`,
            user: `user:${x}`,
            query: `?${x}`,
          }[k],
          password: $("#kp").value,
        };
      if (old) r.old = old.name;
      // Each AI may ask for it, and the person decides every time.
      else r.ais = Object.fromEntries(ui.ais().map((a) => [a, "ask"]));
      go(async () => {
        await api("secret", r);
        d.close();
        d.innerHTML = "";
        at = r.name;
        await load();
        paint();
        say("Secret saved");
      });
    };
  };

  const ACT = {
    add: () => form(),
    edit: () => form(cur()),
    back() {
      at = null;
      paint();
    },
    open(v) {
      at = v;
      paint();
    },
    copy: () =>
      secret(esc(at), "Copy", async (password) => clip(await api("secret", { do: "show", name: at, password }))),
    remove: () =>
      secret(esc(at), "Remove", async (password) => {
        say(await api("secret", { do: "remove", name: at, password }), 6000);
        await load();
      }),
    use(mode, b) {
      const ai = b.dataset.ai,
        now = cur().ais[ai],
        x = { do: "use", name: at, ai, mode },
        save = async (password) => {
          await api("secret", password ? { ...x, password } : x);
          await load();
        };
      if (mode === now) return;
      mode === "off" || (now === "free" && mode === "ask")
        ? go(() => save())
        : secret(esc(name(ai)), MODES[mode], save);
    },
  };
  document.addEventListener("click", (e) => {
    const b = e.target.closest("#keys [data-key]");
    if (b) ACT[b.dataset.key](b.dataset.v, b);
  });
  return {
    page() {
      setTimeout(() => here() && go(load));
      return `<main class="page" id="keys">${body()}</main>`;
    },
    forget() {
      L = at = null;
      U = [];
      was = "";
    },
  };
}
