# Termora — Design and Architecture

> **Status:** Draft / baseline architecture  
> **Product:** Linux Terminal Emulator  
> **Primary language:** Rust  
> **Tagline:** *Forge your workflow. Expand your terminal.*

Dokumen ini menjelaskan visi produk, kebutuhan utama, batas arsitektur, aliran data, prinsip desain, strategi integrasi desktop, risiko, dan tahapan pengembangan Termora.

Dokumen ini adalah baseline desain, bukan bukti bahwa seluruh fitur telah diimplementasikan. Pilihan teknologi yang berstatus **Proposed** atau **Needs evaluation** harus diverifikasi melalui prototype, dokumentasi versi aktual, test, dan Architecture Decision Record (ADR) sebelum dianggap final.

---

## 1. Product overview

Termora adalah terminal emulator desktop untuk Linux yang dibangun menggunakan Rust. Termora menyediakan lingkungan untuk menjalankan shell dan aplikasi CLI interaktif dengan integrasi desktop native, rendering yang responsif, serta arsitektur yang dapat diperluas.

Termora harus tetap berguna sebagai terminal emulator mandiri. Dalam jangka panjang, Termora dapat menyediakan integrasi bagi aplikasi eksternal, termasuk terminal-based file manager yang direncanakan sebagai produk lanjutan.

### 1.1 Product vision

Menyediakan terminal emulator Linux yang:

- Benar dalam mengemulasikan perilaku terminal, bukan sekadar menjalankan command.
- Kompatibel dengan shell dan aplikasi CLI interaktif yang umum.
- Responsif untuk output kecil maupun besar.
- Terintegrasi dengan desktop Linux, termasuk clipboard dan drag and drop.
- Mendukung graphics protocol secara bertahap dan teruji.
- Memiliki arsitektur modular, terdokumentasi, dan mudah dirawat.
- Dapat menjadi fondasi integrasi aplikasi lain tanpa mengikat terminal core pada satu aplikasi.

### 1.2 Target pengguna

- Pengguna Linux yang menggunakan shell dan CLI setiap hari.
- Developer yang menggunakan editor terminal, multiplexer, REPL, SSH, dan tool command-line.
- Pengguna yang membutuhkan integrasi desktop seperti drag and drop file.
- Kontributor yang ingin mengembangkan terminal emulator dengan codebase Rust yang terstruktur.

### 1.3 Unique product direction

Arah pembeda Termora adalah kombinasi terminal emulator desktop yang serius dengan integrasi file/desktop yang dirancang sebagai bagian arsitektur sejak awal.

Drag and drop bukan alasan untuk mengorbankan perilaku terminal standar. Dalam shell mode, file yang di-drop menjadi input path yang aman. Integrasi event native ke aplikasi TUI khusus memerlukan kontrak tambahan dan tidak boleh diasumsikan tersedia untuk semua program terminal.

---

## 2. Scope and boundaries

### 2.1 In scope

**Fondasi terminal**

- Membuat dan mengelola terminal session.
- Menjalankan shell melalui PTY.
- Membaca dan menulis stream PTY.
- Terminal emulation melalui engine yang dipilih.
- Keyboard dan mouse input sesuai terminal mode.
- Cursor, screen/grid state, scrollback, selection, dan resize.
- ANSI/VT behavior sesuai kemampuan engine.
- Unicode dan cell-width handling.

**Desktop application**

- Main window dan terminal viewport.
- Clipboard copy/paste.
- Drag and drop file/folder dari aplikasi desktop.
- Shell profiles dan working directory.
- Konfigurasi font, warna, dan perilaku terminal.
- Dukungan Wayland sebagai target utama dan X11 sebagai target kompatibilitas, setelah diverifikasi.

**Advanced capabilities, bertahap**

- Tabs dan split panes.
- Search scrollback.
- Hyperlink handling.
- Graphics protocols seperti Kitty Graphics Protocol dan Sixel.
- Session management.
- IPC/API untuk integrasi eksternal ketika use case sudah jelas.

### 2.2 Out of scope untuk tahap awal

- File manager lengkap.
- Shell implementation sendiri.
- Plugin marketplace atau plugin runtime generik.
- Video playback sebagai kemampuan terminal standar.
- Dukungan semua graphics protocol sejak rilis awal.
- Implementasi parser VT/ANSI dari nol jika engine matang dapat digunakan.
- Integrasi native drag-and-drop universal ke semua aplikasi TUI.

### 2.3 Product boundary

```text
Termora (terminal emulator)
├── Application GUI
├── Terminal sessions
│   ├── Terminal emulation engine
│   ├── PTY/process lifecycle
│   └── Input/output coordination
├── Rendering
├── Desktop integration
│   ├── Clipboard
│   └── Drag and drop
└── Optional integration boundary
    └── Versioned IPC/API (future)

Future, separate application:
Termora File Manager (TUI)
```

Termora File Manager tidak boleh menjadi dependency wajib Termora. Pengembangan file manager dapat dilakukan sebagai repository atau workspace member tersendiri setelah terminal emulator stabil.

---

## 3. Functional requirements

ID requirement berikut dapat digunakan sebagai referensi issue dan acceptance criteria.

### 3.1 Terminal session and shell

| ID | Requirement | Priority |
|---|---|---|
| TRM-001 | Aplikasi dapat membuka terminal session melalui PTY. | Must |
| TRM-002 | Aplikasi dapat menjalankan shell yang dikonfigurasi atau shell default pengguna. | Must |
| TRM-003 | Input pengguna dikirim ke PTY dan output PTY diproses sebagai byte stream. | Must |
| TRM-004 | Terminal dapat menangani child-process exit dan menampilkan status sesi yang sesuai. | Must |
| TRM-005 | PTY resize mengikuti perubahan ukuran terminal grid. | Must |
| TRM-006 | Aplikasi membersihkan resource PTY dan child process ketika sesi ditutup. | Must |
| TRM-007 | Pengguna dapat menentukan working directory untuk sesi baru. | Should |

