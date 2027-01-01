# Бета Zw3LYY и Windows Portable

1 января 2027, Asia/Tomsk. Ветка `feat/musicbee-parity`. Первый коммит Волны 2: **`018b85a78d4c7fd0152343f5d82a26a44dad3a52`**. Его отдельный протокол — [AUDIO_VALIDATION.md](AUDIO_VALIDATION.md).

Все десять пунктов бета-этапа реализованы; статусы и ограничения каждого пункта — в [PARITY_MATRIX.md](../PARITY_MATRIX.md). Исходное задание содержит девять нумерованных замечаний: portable paths и готовый ZIP учтены отдельно как пункты 9 и 10. Основные сценарии проверены на macOS; запуск этой сборки на Windows ещё не выполнен.

## Результаты

| Проверка | Результат | Доказательства |
|---|---|---|
| Rust formatting | `cargo fmt --all -- --check` прошёл | Финальный код перед документацией |
| macOS Clippy | Workspace/all-targets, `-D warnings`: прошёл | [Лог](beta-clippy.txt) |
| Rust | **63/63**, workspace/all-targets; doctests прошли | [Лог](beta-rust-tests.txt) |
| JavaScript | **4/4**; синтаксис ES-модулей и smoke-скриптов проверен | [Лог JS/Python](beta-ui-and-packaging-tests.txt) |
| Portable Python | **3/3**, офлайн | [Лог JS/Python](beta-ui-and-packaging-tests.txt) |
| Workflow | `actionlint` прошёл | `.github/workflows/build.yml` |
| Windows MSVC check / Clippy | Workspace/all-targets, `--no-default-features`, `-D warnings`: прошли | [Лог](beta-windows-check.txt) |
| Windows MSVC release | Настоящий x64 GUI PE слинкован с bundled SQLite | [Лог](beta-windows-release.txt), [метаданные](windows-portable-build.json) |
| Native beta GUI | **18/18**, **0 underruns**, ошибок WebView нет | [JSON](beta-smoke-report.json) |
| Native audio GUI regression | **21/21**, **0 underruns** | [JSON](beta-audio-smoke-report.json) |
| Native general GUI regression | **31/31**, **0 underruns** | [JSON](beta-regression-smoke-report.json) |
| CoreAudio CLI | 44,1 → 48 → 96 → 48 кГц; наушники/динамики; Hog F32; **0 underruns**, `error=None` | [Лог](beta-coreaudio.txt) |
| ZIP integrity | Все **260** payload-хешей совпали; EXE совпадает с финальным release | [Манифест проверки](windows-portable-build.json) |

GUI-прогоны ограничены внешним таймаутом 75 секунд, внутренним watchdog 65 секунд и terminate/kill; CLI-аудиозонд — 60 секундами. Использованы тихие синтетические сигналы, собственные демонстрационные обложки и специально написанные LRC fixtures. Пользовательская музыка не изменялась. В beta/audio GUI использован один stream; два stream в общем regression возникли после явного переключения устройства.

MSVC check без default features проверяет Windows-ветви без требования к C-компилятору SQLite. Отдельная **release-линковка с default features**, MSVC SDK и bundled SQLite подтверждена через cargo-xwin. Предупреждения `LNK4099` относятся к отсутствующим Microsoft CRT PDB; линковка завершилась успешно. В импортах итогового EXE нет отдельных VC redistributable DLL, остаются Windows/system/UCRT.

## Проверенные сценарии

