# Ruztpi Al-Qur'an (`rquran`)

Pembaca Al-Qur'an ringan untuk Raspberry Pi 1 (X11, tanpa internet).

- 114 surah, loncat ke juz atau ayat (`2:255`, `al baqarah 255`)
- Terjemahan Indonesia atau Inggris, bisa disembunyikan
- Cari kata di terjemahan
- Penanda ayat dan posisi baca terakhir
- Salin ayat, ukuran huruf Arab, mode malam, layar penuh

Perlu `font-dejavu` untuk teks antarmuka. Huruf Arab sudah ada di dalam program.

## Pintasan

| Tombol | Fungsi |
|---|---|
| Ctrl+F atau `/` | cari atau lompat |
| Ctrl+PgUp, Ctrl+PgDn | surah sebelumnya, berikutnya |
| Panah, PgUp, PgDn, Spasi, Home, End | gulir |
| B | tandai ayat |
| Ctrl+C | salin ayat |
| + dan - | ukuran huruf Arab |
| M, F11, Q | mode malam, layar penuh, keluar |

## Sumber data

| Isi | Sumber | Status |
|---|---|---|
| Teks Arab | [Tanzil](https://tanzil.net) Uthmani 1.0.2, CC BY 3.0, lewat paket npm `open-quran-view` | **Belum dicocokkan** dengan unduhan resmi; belum memuat tanda waqaf |
| Terjemahan Indonesia | Kementerian Agama RI, lewat paket npm `quran-json` (dari quranenc.com) | Ketentuan **belum dicek** |
| Terjemahan Inggris | Saheeh International, lewat `quran-json` | Ketentuan **belum dicek** |
| Huruf | [Amiri Quran](https://github.com/aliftype/amiri), SIL OFL | `assets/AmiriQuran-OFL.txt` |

Jangan dirilis sebelum baris bertanda **belum** selesai. `tools/make-data.py` membuat ulang `data/`.

## Membangun

    cargo test
    sh armv6/build-armv6-musl.sh