### 3.2 Terminal emulation and rendering

| ID | Requirement | Priority |
|---|---|---|
| EMU-001 | Terminal memproses ANSI/VT sequences melalui engine yang dipilih. | Must |
| EMU-002 | Terminal menangani cursor movement, attributes, dan screen updates. | Must |
| EMU-003 | Terminal mendukung scrollback dan text selection. | Must |
| EMU-004 | Terminal menangani alternate screen dan terminal modes yang dibutuhkan aplikasi CLI umum. | Must |
| EMU-005 | Terminal menangani Unicode dan karakter wide sesuai cell width. | Must |
| EMU-006 | Renderer tidak mengimplementasikan parser terminal terpisah dari terminal engine. | Must |
| EMU-007 | Terminal dapat menampilkan warna dan style terminal sesuai capability yang diiklankan. | Must |

### 3.3 User interaction

| ID | Requirement | Priority |
|---|---|---|
| UI-001 | Keyboard input dipetakan sesuai terminal mode dan modifier keys. | Must |
| UI-002 | Copy/paste tersedia melalui shortcut dan/atau context menu. | Must |
| UI-003 | Mouse reporting dapat diteruskan kepada aplikasi TUI jika mode terminal memintanya. | Should |
| UI-004 | Pengguna dapat memilih font dan ukuran font. | Should |
| UI-005 | Pengguna dapat mengubah tema/warna terminal. | Should |
| UI-006 | Terminal mendukung tab dan split pane pada fase lanjutan. | Could |

### 3.4 Desktop integration and drag and drop

| ID | Requirement | Priority |
|---|---|---|
| DSK-001 | Termora menerima file dan folder dari desktop file manager melalui drag and drop. | Must |
| DSK-002 | Drop di shell mode memasukkan path sebagai teks input dan tidak mengeksekusi perintah. | Must |
| DSK-003 | Path dengan spasi, Unicode, dan karakter khusus ditangani dengan aman. | Must |
| DSK-004 | Multiple file drop ditangani dengan perilaku yang terdokumentasi. | Should |
| DSK-005 | URI file diparse dan divalidasi sebelum digunakan. | Must |
| DSK-006 | Clipboard integration bekerja pada platform target yang didukung. | Must |
| DSK-007 | Aplikasi TUI khusus dapat menerima drop event melalui integrasi eksplisit di masa depan. | Could |

### 3.5 Graphics

| ID | Requirement | Priority |
|---|---|---|
| GFX-001 | Arsitektur memungkinkan dukungan inline graphics protocol. | Should |
| GFX-002 | Protokol pertama dipilih berdasarkan kebutuhan, kompleksitas, dan testability. | Should |
| GFX-003 | Payload gambar dibatasi untuk mencegah memory/resource exhaustion. | Must |
| GFX-004 | Dukungan video preview tidak diklaim sebagai fitur terminal standar. | Must |

---

## 4. Non-functional requirements

### 4.1 Correctness and compatibility

- Perilaku terminal harus mengikuti capability yang diumumkan melalui `TERM`, terminfo, dan environment variables terkait.
- Aplikasi harus diuji dengan shell interaktif serta aplikasi TUI, bukan hanya command sederhana.
- Byte stream dari PTY harus diproses secara incremental karena sequence dapat terpecah di antara beberapa read.
- Perubahan ukuran grid harus sinkron dengan ukuran PTY.
- Rendering harus mencerminkan state terminal terkini tanpa kehilangan output.

### 4.2 Performance

- UI tidak boleh freeze akibat pembacaan PTY atau pekerjaan filesystem yang blocking.
- Output besar tidak boleh menyebabkan pertumbuhan memori yang tidak terkendali.
- Rendering harus menghindari redraw penuh apabila update parsial dapat dilakukan secara benar dan terukur.
- Startup time, idle memory, output throughput, dan rendering latency perlu diukur sebelum menetapkan target numerik.
- Optimisasi harus didasarkan pada profiling atau benchmark, bukan asumsi.

### 4.3 Reliability

- Child process dan file descriptor harus dibersihkan dengan benar.
- Kegagalan shell, PTY, clipboard, atau drag and drop tidak boleh membuat aplikasi crash tanpa penanganan.
- Shutdown harus memiliki lifecycle yang deterministik.
- Malformed input/protocol payload tidak boleh menyebabkan memory corruption atau uncontrolled resource use.

### 4.4 Security

- File drop tidak boleh menjalankan perintah otomatis.
- Jangan melakukan shell interpolation atas data yang belum di-quote sesuai shell target.
- Jangan mempercayai URI atau payload eksternal.
- IPC masa depan harus membatasi akses dan memvalidasi message.
- Hindari logging data sensitif pengguna.
- Batasi ukuran payload dan buffer pada jalur yang menerima data eksternal.

### 4.5 Maintainability

- Modul memiliki tanggung jawab yang jelas.
- Dependency direction dapat ditelusuri.
- Public interface terdokumentasi.
- Keputusan arsitektur penting tercatat dalam ADR.
- Test mencakup behavior penting dan regression.

---

## 5. Proposed technology direction

Bagian ini adalah arah awal, bukan daftar dependency yang otomatis harus dipasang. Semua pilihan **Proposed** harus diperiksa terhadap dokumentasi dan versi yang benar-benar digunakan.