- Mini: async IPC/`spawn_blocking`, hidden-before-ready handshake, reuse, возврат main при native close и watchdog. Unit test моделирует rapid open/close/reopen; native smoke действительно создаёт, восстанавливает, закрывает и повторно открывает WebView.
- Lyrics: прямое Lofty-чтение реальных ID3v2 SYLT MS/MPEG-frame, USLT с LRC, Vorbis/FLAC `LYRICS`/`SYNCEDLYRICS`, MP4 `©lyr`; sidecar `.lrc`/`.LRC`. Повреждённый SYLT допускает fallback. LRCLIB exact/search, identity/duration match, ограничения HTTP и fallback проверены loopback-моком без внешней сети.
- Два lyrics view используют общий запрос и собственное состояние подсветки. Native smoke проверяет seek реального декодера по строке, совпадение подсветки с audible position, scroll последней активной строки и recenter после resize. Reduced motion отключает smooth scroll.
- Альбом открывается без начала playback; полный список сортируется по disc/track. Проверены Play Album, артист → альбом → треки, номер/длительность и значок текущего трека.
- Настройки: output/device/buffer, Nothing/Resume/Restore Position, RG/clipping/trim/crossfade, тема, adaptive accent, Compact/Wide, навигатор и правая панель. Session tests сохраняют порядок и повторы, отбрасывают пропавшие ID и ограничивают позицию.
- Палитра проверена на сером, чёрном, грязном тёмно-зелёном и насыщенном зелёном. Миграция индекса инвалидирует старый accent для пересчёта при rescan.
- Portable tests покрывают четыре триггера и намеренно паникуют при обращении к AppData fallback. Проверены installed-mode и data override. Python tests проверяют упаковку, отказ от перезаписи, неполный runtime, HTTP Range resume и усечённый CAB.

## Готовый Portable

`dist-windows/Lumen-Audio-0.1.0-windows-x64-portable.zip` — **447 427 736 байт (426,7 MiB)**. Соседний `.zip.sha256` содержит:

```text
283ace6365c8e5dd62adbf60b4bd1a7567ec560f3d3ff34ff0f2e3b3a2936edd
```

В архиве: `Lumen-Audio-Portable.exe`, `portable.flag`, пустая `data/`, fixed Microsoft WebView2 **159.0.4402.78**, README, `SHA256SUMS.json`. Проверены x64 PE, отсутствие дубликатов/небезопасных путей, пустая `data/` и все payload-хеши. Источник runtime, CAB/EXE/ZIP SHA-256 и размеры — в [windows-portable-build.json](windows-portable-build.json). Приложение не подписано.

Распаковать **всю папку** в доступный для записи каталог и запустить `Lumen-Audio-Portable.exe`. Установщик не нужен. Portable направляет настройки/DSP/EQ-профили, SQLite и плейлисты, session, cover/lyrics cache, логи и WebView profile в sibling `data/`; `LUMEN_DATA_DIR` при этом игнорируется. Исходные аудиофайлы остаются по выбранным путям. Недоступный для записи каталог вызывает ошибку без fallback в AppData.

Триггеры: sibling `portable.flag`, sibling `data/`, `portable` в имени EXE или `LUMEN_PORTABLE=1/true/yes`. Fixed WebView2 выбирается до запуска threads, profile main и Mini направлен в `data/webview`. CI собирает ZIP и checksum как build artifacts. Push и запуск удалённого CI в этой сессии не выполнялись.

## Воспроизведение

Все команды — из единственного рабочего каталога. `[profile.dev] debug = 0, incremental = false` сохранён.

```sh
cd /Users/ila/Dev/liquid-player && cargo fmt --all -- --check && cargo clippy --workspace --all-targets --locked -- -D warnings
cd /Users/ila/Dev/liquid-player && mkdir -p .runtime/tmp && TMPDIR=/Users/ila/Dev/liquid-player/.runtime/tmp cargo test --workspace --all-targets --locked && cargo test --workspace --doc --locked
cd /Users/ila/Dev/liquid-player && node --test scripts/audio_ui.test.mjs scripts/beta_ui.test.mjs && python3 scripts/test_portable.py
cd /Users/ila/Dev/liquid-player && RC_x86_64_pc_windows_msvc=/opt/homebrew/opt/llvm/bin/llvm-rc cargo check --workspace --all-targets --target x86_64-pc-windows-msvc --no-default-features --locked
cd /Users/ila/Dev/liquid-player && RC_x86_64_pc_windows_msvc=/opt/homebrew/opt/llvm/bin/llvm-rc cargo clippy --workspace --all-targets --target x86_64-pc-windows-msvc --no-default-features --locked -- -D warnings
```

