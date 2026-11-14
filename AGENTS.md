# AGENTS.md — Panduan Coding Agent untuk Termora

Dokumen ini menetapkan cara kerja, batas arsitektur, standar kualitas, dan workflow yang wajib diikuti oleh AI coding agent maupun kontributor manusia ketika mengembangkan Termora.

Berlaku untuk seluruh repository, kecuali ada `AGENTS.md` yang lebih spesifik di direktori turunan. Jika instruksi lokal bertentangan dengan dokumen ini, jelaskan konflik tersebut dan ikuti instruksi yang paling spesifik selama tidak merusak prinsip keselamatan dan arsitektur proyek.

## 1. Identitas dan tujuan proyek

**Nama:** Termora  
**Produk:** Linux terminal emulator  
**Bahasa utama:** Rust  
**Tagline:** *Forge your workflow. Expand your terminal.*

Termora adalah terminal emulator desktop Linux yang berdiri sendiri. Fokus utamanya adalah menyediakan lingkungan terminal yang benar, kompatibel, responsif, aman, dan dapat diperluas.

Dalam jangka panjang, Termora dapat menjadi fondasi integrasi bagi aplikasi TUI lain, terutama terminal-based file manager. Namun, file manager **bukan bagian dari ruang lingkup implementasi awal** dan tidak boleh menggeser prioritas pembangunan terminal emulator.

### Prioritas utama

1. Terminal emulation dan kompatibilitas aplikasi CLI interaktif.
2. PTY dan lifecycle proses shell yang benar.
3. Input, output, resize, scrollback, dan rendering.
4. Integrasi desktop Linux, termasuk clipboard dan drag and drop.
5. Dukungan graphics protocol secara bertahap.
6. API/IPC untuk integrasi eksternal setelah kebutuhan konkretnya jelas.

### Bukan tujuan tahap awal

- Membuat file manager lengkap.
- Membuat shell baru.
- Mengimplementasikan parser VT/ANSI dari nol tanpa alasan teknis kuat.
- Mendukung semua graphics protocol sekaligus.
- Menambahkan plugin system atau IPC generik sebelum ada use case yang tervalidasi.
- Mengklaim kompatibilitas penuh hanya berdasarkan keberhasilan menjalankan perintah sederhana.

## 2. Sumber kebenaran dan urutan membaca

Sebelum mengubah kode:

1. Baca `DESIGN.md` untuk memahami arsitektur dan batas proyek.
2. Baca `README.md` untuk cara build, menjalankan, dan status implementasi terbaru.
3. Periksa `docs/architecture/` dan `docs/decisions/` jika tersedia.
4. Periksa `Cargo.toml`, struktur workspace, serta implementasi yang sudah ada.
5. Periksa issue, task, atau permintaan perubahan yang sedang dikerjakan.

Jangan berasumsi struktur repository sesuai contoh dalam dokumen. Kondisi repository yang aktual lebih penting daripada struktur hipotetis. Jika implementasi sudah berubah dari `DESIGN.md`, tentukan apakah kode atau dokumennya yang perlu diperbarui; jangan diam-diam membuat dua sumber kebenaran.

## 3. Aturan sebelum mulai mengerjakan task

Untuk setiap task:

1. Nyatakan pemahaman singkat tentang tujuan dan batas perubahan.
2. Inspeksi file dan modul yang relevan sebelum mengedit.
3. Identifikasi dependency, API, dan komponen yang terdampak.
4. Periksa apakah ada perubahan arsitektur yang memerlukan ADR.
5. Buat rencana kecil yang dapat diverifikasi.
6. Implementasikan hanya ruang lingkup yang diminta.

Jangan menulis ulang modul atau melakukan refactor luas apabila perubahan lokal sudah cukup. Jangan menghapus kode, konfigurasi, atau test hanya untuk membuat build lulus tanpa memahami dampaknya.

Jika persyaratan tidak lengkap, gunakan asumsi paling konservatif, dokumentasikan asumsi tersebut, dan jangan membuat keputusan permanen yang sulit dibatalkan.

## 4. Prinsip arsitektur

### 4.1 Separation of concerns

Pisahkan tanggung jawab berikut secara konseptual:

- **Application:** lifecycle aplikasi, window, konfigurasi, dan koordinasi sesi.
- **Terminal session:** menggabungkan terminal state, PTY, dan komunikasi I/O.
- **Terminal engine:** memproses byte stream dan memelihara state terminal.
- **PTY/process:** membuat PTY, menjalankan shell, mengelola proses, resize, dan cleanup.
- **Input:** mengubah event keyboard/mouse menjadi input terminal.
- **Rendering:** menggambar state terminal; bukan tempat untuk mem-parsing protokol terminal.
- **Desktop integration:** clipboard, drag and drop, URI, dan integrasi platform.
- **Configuration:** parsing, validasi, default, dan migrasi konfigurasi.

Jangan biarkan GTK widget mengelola lifecycle child process secara langsung. Jangan biarkan PTY backend menggambar UI. Jangan membiarkan renderer menjadi pemilik parser terminal.

### 4.2 Dependency direction

Arah dependency harus mengarah ke abstraksi/domain yang stabil, bukan membuat core bergantung pada detail GUI.

Aturan umum:

- Terminal core tidak bergantung pada GTK.
- PTY backend tidak bergantung pada widget GUI.
- Renderer membaca state atau snapshot yang disediakan terminal session/engine.
- Desktop integration mengirim event melalui boundary yang jelas.
- Application layer boleh mengoordinasikan komponen, tetapi tidak boleh mengambil alih seluruh tanggung jawabnya.
- Hindari circular dependency antar-module atau antar-crate.

Jangan membuat crate terpisah hanya demi terlihat modular. Mulailah dengan batas modul yang jelas; pisahkan menjadi crate ketika ada alasan kuat seperti reuse, isolasi dependency, ownership tim, atau kebutuhan build/test.

### 4.3 SOLID dalam paradigma Rust

Terapkan SOLID secara proporsional dan idiomatic Rust.

- **SRP:** struct, fungsi, dan modul memiliki satu alasan utama untuk berubah.
- **OCP:** perilaku yang memang perlu diperluas dapat menggunakan traits, enums, composition, atau registries yang terkontrol.
- **LSP:** implementasi trait mempertahankan kontrak perilaku, error semantics, dan invariant.
- **ISP:** trait kecil dan berorientasi kapabilitas; hindari interface besar yang memaksa implementasi tidak relevan.
- **DIP:** komponen tingkat tinggi bergantung pada kontrak yang stabil apabila abstraction tersebut memberi manfaat nyata.

Jangan menerapkan SOLID secara mekanis. Hindari trait satu-metode yang tidak memberi fleksibilitas, factory berlapis tanpa kebutuhan, dynamic dispatch tanpa alasan, dan dependency injection yang hanya menambah kompleksitas.

### 4.4 Prinsip pendukung

- **KISS:** pilih desain paling sederhana yang memenuhi kebutuhan.
- **DRY:** hindari duplikasi logika, tetapi jangan membuat abstraction terlalu dini.
- **YAGNI:** jangan membangun fitur masa depan sebelum ada kebutuhan dan prioritasnya.
- **High cohesion, low coupling:** kelompokkan fungsi yang saling berkaitan dan batasi ketergantungan silang.
- **Explicit over implicit:** state, error, dependency, dan side effect harus mudah ditelusuri.

## 5. Aturan khusus terminal emulator

### 5.1 Terminal engine dan protokol

- Gunakan terminal engine/library yang telah dievaluasi apabila lebih aman daripada menulis parser sendiri.
- Bungkus dependency terminal engine di belakang boundary internal agar detail library tidak menyebar ke seluruh aplikasi.
- Jangan menganggap ANSI sederhana sama dengan kompatibilitas VT/xterm.
- Pertahankan pemrosesan byte stream secara incremental; satu escape sequence dapat terpecah di beberapa pembacaan PTY.
- Tangani state terminal, cursor, attributes, scrollback, alternate screen, modes, dan resize sesuai kemampuan engine yang dipilih.
- Jangan mengiklankan dukungan protocol yang belum diuji.
- Jangan menetapkan nilai `TERM` atau `COLORTERM` yang menjanjikan capability yang belum benar-benar tersedia. Terminfo/capability harus sesuai dengan implementasi aktual.