| Area | Arah awal | Status | Catatan |
|---|---|---|---|
| Language | Rust | Selected | Bahasa utama proyek. |
| OS | Linux | Selected | Produk ditujukan untuk Linux. |
| GUI | GTK4 + GDK | Proposed | Kandidat untuk desktop integration dan drag and drop. |
| Terminal engine | `alacritty_terminal` atau `libvterm` | Needs evaluation | Bandingkan API, lisensi, integrasi, maintenance, dan kemampuan. |
| PTY | `portable-pty` atau implementasi platform yang sesuai | Needs evaluation | Pastikan resize, process lifecycle, dan target Linux terpenuhi. |
| Rendering | GTK/GSK atau renderer khusus | Needs evaluation | Pilih berdasarkan kebutuhan engine dan hasil profiling. |
| Async/I/O | Thread/channel atau async runtime | Needs evaluation | Jangan menambahkan Tokio secara otomatis; pertimbangkan event loop GTK. |
| Config | Serde + TOML | Proposed | Validasi schema dan migration strategy. |
| Logging | `tracing` | Proposed | Logging terstruktur dan dapat dikonfigurasi. |
| Error types | `thiserror` / `anyhow` | Proposed | Bedakan library errors dan application errors. |
| IPC | Unix Domain Socket | Future | Ditunda sampai terdapat consumer/use case konkret. |
| Image processing | Crate image yang sesuai | Future/proposed | Bukan kebutuhan terminal minimum. |
| Video processing | FFmpeg | Future | Untuk fitur media preview aplikasi lanjutan, bukan terminal core. |

### 5.1 Terminal engine evaluation criteria

Bandingkan setidaknya:

- Kelengkapan emulasi dan terminal modes.
- Kualitas API untuk membaca/mengubah terminal state.
- Kemudahan integrasi dengan renderer GTK.
- Dukungan alternate screen, scrollback, selection, mouse reporting, dan resize.
- Lisensi dan dependency transitif.
- Maintenance, dokumentasi, dan aktivitas proyek.
- Kemudahan mengisolasi engine di balik adapter internal.
- Kemudahan menulis test deterministik.

Jangan memilih engine hanya karena bahasa implementasinya sama dengan Termora.

### 5.2 GTK and platform evaluation

Validasi:

- GTK4/GDK API yang sesuai versi dependency.
- File drop behavior di Wayland dan X11.
- Clipboard behavior.
- Font rendering dan text shaping.
- Packaging dependency sistem.
- Interaksi GTK main thread dengan worker PTY.

### 5.3 Decision process

Setiap keputusan dependency yang mengubah batas arsitektur harus memiliki ADR. Prototype kecil boleh dibuat untuk membuktikan keputusan, tetapi jangan mencampurkan prototype yang belum diputuskan ke dalam core production path.

---

## 6. High-level architecture

```mermaid
flowchart TB
    OS[Linux Desktop: Wayland / X11]
    GUI[GTK Application and Window]
    APP[Application Coordinator]
    SESSION[Terminal Session Manager]
    INPUT[Input and Event Handling]
    DND[Desktop Integration: Clipboard / Drag and Drop]
    ENGINE[Terminal Engine Adapter]
    STATE[Terminal State / Screen Grid]
    PTY[PTY and Process Backend]
    IO[PTY I/O Bridge]
    RENDER[Terminal Renderer]
    CONFIG[Configuration]
    IPC[Optional Versioned IPC - Future]

    OS <--> GUI
    GUI <--> APP
    APP <--> SESSION
    APP <--> CONFIG
    GUI --> INPUT
    GUI --> DND
    INPUT --> SESSION
    DND --> APP
    SESSION <--> ENGINE
    ENGINE <--> STATE
    SESSION <--> IO
    IO <--> PTY
    IO --> ENGINE
    STATE --> RENDER
    RENDER --> GUI
    APP -. future .-> IPC
```

### 6.1 Architectural responsibilities

**GTK Application and Window**

Mengelola window, widget lifecycle, event loop, focus, input event dari desktop, dan rendering surface.

**Application Coordinator**

Menghubungkan UI dengan terminal session manager, configuration, dan application lifecycle. Komponen ini mengoordinasikan proses, bukan mengimplementasikan seluruh detailnya.

**Terminal Session Manager**

Membuat, menyimpan, memilih, dan menutup terminal session. Mengelola relasi sesi dengan tab/pane jika fitur tersebut ditambahkan.

**Terminal Engine Adapter**

Menyediakan boundary internal yang stabil terhadap library terminal emulation yang dipilih. Adapter menghindari penyebaran tipe eksternal ke seluruh aplikasi.

**PTY and Process Backend**

Membuat PTY, spawn shell, mengatur ukuran terminal, membaca/menulis master PTY, memantau child process, dan membersihkan resource.

**PTY I/O Bridge**

Mengalirkan output PTY ke terminal engine dan input terminal ke PTY. Harus memiliki kebijakan buffer, batching, dan shutdown yang jelas.

**Terminal Renderer**

Menggambar state terminal ke surface UI. Renderer tidak mem-parsing escape sequence dari byte PTY.

**Desktop Integration**

Mengadaptasi clipboard dan drag/drop desktop menjadi operasi/event aplikasi yang terdefinisi.

**Configuration**

Menyediakan default, parsing, validation, dan migration konfigurasi.

---

## 7. Component boundaries and dependency rules

### 7.1 Logical modules

| Module | Tanggung jawab | Tidak boleh mengambil alih |
|---|---|---|
| `application` | Lifecycle dan koordinasi | Detail parsing VT atau syscall PTY |
| `terminal_session` | Mengelola sesi terminal | GTK widget implementation |
| `terminal_engine` | State dan terminal emulation | Window management |
| `pty` | PTY dan child process | Rendering dan theme |
| `io_bridge` | Aliran data PTY/engine | Business logic GUI |
| `input` | Mapping input ke terminal | Process spawning |
| `renderer` | Menggambar terminal state | Parsing byte stream |
| `desktop` | Clipboard, DnD, platform integration | Menjalankan command dari drop |
| `config` | Config parsing/validation | Mengubah state terminal secara tidak terkontrol |
| `ipc` | Kontrak komunikasi eksternal, bila kelak diperlukan | Akses langsung ke internal state |

### 7.2 Dependency direction

Aturan utama:

