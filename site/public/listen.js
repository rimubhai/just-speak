// Away from the page: brings a language, keeps it for the next time, and turns
// sound into words. The sound goes nowhere else.
const KEPT = "bolo-languages";
let voice, code;

class Download extends Error {}

/** One file, from last time or from the internet, unpacked. */
async function bring(shelf, file, more) {
  let packed = await shelf?.match(file.url).then(old => old?.arrayBuffer());
  if (packed?.byteLength === file.size) {
    more(file.size);
  } else {
    packed = new Uint8Array(file.size);
    let at = 0;
    try {
      const answer = await fetch(file.url, { referrerPolicy: "no-referrer" });
      if (!answer.ok) throw new Error(answer.status);
      const reader = answer.body.getReader();
      for (let next; !(next = await reader.read()).done; at += next.value.length) {
        packed.set(next.value, at);
        more(next.value.length);
      }
      const sum = new Uint8Array(await crypto.subtle.digest("SHA-256", packed));
      if (at !== file.size || hex(sum) !== file.sum) throw new Error("not the right file");
    } catch (error) {
      throw new Download(file.url, { cause: error });
    }
    // No room to keep it is no reason to stop.
    await shelf?.put(file.url, new Response(packed)).catch(() => {});
  }
  const unpacked = new Response(packed).body.pipeThrough(new DecompressionStream("gzip"));
  return new Uint8Array(await new Response(unpacked).arrayBuffer());
}

const hex = bytes => Array.from(bytes, one => one.toString(16).padStart(2, "0")).join("");

/** Puts bytes into the engine's memory while `use` works with them. */
function lend(bytes, use) {
  const count = Math.ceil(bytes.byteLength / 4);
  const at = voice.room(count);
  new Uint8Array(voice.memory.buffer, at, bytes.byteLength)
    .set(new Uint8Array(bytes.buffer, bytes.byteOffset, bytes.byteLength));
  try {
    return use(at);
  } finally {
    voice.leave(at, count);
  }
}

async function load(files) {
  const shelf = await self.caches?.open(KEPT).catch(() => undefined);
  // The model of the older page.
  self.caches?.delete("bolo-model").catch(() => {});

  const all = files.reduce((sum, file) => sum + file.size, 0);
  let done = 0, told = 0;
  const more = count => {
    done += count;
    if (done === all || Date.now() - told > 100) {
      told = Date.now();
      postMessage({ done, all });
    }
  };
  const engine = fetch("/voice.wasm").then(answer => {
    if (!answer.ok) throw new Error(answer.status);
    return answer.arrayBuffer();
  }).catch(error => {
    throw new Download("/voice.wasm", { cause: error });
  });
  const [bytes, asr, quiet] = await Promise.all([engine, ...files.map(file => bring(shelf, file, more))]);
  const { instance } = await WebAssembly.instantiate(bytes, { env: { now: () => performance.now() / 1000 } });
  voice = instance.exports;
  if (!lend(asr, a => lend(quiet, b => voice.load(a, asr.length, b, quiet.length)))) throw new Error("cannot be read");
}

function words() {
  const size = voice.words();
  return new TextDecoder().decode(new Uint8Array(voice.memory.buffer, voice.words_at(), size));
}

let loading;
onmessage = async ({ data }) => {
  try {
    if (data.load) {
      code = new TextEncoder().encode(data.code);
      loading = load(data.load);
      await loading;
      postMessage({ ready: true });
      return;
    }
    await loading;
    if (data.start) {
      if (!lend(code, at => voice.start(at, code.length, data.rate))) throw new Error("cannot start");
    } else if (data.sound) {
      lend(data.sound, at => voice.hear(at, data.sound.length));
      postMessage({ words: words() });
    } else if (data.stop) {
      voice.end();
      postMessage({ words: words(), last: true });
    }
  } catch (error) {
    console.error(error);
    postMessage({ failed: error instanceof Download ? "download" : "start" });
  }
};
