# Ruztpi Al-Qur'an (`rquran`)

Pembaca Al-Qur'an ringan untuk Raspberry Pi 1 (X11, tanpa internet).

- 114 surah, loncat ke juz atau ayat (`2:255`, `al baqarah 255`)
- Terjemahan Indonesia atau Inggris dengan catatan kaki, bisa disembunyikan
- Cari kata di terjemahan
- Penanda ayat dan posisi baca terakhir
- Salin ayat, ukuran huruf Arab, mode malam, layar penuh

- Mode halaman mushaf Madinah (font QCF V1) dan murattal per ayat, diunduh saat diminta

Mode mushaf dan audio perlu internet saat pertama dipakai, serta `curl` dan `mpg123`. Isinya dari
Quran Foundation dan tidak disertakan dalam program atau paket. Server perantaranya ada di
`worker/`; alamatnya bisa diganti lewat `~/.config/rquran/server` atau `RQURAN_SERVER`.

Perlu `font-dejavu` untuk teks antarmuka. Huruf Arab sudah ada di dalam program.

## Pintasan

| Tombol | Fungsi |
|---|---|
| Ctrl+F atau `/` | cari atau lompat |
| Ctrl+PgUp, Ctrl+PgDn | surah (atau halaman mushaf) sebelumnya, berikutnya |
| U | halaman mushaf |
| Kiri, Kanan | di mode mushaf: halaman berikutnya, sebelumnya |
| P, S, R | putar dari ayat terpilih, berhenti, ganti qari |
| Panah, PgUp, PgDn, Spasi, Home, End | gulir |
| B | tandai ayat |
| Ctrl+C | salin ayat |
| + dan - | ukuran huruf Arab |
| M, F11, Q | mode malam, layar penuh, keluar |

## Sumber data

| Isi | Sumber | Ketentuan |
|---|---|---|
| Teks Arab | [Tanzil](https://tanzil.net) Uthmani 1.1 | CC BY 3.0, disalin apa adanya, dengan tautan ke tanzil.net |
| Terjemahan Indonesia | Kementerian Agama RI, [QuranEnc.com](https://quranenc.com) v1.0.1 | boleh diterbitkan ulang tanpa perubahan, dengan sumber dan nomor versi |
| Terjemahan Inggris | Saheeh International, QuranEnc.com v1.1.2 | sama |
| Nama surah | paket npm `quran-json` 3.1.2 | CC BY 4.0 |
| Huruf | [Amiri Quran](https://github.com/aliftype/amiri) | SIL OFL, `assets/AmiriQuran-OFL.txt` |

Berkas di `data/` persis seperti yang diunduh, termasuk catatan kaki dan pemberitahuannya.
`tools/fetch-data.sh` mengunduhnya lagi.

## Membangun

    cargo test
    sh armv6/build-armv6-musl.sh
