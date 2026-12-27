#!/usr/bin/env python3
"""Checks that the Quran Foundation key in QF_CLIENT_ID and QF_CLIENT_SECRET works.

Prints only statuses, counts and sizes: the logs of this repository are public, and Quran
Foundation content must not be published in them.
"""
import base64, json, os, sys, urllib.error, urllib.parse, urllib.request

AUTH = "https://oauth2.quran.foundation/oauth2/token"
API = "https://apis.quran.foundation/content/api/v4"
FONT = "https://verses.quran.foundation/fonts/quran/hafs/{}/ttf/p{}.ttf"
client, secret = os.environ.get("QF_CLIENT_ID", "").strip(), os.environ.get("QF_CLIENT_SECRET", "").strip()
if not client or not secret:
    sys.exit("QF_CLIENT_ID or QF_CLIENT_SECRET is empty")

def fetch(url, headers={}, data=None):
    request = urllib.request.Request(url, data, {"User-Agent": "rquran", **headers})
    try:
        with urllib.request.urlopen(request, timeout=60) as r:
            return r.status, r.read()
    except urllib.error.HTTPError as e:
        return e.code, e.read()

basic = base64.b64encode(f"{client}:{secret}".encode()).decode()
status, body = fetch(AUTH, {"Authorization": f"Basic {basic}", "Content-Type": "application/x-www-form-urlencoded"},
                     urllib.parse.urlencode({"grant_type": "client_credentials", "scope": "content"}).encode())
if status != 200:
    sys.exit(f"token: HTTP {status}, {json.loads(body or b'{}').get('error', 'unknown error')}")
token = json.loads(body)
print("token: ok, scope:", token.get("scope"))
headers = {"x-auth-token": token["access_token"], "x-client-id": client}

def check(name, path, key):
    status, body = fetch(API + path, headers)
    found = json.loads(body).get(key) if status == 200 else None
    print(f"{name}: HTTP {status}, {len(found) if found is not None else 0} items")
    return found or []

check("chapters", "/chapters", "chapters")
verses = check("page 2 layout", "/verses/by_page/2?words=true&word_fields=code_v2,line_number,page_number&mushaf=1", "verses")
print("words with glyph codes:", sum(1 for v in verses for w in v.get("words", []) if w.get("code_v2")))
reciters = check("recitations", "/resources/recitations", "recitations")
if reciters:
    check("audio of surah 1", f"/recitations/{reciters[0]['id']}/by_chapter/1", "audio_files")
for version in ("v1", "v2"):
    sizes = []
    for page in (1, 2, 300):
        status, body = fetch(FONT.format(version, page))
        sizes.append(len(body) if status == 200 else f"HTTP {status}")
    print(f"font {version}, pages 1, 2, 300 (bytes):", sizes)