Каждый GUI-прогон имеет собственный жёсткий таймаут внутри harness:

```sh
cd /Users/ila/Dev/liquid-player && cargo build -p lumen-audio --locked && python3 scripts/run_native_smoke.py beta && python3 scripts/run_native_smoke.py audio && python3 scripts/run_native_smoke.py regression
cd /Users/ila/Dev/liquid-player && cargo build -p player-audio --example audio_acceptance --locked && python3 -c "import subprocess; subprocess.run(['target/debug/examples/audio_acceptance', '--local-only'], check=True, timeout=60)"
```

Выполненная release-сборка на Mac с подготовленными cargo-xwin, LLVM/lld и MSVC SDK:

```sh
cd /Users/ila/Dev/liquid-player && XWIN_CACHE_DIR=/Users/ila/Dev/liquid-player/.tools/xwin-sdk RC_x86_64_pc_windows_msvc=/opt/homebrew/opt/llvm/bin/llvm-rc PATH=/opt/homebrew/opt/llvm/bin:/opt/homebrew/opt/lld/bin:$PATH .tools/cargo-xwin/bin/cargo-xwin build -p lumen-audio --release --target x86_64-pc-windows-msvc --xwin-arch x86_64 --locked
```

`download_webview2.py` получает CAB с официальной страницы Microsoft, возобновляет HTTP Range download и проверяет длину/CAB перед распаковкой. Упаковщик не перезаписывает ZIP; для повторения используется новое имя:

```sh
cd /Users/ila/Dev/liquid-player && python3 scripts/package_portable.py --exe target/x86_64-pc-windows-msvc/release/lumen-audio.exe --webview2 .tools/webview2-complete/unpacked/Microsoft.WebView2.FixedVersionRuntime.159.0.4402.78.x64 --output dist-windows/Lumen-Audio-0.1.0-windows-x64-portable-rebuild.zip
```

## Снимки

Нативный run `.runtime/beta-smoke-1798816521053040000`, macOS Retina 2×. PNG скопированы без изменения байтов; размеры/хеши/происхождение — [provenance.json](screenshots/beta/provenance.json). Это содержимое WKWebView, без Windows chrome.

| Поверхность | Снимок |
|---|---|
| Раскрытый альбом | [beta-album.png](screenshots/beta/beta-album.png) |
| Альбом и правая панель | [beta-album-panel.png](screenshots/beta/beta-album-panel.png) |
| Аудионастройки | [beta-settings-audio.png](screenshots/beta/beta-settings-audio.png) |
| Вид | [beta-settings-appearance.png](screenshots/beta/beta-settings-appearance.png) |
| Synced Lyrics | [beta-lyrics.png](screenshots/beta/beta-lyrics.png) |
| Mini | [beta-mini.png](screenshots/beta/beta-mini.png) |
| Compact Player Bar | [beta-player-compact.png](screenshots/beta/beta-player-compact.png) |
| Wide Player Bar | [beta-player-wide.png](screenshots/beta/beta-player-wide.png) |
| Минимум 860×640 | [beta-minimum.png](screenshots/beta/beta-minimum.png) |
| Signal Path | [beta-signal-path.png](screenshots/beta/beta-signal-path.png) |

## Границы приёмки

Windows WebView/UI, повторные Mini cycles, аппаратный WASAPI Exclusive/SMTC и запись только в `data/` на чистом Windows-профиле здесь **не запускались**. Cross-check, release-линковка и path tests не заменяют приёмку на Windows 11. Живой LRCLIB не проверялся; HTTP-тесты используют офлайн-мок. Цифровая bit-perfect сертификация не заявляется.

Визуальная проверка выполнена резервным inline-проходом: независимый reviewer дважды не смог стартовать из-за недоступной модели (404). [BETA_UI_REVIEW.md](BETA_UI_REVIEW.md) фиксирует `disposition: ship` только для просмотренного macOS UI. Web-detector на нативных снимках не запускался. `.runtime/`, `target/`, `.tools/` и `dist-windows/` исключены из Git.
