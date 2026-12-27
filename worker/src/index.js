// Server perantara Ruztpi Al-Qur'an: memegang client secret Quran Foundation dan hanya
// meneruskan tiga hal yang dibutuhkan aplikasi di Pi.
//
//   GET /v1/page/{1..604}           susunan baris satu halaman mushaf (huruf QCF V1)
//   GET /v1/recitations             daftar qari
//   GET /v1/audio/{qari}/{1..114}   alamat berkas audio per ayat
//
// Secret Worker: QF_CLIENT_ID, QF_CLIENT_SECRET.

const AUTH = "https://oauth2.quran.foundation/oauth2/token";
const API = "https://apis.quran.foundation/content/api/v4";
const AUDIO = "https://verses.quran.foundation/";
const SCOPE = "content.quran.read content.audio.read";

let token = null;

async function accessToken(env) {
  if (token && token.expires > Date.now()) return token.value;
  const reply = await fetch(AUTH, {
    method: "POST",
    headers: {
      authorization: "Basic " + btoa(`${env.QF_CLIENT_ID.trim()}:${env.QF_CLIENT_SECRET.trim()}`),
      "content-type": "application/x-www-form-urlencoded",
    },
    body: new URLSearchParams({ grant_type: "client_credentials", scope: SCOPE }).toString(),
  });
  if (!reply.ok) throw new Error(`token: HTTP ${reply.status}`);
  const body = await reply.json();
  token = { value: body.access_token, expires: Date.now() + (body.expires_in - 60) * 1000 };
  return token.value;
}

async function get(env, path) {
  const reply = await fetch(API + path, {
    headers: { "x-auth-token": await accessToken(env), "x-client-id": env.QF_CLIENT_ID.trim() },
  });
  if (reply.status === 401) token = null;
  if (!reply.ok) throw new Error(`api: HTTP ${reply.status}`);
  return reply.json();
}

/** All items of a list the API hands out in pages. */
async function all(env, path, key) {
  const items = [];
  for (let page = 1; page; ) {
    const body = await get(env, `${path}${path.includes("?") ? "&" : "?"}per_page=50&page=${page}`);
    items.push(...body[key]);
    page = body.pagination?.next_page;
  }
  return items;
}

/** Lines of a page: the glyphs of each word, and where verses start. */
export function layout(page, verses) {
  const lines = new Map();
  const starts = [];
  for (const verse of verses) {
    const [surah, ayah] = verse.verse_key.split(":").map(Number);
    let first = true;
    for (const word of verse.words) {
      if (!lines.has(word.line_number)) lines.set(word.line_number, []);
      lines.get(word.line_number).push([word.code_v1, surah, ayah]);
      if (first) starts.push({ surah, ayah, line: word.line_number });
      first = false;
    }
  }
  return { page, starts, lines: [...lines].sort((a, b) => a[0] - b[0]).map(([line, words]) => ({ line, words })) };
}

const number = (text, max) => (/^[1-9]\d{0,3}$/.test(text) && Number(text) <= max ? Number(text) : null);

export async function route(path, env) {
  const [version, what, a, b, rest] = path.split("/").slice(1);
  if (version !== "v1" || rest !== undefined) return null;
  if (what === "page" && number(a, 604) && b === undefined) {
    const query = "words=true&word_fields=code_v1,line_number,page_number&mushaf=2";
    return layout(Number(a), await all(env, `/verses/by_page/${a}?${query}`, "verses"));
  }
  if (what === "recitations" && a === undefined) {
    const body = await get(env, "/resources/recitations");
    return { recitations: body.recitations.map((r) => ({ id: r.id, name: r.reciter_name, style: r.style })) };
  }
  if (what === "audio" && number(a, 1000) && number(b, 114)) {
    const files = await all(env, `/recitations/${a}/by_chapter/${b}`, "audio_files");
    return {
      files: files.map((f) => ({ verse: f.verse_key, url: new URL(f.url, AUDIO).href })),
    };
  }
  return null;
}

export default {
  async fetch(request, env) {
    if (request.method !== "GET") return new Response("method not allowed", { status: 405 });
    try {
      const body = await route(new URL(request.url).pathname, env);
      if (!body) return new Response("not found", { status: 404 });
      return Response.json(body, { headers: { "cache-control": "private, max-age=86400" } });
    } catch (error) {
      // The message names only the step and the status, never a key.
      return new Response(String(error.message), { status: 502 });
    }
  },
};
