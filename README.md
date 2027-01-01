# Lumen Audio

Локальный музыкальный плеер на Rust и Tauri v2 с настоящим нативным стеклом окна и небольшим статическим интерфейсом. macOS: CoreAudio, NSGlassEffectView на macOS 26+ с fallback на NSVisualEffectView. Windows: WASAPI shared, Acrylic с fallback на Mica; для обоих окон запрашиваются скругления Windows 11 через DWMWCP_ROUND. Весь звук обрабатывается в Rust независимо от WebView.

## Запуск на этом Mac

Собранное приложение: `target/debug/bundle/macos/Lumen Audio.app`. Откройте его в Finder или выполните:

```sh
open 'target/debug/bundle/macos/Lumen Audio.app'
```

Нажмите **Добавить музыку** и выберите свою папку. Плеер читает файлы и хранит индекс/обложки отдельно; исходные теги не меняются. Кнопка **Тестовая коллекция** создаёт шесть собственных тихих синусоидальных сигналов с обложками. Это инженерные сигналы, не музыкальные записи.

## Возможности

- FLAC, MP3, AAC/M4A, Ogg/Vorbis, Opus, WAV; теги, встроенные/локальные обложки, lyrics и ReplayGain через Lofty. Декодирование Symphonia; Opus через открытый Rust decoder symphonia-opus.
- Stereo float32 DSP, soft-knee limiter, громкость, ReplayGain Off / Track / Album, отдельный preamp и защита по известному peak. Выбранный отсутствующий тег даёт 0 dB без подмены Track/Album.
- 10/15 biquad EQ: gain ±18 dB, частота и Q каждой полосы, пресеты и интерактивная АЧХ. Параметры сглаживаются, смена конфигурации фильтров использует 25 ms crossfade.
- Единый CPAL output stream и SPSC ring на 65 536 stereo frames. Следующие треки декодируются заранее. На обычной границе треков устройство не переоткрывается; rubato sinc resampler сохраняет состояние между соседними треками одной исходной частоты.
- FFT2048, Hann window, 96 логарифмических bins, поток событий с целью 60 Hz; Canvas рисует столбики или волну из реальных магнитуд. При паузе спектр затухает.
- SQLite: добавление папок, повторное сканирование по mtime/size, поиск по тегам, альбомы/исполнители, избранное, плейлисты и редактирование очереди. Обложки сжимаются до JPEG 640 px.
- Dark Glass / Light Glass / Clear, амбиент по доминирующим цветам обложки, Now Playing, lyrics, отдельный Mini-Player поверх окон.
- Системные Play/Pause/Next/Previous и Now Playing metadata через Souvlaki. Физические медиаклавиши требуют отдельной проверки на конкретной системе.

Клавиши: **Space** — пауза, **⌘/Ctrl K** — поиск, **⌘/Ctrl ←/→** — предыдущий/следующий, **Escape** — закрыть панель или вернуться из Mini-Player.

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

CLI вызывается из временного npm cache. frontendDist указывает прямо на frontend/. В dev/test отключены debug symbols и incremental; release использует strip и thin LTO.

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

На Mac отдельно выполняется проверка Rust-ядра для MSVC:

```sh
cargo check -p player-audio --target x86_64-pc-windows-msvc --locked
cargo check -p player-library --target x86_64-pc-windows-msvc --no-default-features --locked
```

Вторая команда проверяет Rust-часть без сборки bundled SQLite C для Windows. Полная линковка SQLite, WebView2, приложения и установщиков выполняется на Windows runner с SDK. macOS .app и Windows installers пока не подписаны и не нотарифицированы.

## Импорт MusicBee

Выберите файл через **Импорт MusicBee**: .sde с секцией [Equalizer], XML .ini с распознанным ручным 10/15-band EQ либо локальный M3U/M3U8/PLS. Исходный файл открывается только для чтения. Плейлист индексирует только перечисленные доступные аудиофайлы, сохраняет порядок и повторы; соседние папки не сканируются. Интернет-адреса и XML DTD/entities отклоняются. Пути Windows на Mac нужно предварительно перенести/исправить.

Бинарная .mbl не импортируется: исследованная схема неполная. Экспортируйте плейлист из MusicBee в M3U. Smart ReplayGain All и параметры драйверов из MusicBee не переносятся автоматически.

## Данные и проверка

Стандартные каталоги Tauri app data: ~/Library/Application Support/audio.lumen.player на macOS, %APPDATA%/audio.lumen.player на Windows. Здесь находятся library.db, cover-cache/, dsp.json и явно созданная тестовая коллекция. LUMEN_DATA_DIR позволяет задать отдельный каталог для диагностики.

[Отчёт проверки](docs/VALIDATION.md), [аудиоспецификация](docs/AUDIO_SPEC.md), [дизайн-система](DESIGN.md), [снимки](docs/screenshots/).

Инженерные фикстуры лежат в crates/player-audio/tests/fixtures. scripts/create_test_fixtures.py создаёт их локально через FFmpeg. scripts/create_artwork.py генерирует оригинальные абстрактные обложки и иконку. Debug-only сценарий scripts/native_smoke.js проверяет собственные окна приложения при LUMEN_SMOKE_TEST=1; в release его команды запрещены.

## Границы текущей версии

CoreAudio и WASAPI работают в **shared mode**. Exclusive/ASIO, DSD/DoP, VST и bit-perfect certification не реализованы. Поддерживаются mono/stereo; многоканальные файлы явно отклоняются. Gapless зависит от корректных metadata delay/padding формата; поддержаны стандартные теги MP3/Opus и один unit-rate MP4 media edit. Сложные MP4 edit lists отклоняются, точный trim для произвольного ADTS AAC не обещается. Смена устройства и seek перестраивают источник; это не альбомные gapless-переходы. Seek читает от начала трека и на длинных файлах может быть медленным. Поиск использует SQLite LIKE; крупная реальная коллекция ещё не проходила нагрузочный тест.

Проект написан независимо по публичным аудиопринципам и текстовому MUSICBEE_AUDIT.md. Файлы, DLL, C# и ассеты из musicbee-research/vendor и decompiled не использовались. Лицензия исходного кода — MIT; зависимости имеют собственные открытые лицензии.