### 5.2 PTY dan proses shell

- PTY adalah boundary I/O antara aplikasi dan proses terminal, bukan sekadar pipe biasa.
- Pastikan ukuran PTY awal sesuai ukuran grid terminal.
- Perubahan ukuran harus diteruskan ke PTY dengan mekanisme platform yang benar.
- Kelola child process, exit status, signal, file descriptor, dan cleanup secara eksplisit.
- Hindari orphan process dan resource leak.
- Jangan memblokir GTK main thread dengan operasi blocking yang tidak terbatas.
- Gunakan worker/thread atau async runtime hanya setelah pola I/O dan integrasinya dirancang dengan jelas.
- Terapkan backpressure atau pembatasan buffer jika diperlukan agar output besar tidak menghabiskan memori.

### 5.3 UI dan threading

- Operasi UI GTK harus berlangsung pada thread utama sesuai aturan GTK.
- Jangan mengakses widget GTK sembarangan dari worker thread.
- Worker I/O mengirim data/event melalui channel atau mekanisme thread-safe yang sesuai.
- Batch output dan invalidation rendering secara wajar agar output cepat tidak membanjiri event loop.
- Pisahkan event input pengguna, output PTY, perubahan ukuran, dan lifecycle proses.

### 5.4 Input dan keyboard

- Bedakan key event desktop dari byte sequence terminal.
- Perhatikan modifier keys, key repeat, keypad, function keys, mouse reporting, dan terminal modes.
- Jangan mengasumsikan semua aplikasi menggunakan mode input yang sama.
- Uji input pada shell interaktif dan aplikasi seperti Vim/Neovim serta Tmux.

### 5.5 Drag and drop file

Drag and drop adalah integrasi desktop. File drop **tidak boleh otomatis menjalankan perintah**.

Mode shell:

- Terima file/URI melalui API GTK/GDK yang sesuai dengan versi dependency.
- Parse URI secara benar, termasuk percent-encoding dan karakter Unicode.
- Validasi dan normalisasi sesuai kebutuhan; jangan mengikuti symlink atau melakukan filesystem mutation tanpa permintaan eksplisit.
- Masukkan representasi path ke input shell sebagai teks yang aman, bukan sebagai command yang dieksekusi.
- Gunakan escaping/quoting yang sesuai dengan shell target. Jangan menganggap satu strategi telah terbukti kompatibel untuk semua shell tanpa test.
- Uji nama file dengan spasi, apostrof, backslash, Unicode, karakter shell khusus, dan newline.
- Jangan membangun command string lalu memanggil shell untuk mengeksekusinya.

Mode integrasi aplikasi:

- Aplikasi TUI generik tidak otomatis menerima native file-drop event hanya karena berjalan di dalam terminal.
- Jangan menyuntikkan path ke stdin aplikasi yang sedang berjalan tanpa kontrak eksplisit.
- Integrasi khusus Termora dapat menggunakan IPC/API di masa depan setelah use case dan protokolnya dirancang.

### 5.6 Image dan video

- Bedakan file path yang di-drop dengan graphics protocol yang dikirim aplikasi melalui PTY.
- Dukungan Kitty Graphics Protocol, Sixel, atau iTerm2 image protocol harus mengikuti spesifikasi dan test masing-masing.
- Jangan mengklaim video playback sebagai kemampuan terminal standar.
- Video thumbnail/preview melalui FFmpeg merupakan fitur aplikasi tambahan dan bukan persyaratan terminal core.
- Batasi ukuran payload, dimensi gambar, penggunaan memori, dan waktu decoding.

## 6. Aturan pemilihan dependency

Sebelum menambah dependency:

1. Jelaskan masalah yang diselesaikan.
2. Periksa dokumentasi dan API versi yang digunakan.
3. Periksa status pemeliharaan dan kompatibilitas.
4. Periksa lisensi dan dependency transitif yang relevan.
5. Bandingkan alternatif jika dependency berdampak besar pada arsitektur.
6. Pertimbangkan build complexity, binary size, platform support, dan security.
7. Catat keputusan signifikan dalam ADR.