1. Terminal engine tidak bergantung pada GTK.
2. PTY backend tidak bergantung pada GTK.
3. Renderer bergantung pada model/state terminal, bukan pada implementasi PTY.
4. Desktop integration bergantung pada application boundary, bukan internal PTY.
5. Application layer boleh mengoordinasikan modul melalui interface yang jelas.
6. Hindari circular dependency.
7. Jangan mengekspos tipe engine eksternal sebagai public API Termora kecuali memang keputusan yang disengaja.

### 7.3 Cargo workspace strategy

Jangan memulai dengan terlalu banyak crate. Rekomendasi awal adalah satu application crate dengan modul internal yang memiliki boundary jelas, atau workspace kecil jika isolasi dependency memang diperlukan.

Contoh evolusi yang mungkin:

```text
termora/
├── Cargo.toml
├── Cargo.lock
├── AGENTS.md
├── DESIGN.md
├── README.md
├── apps/
│   └── termora/                 # GTK application dan composition root
├── crates/                      # Dibuat hanya ketika boundary terbukti berguna
│   ├── termora-terminal/         # Engine adapter dan terminal domain
│   ├── termora-pty/              # PTY/process backend
│   ├── termora-config/           # Configuration model dan parser
│   └── termora-ipc/              # Future; tidak wajib pada fase awal
├── docs/
│   ├── architecture/
│   ├── decisions/
│   ├── development/
│   └── testing/
├── assets/
└── tests/
    ├── integration/
    ├── compatibility/
    └── performance/
```

Struktur ini bersifat evolutif. Jangan membuat crate kosong hanya untuk memenuhi diagram.

---

## 8. SOLID and design principles

SOLID diterapkan secara kontekstual dengan idiom Rust.

### 8.1 Single Responsibility Principle

Contoh tanggung jawab terpisah:

- `PtySpawner`: membuat proses shell dan PTY.
- `PtyReader`: membaca output PTY.
- `PtyWriter`: mengirim input ke PTY.
- `TerminalSession`: mengoordinasikan lifecycle sesi.
- `TerminalEngineAdapter`: membungkus terminal engine.
- `TerminalRenderer`: menggambar state.
- `DropHandler`: memproses data file drop.

Pemisahan dapat berupa fungsi, struct, atau module. Tidak wajib satu file per komponen.

### 8.2 Open/Closed Principle

Gunakan extension point hanya untuk variasi yang memang mungkin terjadi, seperti backend PTY, renderer backend, atau graphics protocol handler. Prefer composition dan enum ketika variasi tertutup dan diketahui. Jangan membuat plugin framework generik tanpa kebutuhan.

### 8.3 Liskov Substitution Principle

Implementasi trait harus mematuhi contract yang sama. Error behavior, lifecycle, dan invariant harus konsisten. Jika terdapat lebih dari satu implementasi backend, buat contract tests yang sama untuk seluruh implementasi tersebut.

### 8.4 Interface Segregation Principle

Pisahkan interface berdasarkan kemampuan. Hindari satu trait besar yang memuat process spawning, clipboard, rendering, terminal input, dan configuration sekaligus.

### 8.5 Dependency Inversion Principle

Application coordinator sebaiknya berinteraksi dengan kontrak stabil untuk komponen yang perlu diganti atau diuji. Jangan membuat abstraction untuk setiap fungsi standard library atau setiap pemanggilan dependency.

### 8.6 Prinsip tambahan

- High cohesion, low coupling.
- KISS, DRY, dan YAGNI.
- Explicit error handling.
- Composition over unnecessary inheritance-like abstractions.
- Prefer compile-time guarantees ketika lebih sederhana daripada runtime framework.

---

## 9. Terminal session lifecycle

### 9.1 Session creation

```mermaid
sequenceDiagram
    participant UI as GTK UI
    participant APP as Application Coordinator
    participant SM as Session Manager
    participant PTY as PTY Backend
    participant SH as Shell Process
    participant ENG as Terminal Engine

    UI->>APP: Create terminal session
    APP->>SM: create_session(config)
    SM->>PTY: create PTY with initial size
    PTY->>SH: spawn configured shell
    SH-->>PTY: process started
    SM->>ENG: initialize terminal state
    SM-->>APP: session handle
    APP-->>UI: attach terminal view
```

### 9.2 Session states

State minimum yang perlu dipertimbangkan:

- `Creating`
- `Running`
- `Closing`
- `Exited`
- `Failed`

Gunakan enum/state machine yang eksplisit apabila transisi state memengaruhi lifecycle atau UI. Definisikan transisi yang valid dan behavior ketika proses keluar secara normal, menerima signal, atau gagal dibuat.

### 9.3 Shutdown and cleanup

Ketika sesi ditutup:

1. Hentikan penerimaan input baru untuk sesi tersebut.
2. Terapkan kebijakan terminate/graceful shutdown yang telah ditentukan.
3. Tutup atau lepaskan PTY descriptor sesuai urutan yang benar.
4. Reap child process dan ambil exit status bila tersedia.
5. Hentikan worker I/O dan lepaskan channel/buffer.
6. Lepaskan state dan resource rendering.
7. Pastikan tidak ada orphan process atau thread yang tertinggal.

Detail signal, process group, controlling terminal, dan platform syscall harus ditentukan serta diuji pada implementasi Linux.

---

## 10. PTY and I/O architecture

### 10.1 Data flow

```mermaid
flowchart LR
    USER[Keyboard / Mouse] --> INPUT[Input Mapping]
    INPUT --> WRITE[PTY Writer]
    WRITE --> MASTER[PTY Master]
    MASTER <--> CHILD[Shell / CLI Process]
    MASTER --> READ[PTY Reader]
    READ --> BATCH[Output Queue / Batching]
    BATCH --> ENGINE[Terminal Engine]
    ENGINE --> STATE[Terminal State]
    STATE --> RENDER[Renderer]
    RENDER --> VIEW[Terminal View]
```

