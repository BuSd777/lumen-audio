# Lumen Audio

Локальный музыкальный плеер на Rust и Tauri v2 с настоящим нативным стеклом окна и небольшим статическим интерфейсом. macOS: CoreAudio, NSGlassEffectView на macOS 26+ с fallback на NSVisualEffectView. Windows: WASAPI shared и опциональный Exclusive, Acrylic с fallback на Mica; для обоих окон запрашиваются скругления Windows 11 через DWMWCP_ROUND. Весь звук обрабатывается в Rust независимо от WebView.

Ветка `feat/musicbee-parity` развивает 0.1.0. [Матрица MusicBee](PARITY_MATRIX.md) содержит 90 групп функций, ограничения и план волн. [Проверки аудиоэтапа](docs/AUDIO_VALIDATION.md) и [Волны 1](docs/PARITY_VALIDATION.md) отделены от исторического [релиза 0.1.0](RELEASE_READY.md).

## Запуск на этом Mac

Собранное приложение: `target/debug/bundle/macos/Lumen Audio.app`. Откройте его в Finder или выполните:

```sh
open 'target/debug/bundle/macos/Lumen Audio.app'
```

Нажмите **Добавить музыку** и выберите свою папку. Сканирование и Watch Folders читают файлы, хранят индекс/обложки отдельно. Запись тегов и организация файлов выполняются явным действием в редакторе/предпросмотре; оригиналы при записи тегов сохраняются рядом в `.lumen-….bak`. Кнопка **Тестовая коллекция** создаёт шесть собственных тихих синусоидальных сигналов с обложками. Это инженерные сигналы, не музыкальные записи.

## Возможности

- Native Rust: FLAC, WAV, ALAC, AAC/M4A, MP3, Ogg Vorbis, Opus, AIFF и lossless WavPack mono/stereo. Для редких APE/TAK/MPC/WMA можно явно выбрать локальный ffmpeg в «Аудиоинструменты → DSP». [Форматы и ограничения](docs/AUDIO_VALIDATION.md).
- CUE UTF-8/CP1251/Shift-JIS: виртуальные треки, теги листа, очередь и непрерывный decoder/SRC внутри образа; INDEX 00/01, PREGAP/POSTGAP, split export в конвертере.
- Встроенный BS.1770 / EBU R128 / ReplayGain 2 scanner: Track/Album LUFS и true peak, предпросмотр, запись через Lofty с оригинальными резервными копиями и проверяемый откат.
- «Аудиоинструменты»: Signal Path с фактическими частотой/форматом/режимом, независимый параметрический каскад, AutoEQ import/export и пресеты, Speed/Tempo/Pitch, Crossfeed, Silence Trimmer, L/R VU.
- Пакетная очередь конвертера: WAV/FLAC 16/24 bit, Opus, Ogg Vorbis; MP3/AAC — через выбранный локальный ffmpeg. Шаблоны, теги/обложки, опциональный RG/DSP, отмена и отказ заменять существующий файл. Рендер одного трека пока хранится в памяти.
- Stereo float32 DSP, soft-knee limiter, громкость, ReplayGain Off / Track / Album, отдельный preamp и защита по известному peak. Выбранный отсутствующий тег даёт 0 dB без подмены Track/Album.
- 10/15 biquad EQ: gain ±18 dB, частота и Q каждой полосы, пресеты и интерактивная АЧХ. Параметры сглаживаются, смена конфигурации фильтров использует 25 ms crossfade.
- Единый output stream и SPSC ring с запасом около 4 s (минимум 65 536 stereo frames; Crossfade увеличивает его). Следующие треки декодируются заранее. На обычной границе треков устройство не переоткрывается; rubato sinc resampler сохраняет состояние между соседними треками одной исходной частоты.
- Gapless при Crossfade 0; перекрытие 0–12 s с ReplayGain каждого источника до суммирования. WASAPI Exclusive и CoreAudio Integer/Hog запрашиваются опционально с Shared fallback. Direct PCM обходит DSP при совпадении rates и effective Exclusive; bit-perfect не сертифицирован.
- AutoEQ / Equalizer APO: PK, Low/High Shelf, Fc/Gain/Q и Preamp; сохранённые профили, баланс L/R. Есть открытый измеренный AutoEq-пресет realme Buds Air 7 Pro (ANC on), Regan Cipher/MIT. Для Air 8 Pro — только явно подписанная нейтральная отправная точка без измерений.
- FFT2048, Hann window, 96 логарифмических bins, поток событий с целью 60 Hz; Canvas рисует столбики или волну из реальных магнитуд. При паузе спектр затухает.
- SQLite: Watch Folders, incremental rescan/rename, Column Browser Жанр → Артист → Альбом, поиск, рейтинг 0–5, play/skip count, вероятные дубликаты. Умные плейлисты AND/OR, Auto-DJ, Play Next/Enqueue, импорт/экспорт M3U/M3U8/PLS.
- Lofty tag editor с массовой записью/сменой обложек и предпросмотр переноса файлов по шаблону; ID плейлистов сохраняются, `.lrc` следует за аудиофайлом. Обложки в кэше сжимаются до JPEG 640 px.
- Dark Glass / Light Glass / Clear, амбиент по цветам обложки, Now Playing, синхронные `.lrc`/SYLT (milliseconds) и USLT/Lyrics, Mini-Player поверх окон и Theater/Cover Fullscreen.
- Системные Play/Pause/Next/Previous и Now Playing metadata через Souvlaki. Физические медиаклавиши требуют отдельной проверки на конкретной системе.

