# Lumen Audio

**Your music, in a different light.**

Локальный музыкальный плеер для macOS и Windows: интерфейс Liquid Glass, обложки с цветным амбиентом и независимый аудиодвижок на Rust. Медиатека, очередь, эквалайзер и Mini-Player — в одном приложении на Tauri v2.

[Скачать v0.1.0](https://github.com/BuSd777/lumen-audio/releases/tag/v0.1.0) · [Статус проверок](RELEASE_READY.md) · [Лицензия MIT](LICENSE)

![Lumen Audio: библиотека в теме Dark Glass на macOS](docs/screenshots/native-window.png)

*Снимок macOS с оригинальными демонстрационными обложками и явно обозначенными тестовыми сигналами.*

## Установка

| Платформа | Требования | Получение |
| --- | --- | --- |
| Windows 11 x64 | Microsoft Edge WebView2 Runtime | Готовые EXE и MSI в [релизе v0.1.0](https://github.com/BuSd777/lumen-audio/releases/tag/v0.1.0) |
| macOS Apple Silicon | macOS 12+; NSGlassEffectView на macOS 26+, NSVisualEffectView на более ранних версиях | Готовый DMG в [релизе v0.1.0](https://github.com/BuSd777/lumen-audio/releases/tag/v0.1.0); [сборка из исходников](#macos-apple-silicon) |

Для Windows достаточно установить **один** пакет: NSIS `.exe` или альтернативный `.msi`. На macOS откройте `.dmg` и перенесите `Lumen Audio.app` в `Applications`. Контрольные суммы EXE, MSI и DMG опубликованы в `SHA256SUMS.txt` рядом с установщиками.

**Windows SmartScreen:** установщики пока не имеют цифровой подписи издателя, поэтому Windows может показать предупреждение о неизвестном приложении. Перед запуском проверьте источник загрузки и SHA-256 файла. Успешная сборка в CI подтверждена; установка, WASAPI, медиаклавиши и оформление на Windows 11 ещё требуют проверки на устройстве.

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

Нужен Rust stable (проверена версия 1.100.0), системные средства сборки Tauri v2 и WebView. На macOS нужны Apple Command Line Tools; для Windows — MSVC Build Tools / Windows SDK и WebView2. Фронтенд не требует npm install и не имеет node_modules.

```sh
cargo test --workspace --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo fmt --all -- --check
npm exec --yes --package=@tauri-apps/cli@2.13.1 -- tauri build
```

### macOS Apple Silicon

На Mac с Apple Silicon команда создаёт нативный `.app` для текущей архитектуры:

```sh
npm exec --yes --package=@tauri-apps/cli@2.13.1 -- tauri build --debug --bundles app
open 'target/debug/bundle/macos/Lumen Audio.app'
```

CLI вызывается из временного npm cache. frontendDist указывает прямо на frontend/. В dev/test отключены debug symbols и incremental; release использует strip и thin LTO.

## Windows 11 x64

[Workflow](.github/workflows/build.yml) запускается при push в main, теге v*, pull request или вручную. Он проверяет форматирование, тесты всех workspace targets, doctests и Clippy, затем по умолчанию собирает Windows x64 на windows-2022. Ручной запуск с `target=all` дополнительно собирает macOS arm64 на macos-latest. Rust зафиксирован на 1.100.0, Tauri CLI — на 2.13.1; зависимости берутся из Cargo.lock.

Для готовой версии используйте [GitHub Release](https://github.com/BuSd777/lumen-audio/releases/tag/v0.1.0). Для самостоятельного CI-билда откройте **Actions → Test and build Lumen Audio → Run workflow**, затем скачайте и распакуйте нужный артефакт:

- **Lumen-Audio-windows-x64-exe** — NSIS-установщик `.exe` для Windows 11 x64.
- **Lumen-Audio-windows-x64-msi** — альтернативный MSI-установщик `.msi`.
- **Lumen-Audio-macos-arm64-dmg** — образ `.dmg` для Apple Silicon, только при `target=all`.

Достаточно установить один Windows-пакет. Наличие `.exe` и `.msi` проверяется раздельно; артефакты хранятся 14 дней. Главное окно сохраняет системные кнопки закрытия/сворачивания, Mini-Player остаётся отдельным окном поверх остальных. Acrylic, Mica и скругления применяются по возможности; при недоступности эффекта остаётся CSS Glass.

Для сборки на Windows с Rust 1.100.0, Node.js 24, MSVC Build Tools и Windows SDK:

```powershell
rustup target add x86_64-pc-windows-msvc
npm exec --yes --package=@tauri-apps/cli@2.13.1 -- tauri build --ci --target x86_64-pc-windows-msvc --bundles "nsis,msi" -- --locked
```

Установщики появятся в `target/x86_64-pc-windows-msvc/release/bundle/nsis/` и `msi/`. Опубликованные Windows-пакеты собраны 1 января 2027 из коммита `d70d621`: [успешный запуск Actions](https://github.com/BuSd777/lumen-audio/actions/runs/53109076468). После него менялась только документация. [Краткий статус готовности](RELEASE_READY.md).

На Mac отдельно выполняется проверка Rust-ядра для MSVC:

```sh
cargo check -p player-audio --target x86_64-pc-windows-msvc --locked
cargo check -p player-library --target x86_64-pc-windows-msvc --no-default-features --locked
```

Вторая команда проверяет Rust-часть без сборки bundled SQLite C для Windows. Полная линковка SQLite, WebView2, приложения и установщиков выполняется на Windows runner с SDK. Windows-установщики не подписаны; macOS-сборка не подписана и не нотарифицирована.

## Импорт MusicBee

Выберите файл через **Импорт MusicBee**: .sde с секцией [Equalizer], XML .ini с распознанным ручным 10/15-band EQ либо локальный M3U/M3U8/PLS. Исходный файл открывается только для чтения. Плейлист индексирует только перечисленные доступные аудиофайлы, сохраняет порядок и повторы; соседние папки не сканируются. Интернет-адреса и XML DTD/entities отклоняются. Пути Windows на Mac нужно предварительно перенести/исправить.

Бинарная .mbl не импортируется. Экспортируйте плейлист из MusicBee в M3U. Smart ReplayGain All и параметры драйверов из MusicBee не переносятся автоматически.

## Данные и проверка

Стандартные каталоги Tauri app data: ~/Library/Application Support/audio.lumen.player на macOS, %APPDATA%/audio.lumen.player на Windows. Здесь находятся library.db, cover-cache/, dsp.json и явно созданная тестовая коллекция. LUMEN_DATA_DIR позволяет задать отдельный каталог для диагностики.

[Отчёт проверки](docs/VALIDATION.md), [аудиоспецификация](docs/AUDIO_SPEC.md), [дизайн-система](DESIGN.md), [снимки](docs/screenshots/).

Инженерные фикстуры лежат в crates/player-audio/tests/fixtures. scripts/create_test_fixtures.py создаёт их локально через FFmpeg. scripts/create_artwork.py генерирует оригинальные абстрактные обложки и иконку. Debug-only сценарий scripts/native_smoke.js проверяет собственные окна приложения при LUMEN_SMOKE_TEST=1; в release его команды запрещены.

## Границы текущей версии

CoreAudio и WASAPI работают в **shared mode**. Exclusive/ASIO, DSD/DoP, VST и bit-perfect certification не реализованы. Поддерживаются mono/stereo; многоканальные файлы явно отклоняются. Gapless зависит от корректных metadata delay/padding формата; поддержаны стандартные теги MP3/Opus и один unit-rate MP4 media edit. Сложные MP4 edit lists отклоняются, точный trim для произвольного ADTS AAC не обещается. Смена устройства и seek перестраивают источник; это не альбомные gapless-переходы. Seek читает от начала трека и на длинных файлах может быть медленным. Поиск использует SQLite LIKE; крупная реальная коллекция ещё не проходила нагрузочный тест.

Проект реализован независимо на открытых Rust-библиотеках. Код, бинарники и ресурсы MusicBee в репозиторий не включены. Демонстрационные обложки и тестовые сигналы созданы для Lumen Audio; сторонняя музыка не распространяется. Лицензия исходного кода — [MIT](LICENSE); зависимости имеют собственные открытые лицензии.
