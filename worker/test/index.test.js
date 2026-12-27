import assert from "node:assert/strict";
import { test } from "node:test";
import worker from "../src/index.js";

const env = { QF_CLIENT_ID: "id", QF_CLIENT_SECRET: "secret" };
const call = (path, method = "GET") => worker.fetch(new Request("https://proxy.test" + path, { method }), env);

test("words are grouped by line in reading order", async () => {
  const word = (code_v1, line_number) => ({ code_v1, line_number });
  const verses = [
    { verse_key: "2:1", words: [word("a", 3), word("b", 3)] },
    { verse_key: "2:2", words: [word("c", 3), word("d", 4)] },
  ];
  globalThis.fetch = async (url) =>
    Response.json(String(url).includes("oauth2") ? { access_token: "t", expires_in: 3600 } : { verses });
  const page = await (await call("/v1/page/2")).json();
  assert.deepEqual(page.lines.map((l) => [l.line, l.words.map((w) => w[0]).join("")]), [[3, "abc"], [4, "d"]]);
  assert.deepEqual(page.starts, [{ surah: 2, ayah: 1, line: 3 }, { surah: 2, ayah: 2, line: 3 }]);
});

test("only the three kinds of request are passed on", async () => {
  globalThis.fetch = async () => assert.fail("the API must not be asked");
  for (const path of ["/", "/v1/page/0", "/v1/page/605", "/v1/page/1/x", "/v1/audio/1/115", "/v1/audio/x/1", "/v2/page/1"]) {
    assert.equal((await call(path)).status, 404, path);
  }
  assert.equal((await call("/v1/page/1", "POST")).status, 405);
});

test("lists are read to their end and audio addresses are completed", async () => {
  globalThis.fetch = async (url) => {
    if (String(url).includes("oauth2")) return Response.json({ access_token: "t", expires_in: 3600 });
    const page = Number(new URL(url).searchParams.get("page"));
    return Response.json({
      audio_files: [{ verse_key: `1:${page}`, url: `Alafasy/mp3/00100${page}.mp3` }],
      pagination: { next_page: page < 3 ? page + 1 : null },
    });
  };
  const body = await (await call("/v1/audio/7/1")).json();
  assert.equal(body.files.length, 3);
  assert.equal(body.files[2].url, "https://verses.quran.foundation/Alafasy/mp3/001003.mp3");
});