### 10.2 PTY responsibilities

PTY backend bertanggung jawab atas:

- Membuat master/slave PTY.
- Menetapkan initial window size.
- Menjalankan shell dengan controlling terminal dan environment yang sesuai.
- Mengelola read/write descriptor.
- Meneruskan resize ke kernel.
- Memantau exit status.
- Menangani signal dan cleanup.

### 10.3 I/O and threading

GTK main thread tidak boleh diblokir oleh read PTY yang menunggu data atau operasi blocking lain.

Desain awal dapat menggunakan worker thread dan channel, atau async runtime yang terintegrasi dengan event loop. Pilih setelah prototype membuktikan pola paling sederhana dan andal.

Persyaratan desain:

- Buffer harus memiliki batas atau strategi backpressure.
- Output dapat di-batch sebelum memperbarui UI.
- Shutdown worker harus deterministik.
- Error dari PTY tidak boleh hilang tanpa observability.
- Jangan melakukan satu UI redraw untuk setiap byte.
- Jangan menahan lock saat rendering atau melakukan operasi lambat.

### 10.4 Terminal size

Terminal grid dinyatakan dalam columns dan rows. Renderer menghitung ukuran grid dari viewport dan font metrics. Perubahan ukuran diteruskan ke terminal engine dan PTY secara konsisten.

Perhatikan perbedaan ukuran pixel viewport dengan ukuran cell terminal. Tangani perubahan ukuran font, window resize, scale factor, dan split pane jika sudah didukung.

### 10.5 Environment and terminal capabilities

Environment shell harus disiapkan dengan hati-hati. Nilai `TERM`, `COLORTERM`, dan terminfo harus mencerminkan capability nyata.

Jangan mengiklankan Kitty graphics atau capability xterm tertentu sebelum implementasi terkait tersedia. Dokumentasikan strategi terminfo/installation apabila Termora kelak menyediakan entry sendiri.

---

## 11. Input architecture

Input pipeline:

```mermaid
flowchart TB
    EVENT[GTK Key / Mouse Event]
    FOCUS[Focus and Modifier Handling]
    MODE[Terminal Mode Inspection]
    MAP[Input Encoder / Key Mapper]
    OUT[PTY Input]

    EVENT --> FOCUS --> MODE --> MAP --> OUT
```

Input handler harus memperhatikan:

- Character input dan key symbols.
- Ctrl, Alt, Shift, Super, dan kombinasi modifier.
- Function keys dan navigation keys.
- Keypad dan Num Lock behavior.
- Key repeat.
- Bracketed paste mode.
- Application cursor/keypad mode.
- Mouse reporting modes.
- Focus events apabila protokol memerlukannya.

Input mapping bukan sekadar mengubah setiap key press menjadi karakter UTF-8. Aplikasi TUI dapat mengaktifkan terminal mode yang mengubah encoding input.

---

## 12. Rendering architecture

Renderer bertugas memvisualisasikan state terminal yang telah diproses oleh engine.

### 12.1 Rendering responsibilities

- Menentukan glyph dan posisi cell.
- Menggambar foreground/background colors.
- Menggambar bold, italic, underline, dan attributes lain yang didukung.
- Menggambar cursor dan selection.
- Menggambar wide characters dan combining marks.
- Menggambar image placements jika graphics protocol telah diimplementasikan.
- Menggunakan invalidation/dirty region jika sesuai.

### 12.2 Font and Unicode

Perlu evaluasi font shaping dan glyph rasterization yang sesuai dengan stack GTK. Pastikan karakter wide, combining characters, fallback font, emoji, dan ligatures tidak merusak perhitungan grid.

### 12.3 CPU/GPU strategy

Jangan menetapkan GPU acceleration sebagai persyaratan sebelum ada benchmark dan evaluasi renderer. Mulai dari jalur rendering yang benar dan sederhana, ukur performa, lalu optimalkan bottleneck aktual.

### 12.4 Renderer invariant

- Renderer tidak mem-parsing raw PTY bytes.
- Renderer tidak mengelola shell process.
- Renderer tidak mengubah terminal state tanpa jalur API yang jelas.
- Renderer harus aman ketika menerima state yang berubah akibat output cepat atau resize.

---

## 13. Drag and drop architecture

### 13.1 User-facing behavior

Termora menerima file atau folder yang ditarik dari desktop file manager seperti GNOME Files, Dolphin, atau Thunar, sesuai dukungan platform dan format data yang diberikan sumber drag.

Jenis objek:

- File biasa.
- Folder.
- Gambar.
- Video.
- Beberapa file sekaligus.
- Nama file dengan spasi, Unicode, dan karakter khusus.

Untuk terminal emulator, gambar/video yang di-drop pada shell mode tetap merupakan path file. Drop tidak otomatis berarti gambar/video harus dirender.

### 13.2 Drop pipeline

```mermaid
flowchart TB
    SRC[External Desktop Application]
    TARGET[GTK/GDK Drop Target]
    PARSE[URI / File List Parsing]
    VALIDATE[Validation and Normalization]
    MODE{Drop destination}
    SHELL[Shell Input Formatter]
    APP[Future App Integration Adapter]
    PTY[Terminal Input / PTY]
    IPC[Versioned IPC - Future]

    SRC --> TARGET --> PARSE --> VALIDATE --> MODE
    MODE -->|Shell mode| SHELL --> PTY
    MODE -->|Registered Termora integration| APP --> IPC
```

### 13.3 Shell mode behavior

Ketika pengguna melakukan drop ke terminal shell:

1. Terima file list atau URI melalui GTK/GDK.
2. Parse URI sesuai formatnya; jangan sekadar menghapus prefix `file://` atau melakukan percent-decode secara manual tanpa aturan.
3. Validasi skema, representasi path, dan jumlah item.
4. Tentukan shell target atau gunakan mekanisme quoting yang telah diuji.
5. Masukkan path sebagai teks ke input terminal.
6. Jangan menekan Enter dan jangan mengeksekusi command secara otomatis.