Jangan menambah dependency untuk fungsi kecil yang mudah dan aman diimplementasikan dengan standard library atau dependency yang sudah ada.

Jangan mengubah versi dependency secara massal sebagai bagian dari task yang tidak berkaitan. Jangan menggunakan API yang diasumsikan ada; periksa dokumentasi atau source yang tersedia pada versi aktual di `Cargo.lock`.

## 7. Standar implementasi Rust

- Tulis Rust yang idiomatic dan mudah dibaca.
- Gunakan ownership dan borrowing untuk menghindari clone yang tidak perlu.
- Hindari `unsafe`; setiap penggunaan `unsafe` harus minimal, terisolasi, dan diberi alasan serta safety invariant yang jelas.
- Hindari `unwrap()` dan `expect()` pada jalur runtime aplikasi. Penggunaan pada test atau invariant yang benar-benar mustahil gagal dapat diterima dengan alasan yang jelas.
- Jangan menelan error dengan `let _ = ...` kecuali pengabaian memang disengaja dan dijelaskan.
- Gunakan error type yang sesuai pada boundary modul.
- Jangan menggunakan global mutable state tanpa alasan kuat.
- Beri nama yang menggambarkan domain dan perilaku.
- Buat fungsi tetap fokus; pecah fungsi besar ketika meningkatkan keterbacaan atau testability.
- Dokumentasikan public API dan invariant non-obvious.
- Hindari premature optimization; ukur sebelum mengoptimalkan.
- Jangan menambahkan `#[allow(...)]` secara luas untuk menyembunyikan warning.

## 8. Error handling, logging, dan observability

- Bedakan error yang dapat dipulihkan, error konfigurasi, error I/O, error proses, dan bug/invariant violation.
- Berikan konteks yang berguna saat meneruskan error.
- Jangan tampilkan stack trace atau detail internal yang membingungkan pengguna pada UI normal.
- Gunakan logging terstruktur bila tersedia.
- Jangan mencatat isi clipboard, input sensitif, atau data file pengguna tanpa alasan.
- Hindari logging per byte/per frame pada kondisi normal karena dapat merusak performa.
- Pastikan jalur shutdown tetap melakukan cleanup meskipun terjadi error.

## 9. Testing dan quality gates

Tambahkan test yang sesuai dengan behavior yang diubah.

Jenis test:

- Unit test untuk parsing konfigurasi, URI, escaping, state transition, dan utility.
- Integration test untuk PTY, shell, resize, dan lifecycle proses.
- Compatibility test untuk shell serta aplikasi terminal interaktif.
- Rendering test atau golden/snapshot test jika stabil dan bermanfaat.
- Performance benchmark untuk klaim performa.
- Security regression test untuk input dan file-drop edge cases.

Jalankan quality checks yang didukung workspace aktual. Periksa `cargo metadata` dan konfigurasi workspace sebelum mengasumsikan semua command/feature tersedia.

Perintah dasar yang umumnya diharapkan:

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo check --workspace --all-features
cargo test --workspace --all-features
```

Jika command gagal karena dependency sistem, environment, atau target yang tidak tersedia, laporkan penyebab secara spesifik. Jangan mengklaim test lulus jika belum dijalankan.

## 10. Dokumentasi dan Architecture Decision Records

Perbarui dokumentasi ketika perubahan memengaruhi:

- Arsitektur atau dependency direction.
- Konfigurasi dan default.
- Public API atau IPC.
- Behavior terminal yang terlihat pengguna.
- Instalasi/build requirements.
- Security assumptions.
- Git workflow atau release process.

Buat ADR untuk keputusan yang signifikan atau sulit dibatalkan. Minimal gunakan format:

```markdown
# ADR-NNN: Judul keputusan

- Status: Proposed | Accepted | Superseded | Deprecated
- Tanggal: YYYY-MM-DD

## Context

## Decision

## Alternatives considered

## Consequences

