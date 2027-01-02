// The small window that asks for the password when an AI needs the memory.
const safe = document.querySelector(".safe");
let key = "",
  words = {},
  over = false;
const t = (s) => (Object.hasOwn(words, s) ? words[s] : s);
const post = (body, more) =>
  fetch("/ask", {
    method: "POST",
    headers: { "content-type": "application/json", "x-paios": key },
    body: JSON.stringify(body),
    ...more,
  });
const make = (tag, attributes = {}, ...inside) => {
  const e = Object.assign(document.createElement(tag), attributes);
  e.append(...inside);
  return e;
};
/* A browser may refuse to close a tab. */
const end = (opened) => {
  if (over) return;
  over = true;
  document.body.classList.remove("opening");
  document.body.classList.toggle("open", opened);
  safe.replaceChildren(make("h1", { textContent: "Personal AI OS" }));
  setTimeout(
    () => {
      close();
      setTimeout(() => safe.append(make("p", { className: "mute", textContent: t("You can close this tab") })), 300);
    },
    opened ? 900 : 0,
  );
};
/* An AI wants to use a secret: everything that will be sent, and the choice. */
function decide(ai, q) {
  const say = (hour) => () => {
      post({ op: "yes", hour }).catch(() => {});
      end(true);
    },
    button = (text, k, f) =>
      make("button", { type: "button", className: k, textContent: t(text), onclick: f, disabled: true }),
    all = [
      button("Allow", "btn main", say(false)),
      button("Allow for 1 hour", "btn", say(true)),
      button("No", "btn", () => {
        post({ op: "refuse" }).catch(() => {});
        end(false);
      }),
    ];
  document.body.classList.add("question");
  safe.append(
    make(
      "p",
      {},
      make("b", { textContent: q.terminal ? t("A command in the terminal") : NAMES[ai] || ai }),
      " " + t("wants to use") + " ",
      make("b", { textContent: q.name }),
    ),
    make("pre", { textContent: q.text, tabIndex: 0 }),
    ...(q.terminal ? [make("p", { className: "mute", textContent: t("The command can read it") })] : []),
    make("div", { className: "foot" }, ...all),
  );
  // Not for a key or a click that was meant for something else.
  try {
    resizeTo(580, 600);
  } catch {}
  setTimeout(() => all.forEach((b) => (b.disabled = false)), 800);
}
function show(ai) {
  const input = make("input", { type: "password", autocomplete: "off", placeholder: t("Password"), id: "pw" }),
    enter = make("button", { className: "ib on" }),
    wrong = make("p", { id: "wrong" }),
    no = make("button", { type: "button", textContent: t("Not now") }),
    form = make("form", {}, make("div", { className: "field" }, input, enter)),
    icon = document.createElementNS("http://www.w3.org/2000/svg", "svg"),
    line = document.createElementNS("http://www.w3.org/2000/svg", "path");
  icon.setAttribute("viewBox", "0 0 24 24");
  icon.setAttribute("aria-hidden", "true");
  line.setAttribute("d", "M5 12h14M13 6l6 6-6 6");
  icon.append(line);
  enter.append(icon);
  enter.setAttribute("aria-label", t("Open"));
  input.setAttribute("aria-label", t("Password"));
  input.setAttribute("aria-describedby", "wrong");
  wrong.setAttribute("role", "alert");
  let told = 0;
  input.oninput = () => {
    wrong.textContent = "";
    // It must not close under the fingers.
    if (Date.now() - told > 5000) {
      told = Date.now();
      post({ op: "typing" }).catch(() => {});
    }
  };
  form.onsubmit = async (e) => {
    e.preventDefault();
    const password = input.value;
    if (!password || document.body.classList.contains("opening")) return;
    input.value = "";
    wrong.textContent = "";
    document.body.classList.add("opening");
    try {
      const j = await (await post({ op: "unlock", password })).json();
      if (j.error == null) return end(true);
      wrong.textContent = t(j.error);
    } catch {
      return end(false);
    } finally {
      document.body.classList.remove("opening");
    }
    input.focus();
  };
  no.onclick = () => {
    post({ op: "refuse" }).catch(() => {});
    end(false);
  };
  safe.append(
    make("h1", { textContent: "Personal AI OS" }),
    make("p", { className: "mute" }, make("b", { textContent: NAMES[ai] || ai }), " " + t("needs your memory")),
    form,
    wrong,
    make("div", { className: "links" }, no),
  );
  input.focus();
}
/* Closing the window is saying no. */
addEventListener("pagehide", () => {
  if (!over && key) post({ op: "refuse" }, { keepalive: true }).catch(() => {});
});
(async () => {
  const ticket = location.hash.slice(1);
  history.replaceState(null, "", "/window.html");
  try {
    // Only a small window obeys; a tab stays as it is.
    resizeTo(440, 420);
    moveTo((screen.availWidth - 440) / 2, (screen.availHeight - 420) / 3);
  } catch {}
  try {
    const r = await post({ op: "enter", ticket });
    if (!r.ok) return end(false);
    key = (await r.json()).ok;
    const { ai, language, question } = (await (await post({ op: "asked" })).json()).ok;
    const lang = [language, ...navigator.languages.map((l) => l.slice(0, 2)), "en"].find((l) => LANGUAGES[l]);
    words = LANGUAGES[lang].words;
    document.documentElement.lang = lang;
    question ? decide(ai, question) : show(ai);
    // Answered when it is over, here or elsewhere.
    end((await (await post({ op: "wait" })).json()).ok === true);
  } catch {
    end(false);
  }
})();