Quoting shell harus diuji untuk shell yang didukung. Nama file dapat mengandung spasi, apostrof, backslash, Unicode, bahkan newline. Jangan mengklaim strategi quoting universal tanpa compatibility test.

### 13.4 TUI/application mode

Aplikasi TUI biasa berkomunikasi dengan terminal melalui input/output stream dan tidak otomatis memahami event drag and drop GTK.

Karena itu:

- Jangan menyuntikkan path drop ke stdin ketika aplikasi TUI sedang berjalan tanpa opt-in/kontrak.
- Jangan merusak interactive input aplikasi yang sedang aktif.
- Integrasi khusus Termora dapat menggunakan IPC atau API yang versioned.
- IPC tersebut harus memiliki session identity, permission boundary, message validation, dan lifecycle yang jelas.

### 13.5 Security considerations

- Tidak ada auto-execution.
- Tidak ada shell command construction untuk dieksekusi.
- Validasi skema URI dan path.
- Batasi jumlah item dan ukuran payload.
- Perlakukan semua data drag source sebagai input tidak tepercaya.
- Jangan mengubah, memindahkan, atau menghapus file hanya karena file tersebut di-drop.

---

## 14. Graphics protocol strategy

Termora dapat menambahkan dukungan graphics protocol setelah jalur terminal dasar stabil.

Kandidat:

1. Kitty Graphics Protocol.
2. Sixel.
3. iTerm2 Inline Images.

### 14.1 Important distinction

Ada tiga konsep yang berbeda:

- **File drop:** desktop memberikan file URI/path ke Termora.
- **Terminal graphics protocol:** aplikasi yang berjalan di terminal mengirim escape sequence/payload untuk meminta gambar ditampilkan.
- **Media preview:** aplikasi seperti file manager membaca/decode file dan menampilkan preview.

Ketiganya tidak boleh dicampur sebagai satu fitur.

### 14.2 Implementation approach

- Pilih satu protocol pertama berdasarkan kebutuhan dan testability.
- Ikuti spesifikasi resmi dan test vectors jika tersedia.
- Tangani payload terfragmentasi.
- Terapkan batas ukuran/dimensi/memori.
- Pisahkan parsing protocol, storage/resource lifecycle, dan rendering image.
- Pastikan unsupported sequence ditangani dengan aman.

Video playback bukan kemampuan terminal universal. Preview video melalui FFmpeg, jika kelak diperlukan, termasuk fitur aplikasi tingkat lebih tinggi dan harus memiliki lifecycle serta pembatasan resource sendiri.

---

## 15. Configuration design

Gunakan format konfigurasi yang dapat dibaca manusia, misalnya TOML, setelah library dan schema dipilih.

Contoh ilustratif:

```toml
[terminal]
shell = "auto"
working_directory = "~"
scrollback_lines = 10000

[font]
family = "JetBrains Mono"
size = 12.0

[window]
width = 1200
height = 800

[appearance]
theme = "dark"

[features]
tabs = true
drag_drop = true
```

Contoh tersebut bukan schema final. Field harus divalidasi dan memiliki default yang terdokumentasi.

### 15.1 Configuration requirements

- Default configuration harus tersedia.
- Field tidak dikenal harus ditangani dengan kebijakan yang jelas.
- Error parsing harus memberi lokasi/konteks jika tersedia.
- Konfigurasi lama harus dapat dimigrasikan jika format berubah.
- Secret tidak boleh disimpan dalam konfigurasi biasa tanpa kebutuhan dan proteksi yang tepat.
- Runtime reload hanya ditambahkan jika lifecycle dan perilakunya jelas.

---

## 16. Future extensibility and IPC

IPC bukan syarat untuk terminal emulator minimum. Desain extension boundary sekarang, tetapi tunda implementasinya sampai ada consumer nyata.

Use case masa depan dapat mencakup:

- Mengirim file drop event kepada aplikasi Termora yang terdaftar.
- Mengetahui metadata terminal session yang memang aman dipublikasikan.
- Menghubungkan aplikasi file manager dengan terminal session tertentu.
- Membuka sesi terminal pada working directory tertentu melalui permintaan yang tervalidasi.

### 16.1 IPC design constraints

- Gunakan Unix Domain Socket atau mekanisme Linux yang sesuai.
- Protocol harus memiliki version field.
- Validasi semua message dan ukuran payload.
- Batasi akses socket berdasarkan user/session permissions.
- Jangan menyediakan endpoint eksekusi shell arbitrer.
- Pisahkan public IPC contract dari internal Rust types.
- Tentukan timeout, cancellation, error response, dan compatibility policy.

Jangan membuat daemon/background service hanya karena IPC direncanakan. Pertimbangkan apakah IPC perlu berjalan melalui socket per-user, per-instance, atau mekanisme lain berdasarkan use case.

---

## 17. Security and reliability model

Threat surface utama:

- Byte stream dari child process.
- Escape sequence dan graphics payload.
- File URI dari external drag source.
- Shell path quoting.
- PTY child process lifecycle.
- IPC jika kelak tersedia.
- Configuration files.
- Image/media decoder jika kelak digunakan.

### 17.1 Security rules

- Perlakukan PTY output sebagai input yang dapat malformed.
- Jangan melakukan filesystem action otomatis saat drop.
- Jangan mengeksekusi path drop.
- Jangan menyuntikkan input ke aplikasi interaktif tanpa kontrak.
- Batasi buffer, scrollback, dan graphics payload.
- Gunakan library yang terpelihara dan periksa dependency advisories sesuai kebutuhan.
- Isolasi penggunaan `unsafe` dan dokumentasikan invariant-nya.
- Pastikan child process dan descriptor tidak bocor.

