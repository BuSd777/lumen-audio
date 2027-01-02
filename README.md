# Lumen Audio

**Audiophile music player / Аудиофильский плеер на Rust.**

Ваша коллекция, прозрачный аудиотракт и Liquid Glass без перегруженных настроек.

Звук декодируется и обрабатывается в Rust независимо от WebView. CoreAudio, WASAPI Exclusive, фактический Signal Path, Parametric / AutoEQ и EBU R128 помогают понимать, что происходит между файлом и устройством.

Опубликован **v0.2.0-beta.1**; эта ветка готовит **v0.2.0-beta.2**. Базовая версия приложения остаётся **0.2.0**, канал beta.2 указан в имени пакета и release tag. [Релизы и загрузки](https://github.com/rileysh-dev/lumen-audio/releases) · [Actions](https://github.com/rileysh-dev/lumen-audio/actions) · [Матрица MusicBee](PARITY_MATRIX.md) · [Финальные проверки и скриншоты](docs/POLISH_VALIDATION.md).

## English

Lumen Audio is an **audiophile music player** for Windows and macOS, built with Rust. Audio decoding and processing run independently of the WebView UI. Inspect the actual Signal Path, WASAPI Exclusive / CoreAudio output, DSP and ReplayGain; the bit-perfect indicator describes the effective mode, without claiming hardware loopback certification.

**Preparing v0.2.0-beta.2:** Windows **Portable Lite** uses the system **Microsoft Evergreen WebView2 Runtime (x64)**. Download `Lumen-Audio-0.2.0-beta.2-windows-x64-portable-lite.zip` and `SHA256SUMS.txt` from the same release, verify the SHA-256, extract the entire folder to a writable location and run `Lumen-Audio-Portable.exe`. Keep `portable.flag` and `data/` beside it. If Evergreen is missing, install the official runtime and retry; Lite does not install it automatically. Portable Full with a fixed runtime, plus NSIS/MSI installers, is an optional manual CI build (`full_bundle=true`) and is uploaded separately.

CI rejects a Lite ZIP larger than **80 MiB (83,886,080 bytes)**. The actual beta.2 size and Windows 11 results remain pending CI and tester acceptance. Preserve your own `data/` when updating; never share it. See the [beta.2 checklist](docs/BETA2_CHECKLIST.md) and [release notes](docs/RELEASE_NOTES_0.2.0-beta.2.md).

## Скачать и запустить

### Windows Portable Lite ZIP · beta.2

1. После публикации beta.2 скачайте **Lumen-Audio-0.2.0-beta.2-windows-x64-portable-lite.zip** и **SHA256SUMS.txt** из одного релиза. Сверьте SHA-256 по [инструкции](docs/BETA2_CHECKLIST.md#размер-и-sha-256).
2. Нужен системный **Microsoft Evergreen WebView2 Runtime x64**. Если его нет, установите [официальный runtime Microsoft](https://developer.microsoft.com/microsoft-edge/webview2/) и повторите запуск. Lite не устанавливает runtime автоматически.
3. Распакуйте **всю папку** в доступное для записи место и запустите **Lumen-Audio-Portable.exe**. Сам плеер не требует установки.

В Lite входят только **Lumen-Audio-Portable.exe**, **LICENSE**, **README.txt**, **portable.flag** и пустая **data/**. Fixed WebView2 в архив не включён; CI останавливается при размере ZIP **больше 80 MiB**. Фактический размер beta.2 появится после облачной сборки. Без соседнего fixed runtime существующий код запуска использует системный WebView2.

**Portable Full** с соседней **WebView2/** и установщики NSIS/MSI собираются только через ручной запуск Actions с **full_bundle=true**. Отдельный артефакт **lumen-audio-windows-x64-full** содержит ZIP **Lumen-Audio-0.2.0-beta.2-windows-x64-portable-full.zip** и установщики. Full предназначен в том числе для запуска без системного Evergreen и без интернета; лимит Lite на него не распространяется. Установщики при отсутствии Evergreen используют загрузочный bootstrapper и требуют интернета.

Медиатека, настройки, DSP, профили EQ, подписки, позиции эпизодов, очередь скробблинга, журнал Undo, кэш, логи и профиль WebView остаются в **./data/**. Недоступный для записи каталог вызывает ошибку без молчаливого переноса данных в AppData.

Для обновления закройте приложение, распакуйте новую версию **в отдельную папку** и перенесите копию своей data/. Исходная музыка остаётся по выбранным путям; они должны быть доступны. **Не передавайте свою data/ другим людям:** там могут быть ключи подключений. Для Full обновляйте весь пакет вместе с fixed runtime. В опубликованном beta.1 ZIP использовался именно fixed WebView2; отсутствие WebView2/ в Lite beta.2 ожидаемо.

### macOS

Готовый **.dmg** для Apple Silicon опубликован в 0.1.0. Новый CI готовит macOS arm64 .app.zip и .dmg для черновика beta.2; их работоспособность ещё нужно подтвердить облачной сборкой и приёмкой. Откройте DMG, перенесите **Lumen Audio.app** в Applications и запустите. Минимальная macOS — 12. На macOS 26+ используется NSGlassEffectView, на более старых — NSVisualEffectView. Главное окно Windows использует Acrylic / Mica с CSS fallback; Mini сохраняет прозрачные углы.

Пакеты **не подписаны и не нотарифицированы**. SmartScreen / Gatekeeper могут потребовать явного разрешения запуска. Проверяйте источник и SHA256SUMS.txt; отключать системную защиту целиком не требуется.

## Звук и медиатека

- **Bit-Perfect / Direct PCM.** Опциональный обход DSP при прозрачных настройках, совпадении частот и реально активном Exclusive. Signal Path показывает фактическую обработку. Цифровая bit-perfect сертификация не заявляется; внутренний PCM — float32, сохранность исходного PCM32 не гарантируется.
- **WASAPI Exclusive:** event-driven вывод, integer / float negotiation и MMCSS Pro Audio. **CoreAudio:** Shared и опциональный Hog с проверкой владения и physical format. При недоступности — Shared fallback с объяснением в Signal Path.
- **Parametric EQ / AutoEQ:** 10/15 полос, независимый параметрический каскад, PK / Low Shelf / High Shelf, Fc / Gain / Q / Preamp, Equalizer APO import / export и пользовательские профили. Для realme Buds Air 7 Pro есть измеренный AutoEq; для Air 8 Pro — явно подписанная нейтральная отправная точка.
- **EBU R128 / BS.1770 / ReplayGain 2:** Track / Album LUFS и true peak, предпросмотр, резервные копии и откат записи тегов. RG Off / Track / Album, preamp и peak protection; отсутствующий тег не подменяется другим режимом.
- Native FLAC, WAV, ALAC, AAC/M4A, MP3, Ogg Vorbis, Opus, AIFF и lossless WavPack mono/stereo. Для APE / TAK / MPC / WMA можно явно выбрать локальный ffmpeg. Конвертер: WAV / FLAC / Opus / Vorbis; MP3 / AAC — через ffmpeg.
- **CUE:** UTF-8 / CP1251 / Shift-JIS, виртуальные треки, INDEX 00/01, PREGAP / POSTGAP, непрерывный decoder/SRC внутри образа и split export.
- Gapless при Crossfade 0; crossfade 0–12 с, rubato sinc SRC, Speed / Tempo / Pitch, Crossfeed, Silence Trimmer, L/R VU и FFT реального выхода. Обычная граница локальных треков не переоткрывает устройство.
- SQLite, Watch Folders, поиск, Жанр → Артист → Альбом, рейтинг, play / skip count, умные плейлисты AND / OR, Auto-DJ, Play Next / Enqueue и M3U / M3U8 / PLS. Альбом раскрывается в полный нумерованный список по disc / track.
- **Synced Lyrics:** .lrc / ELRC с timing слов, ID3 SYLT / USLT, Vorbis / FLAC и MP4 lyrics; белая подсветка без рамки, автопрокрутка и seek по строке. Опциональный LRCLIB ищет отсутствующий текст по метаданным и длительности.
- **Оформление:** крупная обложка и компактные строки альбома, воспроизведение кликом, мягкий ambient из цветов обложки; боковые настройки, четыре встроенных шрифта (Nunito Sans, Manrope, Rubik, Golos Text) и импорт своего, отдельно для интерфейса и текста. Signal Path включает чистый тракт одной кнопкой; диагностика ASIO / FlexASIO доступна в настройках аудио.
- Dark / Light / Clear Glass, цвет обложки, Now Playing, отдельный Mini-Player, Theater, **Compact / Wide bar**, правая панель «Очередь + Слова», медиаклавиши и восстановление позиции при запуске.

## Радио, подкасты и полезный паритет MusicBee

| Где | Возможности |
|---|---|
| **Радио и подкасты → Радио** | Свой HTTP(S) MP3 / AAC / Ogg / Icecast поток, удалённый или локальный M3U / PLS, несколько станций из плейлиста, избранное. Тот же Rust-движок, ICY metadata-блоки отделяются от аудио. |
| **Радио и подкасты → Подкасты** | RSS / Atom, эпизоды, ручное обновление, локальная загрузка и автоматическая позиция. Обновление RSS сохраняет ID и закладку. Отписка сохраняет эпизоды и позиции. |
| **Настройки → Подключения** | Last.fm / ListenBrainz, локальная офлайн-очередь с отдельными подтверждениями, автоматическими повторами и ручным retry. Пауза и seek не засчитываются как прослушивание. |
| **Выбранные треки → Файлы** | Auto-Organize по теговому шаблону. Обязательный dry-run, проверка конфликтов, перенос .lrc и сохранение ID / ссылок плейлистов. |
| **Файлы и устройства → Журнал и Undo** | Постоянный журнал до перемещения, пути каждого файла / sidecar и SHA-256. Undo проверяет содержимое и свободные исходные пути; поддерживает незавершённые операции. |
| **Дубликаты** | SHA-256 идентичных байтов и название / исполнитель / длительность ±1 с. Хешируются кандидаты одинакового размера. Ошибки чтения видны, кнопок удаления нет. |
| **Файлы и устройства → На устройство** | Библиотека / очередь / плейлист → Android-смартфон / планшет, Hi-Fi / DAP плеер или сменный диск / USB-флешка / папка. Dry-run, оригиналы, относительный M3U8, проверка SHA-256 и пропуск совпавших файлов. Обновляются только собственные неизменённые копии; чужие / изменённые файлы дают конфликт. Удаления нет. |
| **Рабочие вкладки** | Независимые представления библиотеки / плейлистов с поиском и фильтрами. Состояние сохраняется. ⌘/Ctrl T — новая, ⌘/Ctrl W — закрыть внутреннюю, Ctrl Tab — следующая. |

Last.fm требует собственные API key, shared secret и **уже авторизованный session key**; ListenBrainz — пользовательский token. Пустые поля сохраняют ранее введённые значения. «Забыть ключи» выключает отправку, сохраняя очередь. Ключи хранятся локально без шифрования; на Unix файлы создаются с правами 0600. В bootstrap и ответы Remote API они не включаются.

Скробблинг учитывает локальную музыку длиннее 30 секунд после половины длительности или 4 минут фактического воспроизведения. Радио без разметки композиций и подкасты не скробблятся. При потере ответа после принятия записи возможен повтор: exactly-once через сеть не гарантируется.

## Локальный Remote API

**Настройки → Подключения → Локальный пульт.** По умолчанию выключен; при включении слушает **127.0.0.1:18732**. LAN — отдельный тумблер для 0.0.0.0. HTTP без TLS предназначен для доверенной домашней сети; токен даёт управление воспроизведением. Показать / заменить токен можно отдельной кнопкой. Замена отключает старый токен.

| Метод / путь | JSON |
|---|---|
| GET /v1/status | Трек, позиция, volume, playing / buffering, rate, underruns |
| GET /v1/queue | ID и метаданные без локальных путей |
| POST /v1/transport | {"action":"play"}; также pause, toggle, next, previous |
| POST /v1/seek | {"position":60}; прямой эфир не перематывается |
| POST /v1/volume | {"volume":0.5}; диапазон 0–1 |

Каждый запрос требует **Authorization: Bearer <токен>**, POST — **Content-Type: application/json**. Cross-origin запросы браузера, chunked bodies и слишком большие запросы отклоняются. API не предоставляет чтение файлов, запуск команд или изменение библиотеки.

## Сборка и запуск из исходников

Нужны **Rust 1.100.0**, Node.js 24 и Python 3.11+ для проверок / упаковки. Rust-зависимости фиксированы в Cargo.lock. Frontend — статические ES-модули, **npm install не нужен**.

- macOS: Xcode Command Line Tools (xcode-select --install).
- Windows x64: MSVC Build Tools, workload Desktop development with C++, Windows SDK и WebView2 для установленной / dev-версии.

Команды выполняются **из корня клонированного репозитория**:

~~~sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --all-targets --locked
cargo test --workspace --doc --locked
node --test scripts/audio_ui.test.mjs scripts/beta_ui.test.mjs scripts/services_ui.test.mjs scripts/polish_ui.test.mjs
python3 scripts/test_portable.py
~~~

На Windows используйте python вместо python3, если так называется интерпретатор.

Разработка:

~~~sh
npm exec --yes --package=@tauri-apps/cli@2.13.1 -- tauri dev
~~~

macOS .app / .dmg:

~~~sh
npm exec --yes --package=@tauri-apps/cli@2.13.1 -- tauri build --bundles app,dmg -- --locked
~~~

Windows PowerShell, установщики:

~~~powershell
rustup target add x86_64-pc-windows-msvc
npm exec --yes --package=@tauri-apps/cli@2.13.1 -- tauri build --ci --target x86_64-pc-windows-msvc --bundles "nsis,msi" -- --locked
~~~

Результат — target/release/bundle/ либо target/<target>/release/bundle/ при явном target. Portable Lite упаковывается в CI по явному списку файлов; вручную копировать target/ в ZIP не нужно. Для Portable Full после Windows-сборки:

~~~powershell
python scripts/download_webview2.py target/portable-webview2
python scripts/package_portable.py --exe target/x86_64-pc-windows-msvc/release/lumen-audio.exe --webview2 "<путь к распакованному fixed WebView2 из предыдущей команды>" --version 0.2.0-beta.2 --output dist-windows/Lumen-Audio-0.2.0-beta.2-windows-x64-portable-full.zip
~~~

Единственный [workflow](.github/workflows/lumen-audio-ci.yml) проверяет Windows x64 и macOS arm64, использует Swatinem/rust-cache и сохраняет артефакты на 7 дней. По умолчанию Windows собирается без установщиков: только Portable Lite ≤ 80 MiB; macOS — .app.zip + .dmg. Ручной параметр full_bundle=true добавляет отдельный Windows Full ZIP с fixed WebView2 и NSIS/MSI. SHA-256 проверяется перед загрузкой артефактов и повторно при сборке релиза. Push тега v* создаёт или обновляет только **draft prerelease** с общим SHA256SUMS.txt и [заметками beta.2](docs/RELEASE_NOTES_0.2.0-beta.2.md); опубликованные релизы workflow изменять отказывается. Тег должен совпадать с базовой версией Cargo/Tauri (например, v0.2.0-beta.2); для нетеговых прогонов используется суффикс -beta.2. Публикация черновика остаётся отдельным действием.

В profile.dev сохранены **debug = 0, incremental = false**. Для rubato / player-audio включена dev-оптимизация; release использует thin LTO. Debug GUI smoke: timeout -k 2s 43s python3 scripts/run_native_smoke.py services (также beta, audio, regression, polish, visual). Ожидание отчёта ограничено 39 секундами; данные каждого прогона изолированы в .runtime/.

## Данные и честные ограничения

Установленная версия использует стандартный Tauri app-data каталог audio.lumen.player. LUMEN_DATA_DIR задаёт отдельный каталог диагностики. Portable выбирает sibling data/ по portable.flag, существующей data/, имени EXE с portable или LUMEN_PORTABLE=1; override при Portable игнорируется. data/, target/, .runtime/ и пакеты исключены из Git.

- Аппаратные WASAPI Exclusive / SMTC и Windows UI требуют приёмки на Windows. MSVC check, Clippy и CI-сборка её не заменяют. Цифровой loopback Bit-Perfect не выполнялся.
- Нет ASIO, DSD / DoP, VST / Winamp bridge, CD ripping. Mono / stereo; multichannel явно отклоняется. Gapless зависит от delay / padding; сложные MP4 edit lists не поддерживаются. Seek читает от начала файла и на длинных эпизодах может быть медленным.
- Радио: прямые потоки; **без HLS / DASH, DRM, страниц сайтов и автоматического reconnect**. ICY названия композиций не отображаются. На обрыв / read timeout приложение сообщает ошибку; станцию можно запустить снова.
- RSS / Atom — UTF-8, до 4 MB, без DTD / внешних entities. Эпизод — до 512 MiB / 120 секунд. Нет каталога подкастов, фонового автообновления или удаления скачанного. Живые внешние сервисы требуют отдельной проверки с вашими подписками / ключами; автоматические HTTP-тесты используют loopback fixtures.
- Auto-Organize — в пределах одного filesystem. CUE image / sheet организуйте вместе вручную или экспортируйте треки через конвертер. Undo отказывается перетирать появившийся файл или возвращать изменённое содержимое.
- Device Sync работает с файловой папкой / смонтированным носителем. Обычный Android MTP на macOS не является mounted volume: подготовьте папку и перенесите её MTP-клиентом. Профили Android / Hi-Fi-DAP не транскодируют и не управляют телефоном напрямую. Лишние старые файлы не удаляются.
- Конвертер одного трека хранит PCM в памяти. Крупная реальная коллекция ещё требует нагрузочного теста. Полной поведенческой копией MusicBee приложение не является.

Импорт MusicBee читает .sde, поддерживаемые EQ-секции XML .ini, AutoEQ .txt, DSP .json, локальные M3U / M3U8 / PLS и CUE. Исходник не меняется. Бинарная .mbl не импортируется: экспортируйте M3U из MusicBee. Радио-плейлисты добавляйте в разделе Радио.

[Аудиоспецификация](docs/AUDIO_SPEC.md) · [Проверки аудио](docs/AUDIO_VALIDATION.md) · [10 бета-исправлений](docs/BETA_VALIDATION.md) · [Дизайн](DESIGN.md). Инженерные фикстуры — собственные тихие сигналы; чужие записи и бинарники MusicBee не используются. Код — MIT; зависимости и AutoEq-пресет имеют собственные лицензии.
