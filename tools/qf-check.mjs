// Runs the proxy against the real API. Prints only counts and statuses, because these logs
// are public and Quran Foundation content must not be published in them.
import worker from "../worker/src/index.js";

const call = async (path) => {
  const reply = await worker.fetch(new Request("https://proxy.test" + path), process.env);
  if (!reply.ok) throw new Error(`${path}: HTTP ${reply.status} ${await reply.text()}`);
  return reply.json();
};

for (const n of [1, 2, 50, 604]) {
  const page = await call(`/v1/page/${n}`);
  const words = page.lines.flatMap((l) => l.words);
  const codes = words.map((w) => w[0]);
  console.log(`page ${n}: ${page.starts.length} verses, lines ${page.lines.map((l) => l.line)}, ` +
    `${words.length} words, ${codes.filter(Boolean).length} with glyphs, longest ${Math.max(...codes.map((c) => c.length))}`);
}
const { recitations } = await call("/v1/recitations");
console.log("reciters:", recitations.length);
const { files } = await call(`/v1/audio/${recitations[0].id}/2`);
console.log("audio files of surah 2:", files.length);
const audio = await fetch(files[0].url, { method: "HEAD" });
console.log("first audio file: HTTP", audio.status, audio.headers.get("content-type"), audio.headers.get("content-length"));
