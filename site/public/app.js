// The page: trying Bolo in the browser, and the downloads.
const $ = id => document.getElementById(id);
const field = $("try"), words = $("words"), speak = $("speak"), note = $("note"), language = $("language");
const PLACE = words.placeholder;
const NO = "The voice cannot run in this browser. Bolo for Mac or Windows does not need a browser.";
const CHOICE = "language";

let worker;          // hears the words, away from the page
let ready = false;   // the language is in memory
let sound;           // the open microphone
let list;            // the languages, and where they are
let soon;            // a language was chosen just now

function show(state, button, message) {
  field.dataset.state = state;
  speak.textContent = button;
  if (message !== undefined) note.textContent = message;
}

function write(text) {
  words.value = text;
  field.classList.toggle("has-words", text !== "");
  words.style.height = "auto";
  words.style.height = words.scrollHeight + "px";
  words.scrollTop = words.scrollHeight;
}

const chosen = () => list.languages.find(one => one.code === language.value);
const size = () => Math.round((chosen().size + list.quiet.size) / 1e6);

function invite() {
  $("own").textContent = chosen().own;
  words.lang = chosen().code.split(/[-_]/)[0];
  words.placeholder = PLACE;
  field.style.removeProperty("--done");
  show("idle", "Try it", `The first try downloads ${chosen().name}, ${size()} MB. Your voice stays on your device.`);
}

/** Brings the chosen language, and then listens if the user pressed for it. */
function load(listen) {
  if (!list) return;
  if (!window.Worker || !window.WebAssembly || !window.AudioWorkletNode || !window.DecompressionStream || !navigator.mediaDevices) {
    show("idle", "Try it", NO);
    return;
  }
  const since = Date.now();
  const name = chosen().name;
  show("loading", "Cancel", "This happens once for each language.");
  words.placeholder = `${name}…`;
  worker = new Worker("/listen.js");
  worker.postMessage({ code: language.value, load: [chosen(), list.quiet] });
  worker.onerror = () => failed(NO);
  worker.onmessage = ({ data }) => {
    if (data.done !== undefined) {
      field.style.setProperty("--done", data.done / data.all);
      words.placeholder = data.done < data.all
        ? `${name}: ${Math.round(data.done / 1e6)} of ${Math.round(data.all / 1e6)} MB`
        : `Starting ${name}…`;
    } else if (data.ready) {
      ready = true;
      words.placeholder = PLACE;
      show("idle", "Speak", `Ready. Click Speak and say something in ${name}.`);
      // It was here from last time: no need for a second click.
      if (listen && Date.now() - since < 6000) hear();
    } else if (data.failed) {
      failed(data.failed === "download"
        ? "The download stopped. Check the internet and try again."
        : NO);
    } else if (data.words !== undefined) {
      write(data.words);
      if (data.last) finished();
    }
  };
}

function failed(message) {
  silence();
  worker?.terminate();
  worker = undefined;
  ready = false;
  words.placeholder = PLACE;
  field.style.removeProperty("--done");
  show("idle", "Try it", message);
}

async function hear() {
  if (sound) return;
  const mine = sound = {};
  try {
    // All is made ready at the same time: the first word must not be lost.
    mine.context = new AudioContext();
    const path = Promise.all([mine.context.audioWorklet.addModule("/mic.js"), mine.context.resume()]);
    path.catch(() => {});
    mine.stream = await navigator.mediaDevices.getUserMedia({ audio: { channelCount: 1, echoCancellation: false } });
    await path;
  } catch (error) {
    if (sound === mine) silence();
    show("idle", "Speak", error.name === "NotAllowedError"
      ? "The browser does not let this page use the microphone. Allow it in the address bar, then click Speak."
      : "No microphone was found.");
    return;
  }
  if (sound !== mine) return close(mine);
  const mic = new AudioWorkletNode(mine.context, "mic", { numberOfOutputs: 0 });
  mic.port.onmessage = ({ data }) => {
    if (sound === mine) worker.postMessage({ sound: data }, [data.buffer]);
  };
  mine.context.createMediaStreamSource(mine.stream).connect(mic);
  worker.postMessage({ start: true, rate: mine.context.sampleRate });
  write("");
  words.placeholder = "Speak now…";
  show("hearing", "Stop", "Listening. Your voice stays on your device.");
}

function close(one) {
  one.stream?.getTracks().forEach(track => track.stop());
  one.context?.close();
}

function silence() {
  if (sound) close(sound);
  sound = undefined;
}

function stop() {
  silence();
  worker.postMessage({ stop: true });
  show("ending", "Speak");
}

function finished() {
  words.placeholder = PLACE;
  if (!words.value) return show("idle", "Speak", "I heard no words. Try again, a little closer to the microphone.");
  show("idle", "Speak", "Bolo does this in every app on your computer. ");
  const copy = document.createElement("button");
  copy.type = "button";
  copy.textContent = "Copy the words";
  copy.onclick = async () => {
    try {
      await navigator.clipboard.writeText(words.value);
      copy.textContent = "Copied";
    } catch {
      words.select();
    }
  };
  note.append(copy);
}

