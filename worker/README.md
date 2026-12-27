# rquran-proxy

Server perantara untuk mode mushaf dan audio Ruztpi Al-Qur'an (Cloudflare Workers).

Pasang: Cloudflare > Workers & Pages > Create > Import a repository > `oldraspi-quran`,
cabang `mushaf-quran-com`, root directory `worker`. Lalu di Settings > Variables and Secrets
tambahkan secret `QF_CLIENT_ID` dan `QF_CLIENT_SECRET`.

Isi dari Quran Foundation tidak disimpan di repositori ini dan tidak boleh dicetak ke log CI.
