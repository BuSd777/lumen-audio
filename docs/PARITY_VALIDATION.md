# Проверка feat/musicbee-parity

Срез: **1 января 2027**, Asia/Tomsk. macOS 27.3 arm64, MacBook Pro M1 Pro, Rust/Cargo 1.100.0, Apple Command Line Tools, Node.js. Работа начата с чистого `main` на `aeef922`, просмотрены `git status`, последние пять доступных коммитов (в истории было четыре), README и RELEASE_READY. Создана `feat/musicbee-parity`; `main` и remote не менялись.

Функциональная оценка: **44,4% (40/90)** против 23,9% (21,5/90) по равновесной [матрице](../MUSICBEE_PARITY.md). Это охват функций по опубликованной методике. Полное совпадение MusicBee, завершение всех пунктов В1 и готовность нового Windows installer не заявляются.

## Rust, JS и MSVC

Успешно выполнены на окончательном коде:

```sh
cargo test --workspace --all-targets --locked
cargo test --workspace --doc --locked
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
```

**32 Rust-теста:** 17 audio/DSP unit, 2 decoding integration, 4 library unit, 9 новых комплексных library integration. Examples собираются как test targets; живые probes запускаются отдельно. Doctests пока нет (0, успешный harness). Все восемь frontend/scripts JS-файлов прошли `node --check`.

| Область | Проверка |
|---|---|
| Gapless | Точные PCM и markers на границе двух WAV, SRC whole/split с той же длиной и samples |
| Crossfade | Zero bypass, точная длина перекрытия/endpoints, coherent gain без ступени, короткие треки без потери хвоста |
| ReplayGain/DSP | Off/Track/Album, отсутствующие и некорректные теги, peak/preamp/clipping, отдельный RG источников в overlap, баланс, EQ smoothing/geometry |
| Direct/output | Обход EQ/volume/limiter только при совпадении rates и effective Exclusive; hardware Xrun учитывается, fatal error останавливает |
| SQLite/rules | AND/OR, кириллица, типы/глубина, parameter binding/injection, рейтинг/счётчики, миграция JSON-кэша без потери stats, динамические playlists и Auto-DJ exclusions |
| Watch Folders | Реальные native create/rename/remove, сохранение rating/ID, первоначальная сверка offline-изменений |
| Tags/artwork | Пакетная запись, оригинальные .bak, тот же декодированный PCM, смена/удаление обложки, сохранение ID/stats |
| Организация | Шаблоны, reserved names/traversal/collisions, audio+.lrc, playlist IDs; deferred SQLite commit error возвращает оба файла |
| Lyrics | LRC multi timestamps/offset/seek, embedded SYLT millisecond frames, USLT, приоритет sidecar |
| Playlist/EQ import | M3U/M3U8/PLS UTF-8/BOM/order/duplicates round-trip, URL rejection, numeric FileN; PK/shelves Fc/Gain/Q/Preamp, bundled AutoEq data |

MSVC cross-typecheck и Clippy **всего workspace со всеми targets**, включая Tauri, новые WASAPI COM API, Windows file identity, глобальные хоткеи и SMTC bindings:

```sh
RC_x86_64_pc_windows_msvc=/opt/homebrew/opt/llvm/bin/llvm-rc \
  cargo check --workspace --all-targets --target x86_64-pc-windows-msvc --no-default-features --locked
RC_x86_64_pc_windows_msvc=/opt/homebrew/opt/llvm/bin/llvm-rc \
  cargo clippy --workspace --all-targets --target x86_64-pc-windows-msvc --no-default-features --locked -- -D warnings
```

`--no-default-features` отключает bundled SQLite C только для проверки с Mac. Эти команды проверяют типы и lint, **не линкуют Windows EXE и не запускают Windows hardware**. Обычная Windows CI-сборка использует default `bundled-sqlite`, MSVC SDK и WebView2. Исторический installer 0.1.0 не содержит эту волну; новый Actions-run не запускался, push не выполнялся.

Единственное внешнее предупреждение macOS — future-incompatibility `block v0.1.6` из media bindings; текущие Clippy с `-D warnings` проходят.

## Живой CoreAudio

Использованы только собственные тихие инженерные WAV и собственные codec fixtures, никакие музыкальные записи из сети или пользовательской медиатеки не открывались. Probes выполнены вне sandbox последовательно, с закрытым тестовым GUI. Исходные временные WAV удаляются `tempfile`.