Глобальные настраиваемые клавиши: **⌘/Ctrl Alt Space**, **⌘/Ctrl Alt ←/→**. Локальные: **Space** — пауза, **⌘/Ctrl K** — поиск, **⌘/Ctrl ←/→** — предыдущий/следующий, **Escape** — закрыть панель/Theater или вернуться из Mini-Player.

## Сборка

Нужен Rust stable (в этой сессии 1.100.0), системные средства сборки Tauri v2 и WebView. На macOS нужны Apple Command Line Tools; для Windows — MSVC Build Tools / Windows SDK и WebView2. Фронтенд не требует npm install и не имеет node_modules.

```sh
cargo test --workspace --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo fmt --all -- --check
npm exec --yes --package=@tauri-apps/cli@2.13.1 -- tauri build
```

Для быстрой локальной .app-сборки:

```sh
npm exec --yes --package=@tauri-apps/cli@2.13.1 -- tauri build --debug --bundles app
```

CLI вызывается из временного npm cache. frontendDist указывает прямо на frontend/. В dev/test отключены debug symbols и incremental; в dev оптимизированы rubato/player-audio для запаса realtime DSP/SRC. Release использует strip и thin LTO.

## Windows для друга

[Workflow](.github/workflows/build.yml) запускается при push в main, теге v*, pull request или вручную. Он проверяет форматирование, тесты всех workspace targets, doctests и Clippy, затем по умолчанию собирает только Windows x64 на windows-2022. Ручной запуск с `target=all` дополнительно собирает macOS arm64 на macos-latest; `target=windows` выбран по умолчанию, чтобы экономить минуты приватного репозитория. Rust зафиксирован на 1.100.0, Tauri CLI — на 2.13.1; зависимости берутся из Cargo.lock.

После загрузки репозитория на GitHub откройте **Actions → Test and build Lumen Audio → Run workflow**. В успешном запуске скачайте один из артефактов и распакуйте ZIP:

- **Lumen-Audio-windows-x64-exe** — NSIS-установщик `.exe` для друга с Windows 11.
- **Lumen-Audio-windows-x64-msi** — альтернативный MSI-установщик `.msi`.
- **Lumen-Audio-macos-arm64-dmg** — образ `.dmg` для Apple Silicon, только при `target=all`.

Достаточно установить один Windows-пакет. Наличие `.exe` и `.msi` проверяется раздельно; артефакты хранятся 14 дней. Главное окно сохраняет системные кнопки закрытия/сворачивания, Mini-Player остаётся отдельным окном поверх остальных. Acrylic, Mica и скругления применяются по возможности; при недоступности эффекта остаётся CSS Glass.

Для сборки на Windows с Rust 1.100.0, Node.js 24, MSVC Build Tools и Windows SDK:

```powershell
rustup target add x86_64-pc-windows-msvc
npm exec --yes --package=@tauri-apps/cli@2.13.1 -- tauri build --ci --target x86_64-pc-windows-msvc --bundles "nsis,msi" -- --locked
```