speak.onclick = () => {
  const state = field.dataset.state;
  if (state === "hearing") stop();
  else if (state === "loading") failed("Stopped.");
  else if (state === "idle") ready ? hear() : load(true);
};
words.onclick = () => {
  if (field.dataset.state === "idle" && !words.value) speak.click();
};

// The languages. The first choice is the one from last time, or that of the
// browser; in Bangladesh, where most browsers are in English, it is Bangla.
function guess() {
  let old;
  try { old = localStorage.getItem(CHOICE); } catch {}
  const here = Intl.DateTimeFormat().resolvedOptions().timeZone === "Asia/Dhaka" ? ["bn"] : [];
  for (const want of [old, ...here, ...navigator.languages]) {
    const found = list.languages.find(one => one.code === want)
      ?? list.languages.find(one => want && one.code.split(/[-_]/)[0] === want.split("-")[0]);
    if (found) return found.code;
  }
  return "en";
}
fetch("/languages.json").then(answer => answer.json()).then(all => {
  list = all;
  language.replaceChildren(...list.languages.map(one =>
    new Option(one.own === one.name ? one.name : `${one.name} · ${one.own}`, one.code)));
  language.value = guess();
  $("choose").hidden = false;
  invite();
  tiles(false);
}).catch(() => show("idle", "Try it", "The languages did not load. Please open the page again."));
language.onchange = () => {
  try { localStorage.setItem(CHOICE, language.value); } catch {}
  failed("");
  write("");
  invite();
  // It comes at once. With the arrow keys one passes others on the way.
  clearTimeout(soon);
  soon = setTimeout(() => {
    if (!worker) load(false);
  }, 700);
};

// Nobody is looking: the microphone does not stay open.
document.addEventListener("visibilitychange", () => {
  if (document.hidden && field.dataset.state === "hearing") stop();
});

// The download for this computer comes first.
const system = /Windows/.test(navigator.userAgent) ? "windows" : "mac";
const other = system === "mac" ? "windows" : "mac";
const FILES = { mac: ["/download/Bolo.dmg", "macOS"], windows: ["/download/Bolo-Setup.exe", "Windows"] };
for (const link of document.querySelectorAll("[data-get]")) {
  link.dataset.for = link.dataset.get === "second" ? other : system;
  const [file, name] = FILES[link.dataset.for];
  link.href = file;
  if (link.dataset.get !== "short") link.textContent = `Download for ${name}`;
}
if (system === "windows") {
  for (const one of document.querySelectorAll("[data-windows]")) one.textContent = one.dataset.windows;
}
const OPEN = {
  mac: "Drag Bolo to Applications and open it. The first time, macOS blocks it, because Apple has not checked it: allow it in System Settings, Privacy & Security, Open Anyway. Then look for its icon in the menu bar.",
  windows: "Open Bolo-Setup.exe. If Windows shows a blue warning, because the file is not signed: More info, Run anyway. Then look for its icon near the clock.",
};
for (const link of document.querySelectorAll("a[data-for]")) {
  link.addEventListener("click", () => {
    $("open").firstElementChild.textContent = OPEN[link.dataset.for];
    $("open").hidden = false;
  });
}
$("open").lastElementChild.onclick = () => { $("open").hidden = true; };

const moved = () => $("bar").classList.toggle("down", scrollY > 260);
addEventListener("scroll", moved, { passive: true });
moved();

// All languages: a click on one makes it the language to try.
const FIRST = ["bn", "en", "hi-Deva", "ar", "es", "fr", "zh-Hans", "ur", "pt", "ru", "ja", "de", "id", "tr", "ko", "ta"];
function tiles(all) {
  const first = FIRST.map(code => list.languages.find(one => one.code === code)).filter(Boolean);
  const rest = all ? list.languages.filter(one => !first.includes(one)) : [];
  $("tiles").replaceChildren(...[...first, ...rest].map(one => {
    const tile = document.createElement("button"), own = document.createElement("b"), name = document.createElement("span");
    tile.type = "button";
    tile.title = `Try ${one.name}`;
    own.textContent = one.own;
    own.lang = one.code.split(/[-_]/)[0];
    own.dir = "auto";
    own.classList.toggle("long", one.own.length > 11);
    name.textContent = one.name;
    tile.append(own, name);
    tile.onclick = () => {
      language.value = one.code;
      language.onchange();
      scrollTo({ top: 0 });
    };
    return tile;
  }));
  $("all").textContent = `Show all ${list.languages.length}`;
  $("all").hidden = all;
}
$("all").onclick = () => tiles(true);

for (const button of $("shots").children) {
  button.onclick = () => {
    $("stage").dataset.shot = button.dataset.shot;
    for (const one of $("shots").children) one.setAttribute("aria-pressed", one === button);
  };
}