| Probe | Окончательный результат |
|---|---|
| `audio_probe` | WAV/FLAC/MP3/M4A/Vorbis/Opus, output 44100 Hz, 1 stream, **0 underruns**, error None, FFT peak 0.4751; Внешние наушники |
| `transport_probe` | WAV 48/44.1/48 kHz, repeated seek, 15-band EQ, explicit output switch, достигнут index 2, 2 streams, **0 underruns**, error None; realme Buds Air8 Pro |
| `parity_probe` | 1.5 s Crossfade с разным RG и 44.1/48/44.1 kHz, все три трека, 1 stream, **0 underruns**; затем opt-in Exclusive отказал по integer hardware format и продолжил Shared, 2 streams, **0 underruns**, error None; realme Buds Air8 Pro |

Сохранён [вывод probes](parity-probes.txt), инвентаризация прочих устройств опущена. При выполнении система выбрала realme как default output; код не менял системное default device.

Перед исправлениями обнаружены ring starvation при mixed-rate переходе в debug и CPAL hardware overload при native window/output changes. Увеличен prefetch, оптимизированы rubato/player-audio в dev, Shared запрашивает поддерживаемый buffer quantum до 1024 frames. Xrun теперь считается в общем счётчике и не замалчивается/не сбрасывается. Предыдущие неуспешные отчёты сохранены только в игнорируемой `.runtime/`, они не выдаются за успешные. Нулевой результат относится к финальным прогонам, не гарантирует его под любой системной нагрузкой.

Успешный Integer/Hog и настоящий bit-perfect не доказаны: оба текущих устройства отклонили подходящий physical integer format. Внутри float32, исходный PCM32 может потерять точность, mixed-rate queue использует SRC. Для завершения нужны подходящий DAC и digital loopback.

## Нативное приложение и снимки

`cargo build -p lumen-audio --locked` прошёл на Mac. Дополнительно Tauri CLI 2.13.1 собрал финальный debug bundle `target/debug/bundle/macos/Lumen Audio.app` (62,35 MiB), включая новый профиль; bundle остаётся вне Git. Финальный GUI smoke запущен с отдельным `LUMEN_DATA_DIR=.runtime/parity-5`, `LUMEN_SMOKE_TEST=1`; не трогает обычную пользовательскую БД. Итог — **30/30 checks**, `error: null`, `errors: []`, **0 underruns**, 2 stream opens только после явного выбора устройства, около **59,97 FFT events/s**. Полный [машиночитаемый отчёт](parity-native-smoke-report.json) сохранён без нативного номера окна.

Проверены реальные NSGlassEffectView, index/search, каскад Browser, rating/smart SQL, сохранение dynamic playlist, native global shortcut registration, фактическая output FFT, pause/resume/seek, LRC highlight после seek, Theater, 10/15 EQ, RG Album, append/Play Next, темы, минимум 860×640, Mini-Player, device switch, UI tag write с .bak и preferences. Физические комбинации клавиш и медиа-кнопки не нажимались: регистрация не равна их end-to-end проверке.

После GUI-прогона добавлены открытые числовые данные AutoEq Air 7 Pro и их parser assertions; остальной macOS аудио/UI код не менялся. Profile parser проверен тестом; успешная аппаратная АЧХ-коррекция на Air 8 Pro не подразумевается.

Восемь снимков получены из живых Tauri WKWebView, просмотрены: [основной](screenshots/parity/main.png), [Browser](screenshots/parity/browser.png), [Lyrics](screenshots/parity/lyrics.png), [Mini-Player](screenshots/parity/mini-player.png), [Smart](screenshots/parity/smart.png), [Theater](screenshots/parity/theater.png), [настройки](screenshots/parity/settings.png), [EQ при минимальной ширине](screenshots/parity/eq-minimum.png). Для каждого сохранён JSON provenance и embedded origin; RGBA-пиксели при переносе не изменены. Снимки содержат собственные обложки, сигналы и тестовый текст.

Это WebView snapshots без нативной рамки окна; `native_effect` отдельно подтверждён приложением. Windows Acrylic/Mica и DWMWCP_ROUND код сохранён, но Windows 11 screenshot/install/реальные SMTC/медиаклавиши и Exclusive hardware остаются незавершённой проверкой.

## Происхождение и данные

`~/Dev/musicbee-research/` использовался только на чтение: MUSICBEE_AUDIT, README, evidence/INVENTORY и provenance. `vendor/`, `decompiled/`, SDK, DLL и чужой исходный код не открывались/не копировались. Перенесены требования и общеизвестные принципы, не закрытый движок.

Дополнительные данные — один открытый числовой [AutoEq preset](../presets/autoeq/) realme Buds Air 7 Pro ANC on с MIT license, автором измерения и immutable source commit; WAV/impulse files не загружались. Для Air 8 Pro измерений нет.

В Git входят исходники, отчёты, собственные снимки и лицензированные EQ-данные. `.runtime/`, `target/`, SQLite БД, staging/backup тестовых файлов, установщики и tooling исключены. Пользовательские медиа, исследовательские файлы, SSH/zsh и инфраструктура не менялись.