## References
```

Jangan mengubah keputusan Accepted secara diam-diam. Buat ADR baru yang menggantikan keputusan sebelumnya.

## 11. Git workflow

Gunakan workflow yang konsisten. Untuk pengembangan solo, workflow boleh disederhanakan tetapi pemeriksaan kualitas tetap wajib.

### Branches

- `main`: kode stabil dan titik rilis.
- `develop`: integrasi pengembangan bila model Gitflow digunakan.
- `feature/<scope>`: fitur.
- `fix/<scope>`: bug fix.
- `refactor/<scope>`: refactor.
- `docs/<scope>`: dokumentasi.
- `test/<scope>`: pengujian.
- `release/<version>`: persiapan rilis.
- `hotfix/<scope>`: perbaikan mendesak pada rilis.

Untuk repository solo yang belum membutuhkan `develop`, boleh memakai trunk-based workflow dengan branch pendek dari `main`. Pilih satu model dan dokumentasikan; jangan mencampur model secara acak.

### Conventional Commits

Gunakan format:

```text
<type>(<scope>): <description>
```

Type yang dianjurkan: `feat`, `fix`, `refactor`, `docs`, `test`, `perf`, `build`, `ci`, `style`, `chore`, dan `revert`.

Contoh:

```text
feat(pty): spawn configured login shell
fix(renderer): preserve wide unicode cell alignment
refactor(input): separate key mapping from event dispatch
test(terminal): cover alternate screen transitions
docs(architecture): describe PTY lifecycle
ci: add Rust workspace checks
```

Commit harus fokus pada satu perubahan logis. Hindari pesan seperti `update`, `fix bug`, atau `changes`.

### Pull request dan merge

- PR harus menjelaskan tujuan, perubahan, dampak arsitektur, test, dan dokumentasi.
- Untuk tim, minta minimal satu approval sebelum merge.
- Untuk solo, lakukan self-review dan pastikan seluruh checks lulus.
- Jangan merge ketika CI gagal atau hasil test belum diketahui.
- Gunakan merge strategy secara konsisten.
- Jangan force-push branch bersama tanpa koordinasi.
- Jangan menulis ulang history `main`.

### Release

Gunakan Semantic Versioning (`MAJOR.MINOR.PATCH`) ketika proyek mulai merilis versi.

Setiap release harus menyertakan tag, release notes, changelog, build/test status, known limitations, dan instruksi instalasi. Jangan menyebut build sebagai stable release sebelum acceptance criteria rilis terpenuhi.

## 12. Definisi selesai (Definition of Done)

Sebuah task dinyatakan selesai hanya jika seluruh poin yang relevan terpenuhi:

- [ ] Perubahan memenuhi scope dan acceptance criteria.
- [ ] Tidak melanggar dependency direction tanpa alasan yang terdokumentasi.
- [ ] SOLID dan prinsip desain dievaluasi secara proporsional.
- [ ] Error handling dan cleanup sudah ditinjau.
- [ ] Test yang relevan ditambahkan atau diperbarui.
- [ ] Formatting, lint, check, dan test yang tersedia telah dijalankan.
- [ ] Dokumentasi diperbarui jika behavior atau arsitektur berubah.
- [ ] Tidak ada placeholder atau mock yang diklaim sebagai implementasi selesai.
- [ ] Tidak ada secret, file build, atau file sementara yang masuk commit.
- [ ] Commit/PR mengikuti workflow repository.
- [ ] Hasil yang belum diverifikasi dinyatakan secara jujur.

## 13. Format laporan setelah mengerjakan task

Setelah perubahan, laporkan secara ringkas:

1. **Ringkasan:** apa yang berubah.
2. **File:** file yang dibuat/diubah.
3. **Keputusan:** keputusan teknis penting dan alasannya.
4. **Validasi:** command test/check yang benar-benar dijalankan beserta hasilnya.
5. **Batasan:** hal yang belum dikerjakan atau belum dapat diverifikasi.
6. **Git:** branch/commit yang dibuat, jika memang dilakukan.

Jangan mengklaim file telah di-commit, test telah lulus, atau fitur telah berjalan jika tindakan tersebut belum benar-benar dilakukan.

---

**Prinsip paling penting:** bangun Termora sebagai terminal emulator yang benar dan independen terlebih dahulu. Jaga arsitektur tetap modular tanpa overengineering, utamakan kompatibilitas dan keamanan, serta buktikan setiap klaim melalui implementasi dan pengujian.
