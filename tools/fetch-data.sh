#!/bin/sh
# Downloads the text and the translations again, from their publishers. The files are stored
# exactly as received: neither Tanzil nor QuranEnc allows changes.
# data/surah.txt (names of the surahs) comes from the npm package quran-json 3.1.2.
set -eu
cd "$(dirname "$0")/../data"
curl -fsS -o quran-uthmani.txt "https://tanzil.net/pub/download/index.php?quranType=uthmani&marks=true&sajdah=true&rub=true&tatweel=true&outType=txt-2&agree=true"
for t in indonesian_affairs/1.0.1 english_saheeh/1.1.2; do
    curl -fsS -o "${t%/*}.csv" "https://quranenc.com/downloads/csv/${t%/*}_v${t#*/}-csv.1.csv"
done