### 17.2 Failure handling

Failure yang harus ditangani secara eksplisit:

- Gagal membuat PTY.
- Gagal spawn shell.
- Shell keluar sebelum UI ditutup.
- PTY read/write failure.
- Resize failure.
- Malformed terminal/graphics sequence.
- Config parse error.
- Invalid drag URI.
- Clipboard unavailable.
- IPC unavailable atau protocol version mismatch.

Aplikasi harus menyampaikan error yang bisa ditindaklanjuti tanpa mengekspos detail internal yang tidak perlu.

---

## 18. Testing and compatibility strategy

### 18.1 Unit tests

Uji setidaknya:

- Config parse dan validation.
- URI parsing.
- Shell path quoting/escaping.
- Session state transitions.
- Input mapping.
- Buffer bounds.
- IPC serialization apabila dibuat.

### 18.2 PTY integration tests

Uji:

- Spawn shell.
- Input/output round trip.
- Resize.
- Child exit.
- Signal handling.
- Cleanup.
- Working directory.
- Environment variables.

### 18.3 Terminal compatibility tests

Target pengujian mencakup:

- Bash.
- Zsh.
- Fish.
- Neovim/Vim.
- Tmux.
- Htop/Btop.
- Python dan Node.js REPL.
- SSH interactive session.

Tambahkan test harness atau test program yang mengirim sequence terminal terkontrol. Uji aplikasi nyata secara manual atau otomatis sesuai stabilitas environment.

### 18.4 Desktop integration tests

Uji pada desktop environment dan display server yang ditargetkan:

- Drag single file.
- Drag multiple files.
- Drag folder.
- Nama file dengan spasi, Unicode, apostrof, backslash, dan newline.
- Clipboard copy/paste.
- Wayland.
- X11 jika masuk target rilis.

### 18.5 Performance tests

Ukur dan dokumentasikan:

- Startup time.
- Idle memory.
- PTY throughput.
- Large output rendering.
- Scrollback memory behavior.
- Resize responsiveness.
- Multi-session overhead jika tabs/split tersedia.
- Graphics rendering jika protocol didukung.

Jangan menetapkan angka performa sebagai fakta sebelum benchmark dapat direproduksi.

---

## 19. Suggested repository layout

Struktur berkembang seiring kebutuhan; hindari membuat crate kosong.

```text
termora/
├── AGENTS.md
├── DESIGN.md
├── README.md
├── CONTRIBUTING.md
├── CHANGELOG.md
├── LICENSE
├── Cargo.toml
├── Cargo.lock
├── .gitignore
├── .editorconfig
├── apps/
│   └── termora/
├── crates/
│   └── # crate tambahan hanya ketika boundary sudah jelas
├── assets/
│   ├── icons/
│   └── themes/
├── docs/
│   ├── architecture/
│   ├── decisions/
│   ├── development/
│   └── testing/
├── scripts/
├── tests/
│   ├── integration/
│   ├── compatibility/
│   └── performance/
└── .github/
    └── workflows/
```

`Cargo.lock` sebaiknya di-version-control untuk aplikasi binary agar build dependency dapat direproduksi.

---

## 20. Git and contribution workflow

### 20.1 Branch model

Gunakan model Gitflow sederhana bila terdapat branch integrasi:

- `main`: stabil dan siap rilis.
- `develop`: integrasi fitur.
- `feature/<scope>`: fitur baru.
- `fix/<scope>`: perbaikan bug.
- `refactor/<scope>`: refactor.
- `docs/<scope>`: dokumentasi.
- `test/<scope>`: pengujian.
- `release/<version>`: persiapan rilis.
- `hotfix/<scope>`: perbaikan mendesak dari rilis.

Untuk pengembangan solo tahap awal, trunk-based workflow dengan branch pendek dari `main` juga dapat digunakan. Pilih satu strategi secara konsisten dan sesuaikan dokumentasi repository.

### 20.2 Conventional Commits

Format:

```text
<type>(<scope>): <description>
```

Contoh:

```text
feat(pty): spawn configured shell
feat(desktop): accept file drag and drop
fix(terminal): preserve alternate screen state
refactor(renderer): isolate glyph layout
test(pty): cover child process cleanup
docs(architecture): document terminal data flow
perf(renderer): reduce redundant invalidation
ci: validate Rust workspace
```

Jangan menyertakan spasi di depan type commit; contoh `test(pty): ...` adalah format yang benar.

### 20.3 Pull request checks

Setiap PR harus menjelaskan:

- Tujuan dan konteks.
- Perubahan utama.
- Dampak terhadap arsitektur dan dependency.
- Evaluasi SOLID/prinsip desain bila relevan.
- Test yang dijalankan.
- Dokumentasi yang diperbarui.
- Breaking changes dan known limitations.

Jangan merge jika CI gagal atau status validasi belum diketahui.

### 20.4 Release management

Gunakan Semantic Versioning setelah kebijakan versi ditetapkan. Setiap release harus memiliki tag, changelog, release notes, build/test status, known limitations, dan instalasi yang dapat diikuti.

---

## 21. Roadmap and acceptance gates

Roadmap berikut menunjukkan urutan kemampuan. Fase tidak harus memiliki durasi tetap. Fase baru dimulai setelah acceptance gate sebelumnya terpenuhi.

### Phase 0 — Research and architecture

Deliverables:

- SRS dan scope awal.
- Evaluasi GTK/platform.
- Evaluasi terminal engine.
- Evaluasi PTY backend.
- ADR untuk keputusan utama.
- Prototype minimal bila diperlukan.
- Repository dan CI baseline.

Acceptance gate:

- Pilihan engine dan PTY memiliki alasan tertulis.
- Dependency dan lisensi diperiksa.
- Aliran PTY/UI dipahami.
- Struktur awal tidak overengineered.

### Phase 1 — Minimal usable terminal

Deliverables:

- GTK window.
- Satu terminal session.
- PTY dan shell launch.
- Input/output.
- Basic ANSI/VT behavior melalui engine.
- Cursor dan resize dasar.

Acceptance gate:

- Shell dapat digunakan secara interaktif.
- Input/output tidak mem-freeze UI.
- Child process exit ditangani.
- Resize mengubah ukuran PTY dengan benar.

### Phase 2 — Terminal correctness and compatibility

Deliverables:

- Scrollback.
- Selection/copy/paste.
- Unicode.
- Alternate screen.
- Terminal modes dan key mapping.
- Compatibility test suite.

Acceptance gate:

- Aplikasi TUI target dapat dijalankan dan digunakan pada capability yang diklaim.
- Tidak ada regression utama pada shell interaktif.
- TERM/terminfo capability terdokumentasi dan sesuai.

### Phase 3 — Desktop integration

Deliverables:

- Clipboard integration.
- Drag and drop.
- URI parsing.
- Shell-safe path insertion.
- Wayland validation.
- X11 validation jika didukung.

Acceptance gate:

- Drop hanya memasukkan teks/path dan tidak menjalankan command.
- Edge case path telah diuji.
- Tidak ada data drop yang disuntikkan ke aplikasi TUI secara tidak sengaja.

### Phase 4 — Advanced rendering and graphics

Deliverables:

- Font shaping/fallback yang baik.
- Rendering optimization berdasarkan profiling.
- Satu graphics protocol yang dipilih.
- Payload/resource limits.

Acceptance gate:

- Graphics protocol memiliki test dan behavior yang terdokumentasi.
- Renderer tetap stabil pada output cepat dan payload malformed.

### Phase 5 — Advanced terminal UX

Deliverables:

- Tabs.
- Split panes.
- Profiles.
- Themes.
- Search scrollback.
- Session management.

Acceptance gate:

- Lifecycle setiap session terisolasi.
- Menutup satu pane/tab tidak merusak session lain.
- Konfigurasi dan shortcut terdokumentasi.

### Phase 6 — Extensibility

Deliverables:

- Use case integrasi yang tervalidasi.
- Versioned IPC/API.
- Permission dan lifecycle model.
- Developer documentation.

Acceptance gate:

- IPC tidak menyediakan arbitrary command execution.
- Versioning dan validation diuji.
- Ada consumer nyata yang membuktikan kebutuhan API.

### Phase 7 — Production readiness

Deliverables:

- Security review.
- Compatibility regression suite.
- Performance baseline.
- Packaging dan install guide.
- Release process.
- User/developer documentation.

Acceptance gate:

- Seluruh fitur rilis memiliki test dan status yang jelas.
- Known limitations dicantumkan.
- Build dapat direproduksi pada target yang didukung.

---

## 22. Open questions and Architecture Decision Records

Hal-hal berikut harus diputuskan melalui riset atau prototype, bukan diasumsikan.

| ID | Pertanyaan | Status |
|---|---|---|
| ADR-001 | Apakah GUI utama menggunakan GTK4? | Proposed |
| ADR-002 | Terminal engine mana yang dipilih: `alacritty_terminal`, `libvterm`, atau alternatif? | Needs evaluation |
| ADR-003 | PTY backend mana yang paling sesuai untuk Linux target? | Needs evaluation |
| ADR-004 | Apakah I/O menggunakan worker thread/channel atau async runtime? | Needs evaluation |
| ADR-005 | Strategi rendering: GTK/GSK, Cairo, atau renderer khusus? | Needs evaluation |
| ADR-006 | Bagaimana Termora menyediakan terminfo/capability yang akurat? | Needs evaluation |
| ADR-007 | Graphics protocol pertama yang akan didukung? | Deferred |
| ADR-008 | Kapan IPC diperlukan dan bagaimana authentication/permission model-nya? | Deferred |
| ADR-009 | Git model: simplified Gitflow atau trunk-based untuk fase solo? | To decide |

Simpan keputusan dalam `docs/decisions/ADR-NNN-*.md`. Setelah keputusan diterima, update tabel ini dan dokumentasi terkait.

### ADR template

```markdown
# ADR-NNN: Decision title

- Status: Proposed | Accepted | Superseded | Deprecated
- Date: YYYY-MM-DD

## Context

## Decision

## Alternatives considered

## Consequences

## References
```

---

## 23. Definition of done

Setiap fitur dianggap selesai apabila:

- Acceptance criteria terpenuhi.
- Implementasi mengikuti dependency boundaries.
- SOLID dan prinsip desain diterapkan secara proporsional.
- Error handling dan cleanup ditinjau.
- Test relevan tersedia dan dijalankan.
- Formatting, linting, dan build checks lulus atau kegagalannya dijelaskan.
- Dokumentasi diperbarui.
- Tidak ada mock/placeholder yang diklaim sebagai fitur nyata.
- Tidak ada secret atau build artifact yang masuk repository.
- Perubahan mengikuti Git workflow.
- Known limitations dicatat.

---

## 24. References to maintain

Saat implementasi dimulai, tambahkan link ke dokumentasi resmi dan versi dependency yang benar-benar dipakai. Prioritaskan:

- Rust language and standard library documentation.
- GTK4 and GDK documentation.
- Dokumentasi terminal engine yang dipilih.
- Dokumentasi PTY backend yang dipilih.
- Dokumentasi terminal/VT protocol yang relevan.
- Spesifikasi graphics protocol yang benar-benar diimplementasikan.
- Dokumentasi Wayland/X11 yang relevan.

Jangan menambahkan tautan atau mengutip spesifikasi seolah sudah diverifikasi jika belum diperiksa.

---

**Design principle:** Termora harus terlebih dahulu menjadi terminal emulator yang benar, stabil, aman, dan kompatibel. Extensibility dan integrasi file manager dibangun di atas fondasi tersebut, bukan menggantikannya.