Установщики появятся в `target/x86_64-pc-windows-msvc/release/bundle/nsis/` и `msi/`. Полная Windows-сборка коммита `d70d621` прошла 1 января 2027 в приватном репозитории `BuSd777/lumen-audio`: [успешный запуск Actions](https://github.com/BuSd777/lumen-audio/actions/runs/53109076468). EXE и `SHA256SUMS.txt` сохранены локально в `dist-windows/`; каталог исключён из Git. [Краткий статус готовности](RELEASE_READY.md).

На Mac проверяется весь workspace и все targets для MSVC без линковки:

```sh
RC_x86_64_pc_windows_msvc=/opt/homebrew/opt/llvm/bin/llvm-rc \
  cargo check --workspace --all-targets --target x86_64-pc-windows-msvc --no-default-features --locked
RC_x86_64_pc_windows_msvc=/opt/homebrew/opt/llvm/bin/llvm-rc \
  cargo clippy --workspace --all-targets --target x86_64-pc-windows-msvc --no-default-features --locked -- -D warnings
```

Путь `llvm-rc` соответствует установленному Homebrew LLVM на этом Mac. `--no-default-features` отключает bundled SQLite C для cross-typecheck; это проверка типов, не Windows hardware. Полная линковка SQLite, WebView2, приложения и установщиков выполняется на Windows runner с SDK. macOS .app и Windows installers пока не подписаны и не нотарифицированы.

## Импорт MusicBee

Выберите файл через **Импорт MusicBee**: .sde с секцией [Equalizer], XML .ini с распознанным ручным 10/15-band EQ, AutoEQ/Equalizer APO `.txt`, DSP `.json` либо локальный M3U/M3U8/PLS. Исходный файл открывается только для чтения. Плейлист индексирует только перечисленные доступные аудиофайлы, сохраняет порядок и повторы; соседние папки не сканируются. Интернет-адреса и XML DTD/entities отклоняются. Пути Windows на Mac нужно предварительно перенести/исправить.

Бинарная .mbl не импортируется: исследованная схема неполная. Экспортируйте плейлист из MusicBee в M3U. Smart ReplayGain All и параметры драйверов из MusicBee не переносятся автоматически.

## Данные и проверка

Стандартные каталоги Tauri app data: ~/Library/Application Support/audio.lumen.player на macOS, %APPDATA%/audio.lumen.player на Windows. Здесь находятся library.db, cover-cache/, dsp.json, preferences.json, eq-profiles.json и явно созданная тестовая коллекция. LUMEN_DATA_DIR позволяет задать отдельный каталог для диагностики.

[Отчёт проверки](docs/VALIDATION.md), [аудиоспецификация](docs/AUDIO_SPEC.md), [дизайн-система](DESIGN.md), [снимки](docs/screenshots/).

Инженерные фикстуры лежат в crates/player-audio/tests/fixtures. scripts/create_test_fixtures.py создаёт их локально через FFmpeg. scripts/create_artwork.py генерирует оригинальные абстрактные обложки и иконку. Debug-only сценарий scripts/native_smoke.js проверяет собственные окна приложения при LUMEN_SMOKE_TEST=1; в release его команды запрещены.

## Границы текущей ветки

Shared CoreAudio проверен живым приложением. WASAPI Exclusive использует event-driven wasapi, integer/float negotiation и MMCSS Pro Audio; MSVC typecheck/Clippy не заменяет Windows hardware-прогон. CoreAudio Hog проверяет physical integer/float формат и владение после старта; на встроенном выходе наушников подтверждён Hog float32. Внутренний PCM float32: Direct не гарантирует сохранения исходного PCM32. Signal Path не показывает подтверждённый Bit-Perfect без цифрового loopback. ASIO, DSD/DoP, VST/Winamp bridge, CD и device sync отсутствуют.

Поддерживаются mono/stereo; многоканальные файлы явно отклоняются. Gapless зависит от metadata delay/padding; поддержаны стандартные теги MP3/Opus и один unit-rate MP4 media edit. Сложные MP4 edit lists отклоняются, точный trim произвольного ADTS AAC не обещается. Смена устройства и seek перестраивают источник. Seek читает от начала трека и на длинных файлах может быть медленным. Крупная реальная коллекция ещё не проходила нагрузочный тест. Остаток — в [матрице паритета](PARITY_MATRIX.md).

Проект написан независимо по публичным аудиопринципам и текстовым отчётам musicbee-research: MUSICBEE_AUDIT.md, README, evidence/INVENTORY.md и provenance.json прочитаны read-only. DLL, C#, vendor/decompiled и чужие ассеты не использовались. Лицензия исходного кода — MIT; зависимости имеют собственные открытые лицензии.
