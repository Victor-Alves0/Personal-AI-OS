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
    const { ai, language } = (await (await post({ op: "asked" })).json()).ok;
    const lang = [language, ...navigator.languages.map((l) => l.slice(0, 2)), "en"].find((l) => LANGUAGES[l]);
    words = LANGUAGES[lang].words;
    document.documentElement.lang = lang;
    show(ai);
    // Answered when it is over, here or elsewhere.
    end((await (await post({ op: "wait" })).json()).ok === true);
  } catch {
    end(false);
  }
})();
