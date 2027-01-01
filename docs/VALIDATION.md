# Проверка Lumen Audio 0.1.0

Этот документ сохраняет историю стабильного релиза. Изменения и проверки `feat/musicbee-parity` описаны отдельно в [PARITY_VALIDATION.md](PARITY_VALIDATION.md) и [матрице](../MUSICBEE_PARITY.md).

Работа и проверки выполнены 31 декабря 2026 — 1 января 2027 года, часовой пояс Asia/Tomsk. Финальная локальная проверка — 1 января 2027. Среда: Mac M1 Pro, macOS 27.3 arm64, Rust/Cargo 1.100.0, Apple Command Line Tools. Полный Xcode отсутствует.

## Автоматические проверки

Все команды завершились успешно:

```sh
cargo test --workspace --all-targets --locked
cargo test --workspace --doc --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo fmt --all -- --check
cargo check -p player-audio --target x86_64-pc-windows-msvc --locked
cargo check -p player-library --target x86_64-pc-windows-msvc --no-default-features --locked
```

15 тестов: 10 unit-тестов player-audio, 2 интеграционных теста декодирования и 3 теста player-library.

| Проверка | Что подтверждено |
| --- | --- |
| WAV и FLAC | Одинаковый PCM из собственных тестовых сигналов |
| MP3, M4A/AAC, Vorbis, Opus | Конечные float32 samples, 9600 stereo frames после удаления delay/padding |
| EQ 10/15 | АЧХ biquad, сглаживание gain, непрерывность при смене геометрии/числа полос |
| ReplayGain и limiter | Off/Track/Album, предусилитель, peak protection и ограниченный выход |
| Gapless | Непрерывный точный ramp через границу двух WAV; SRC whole/split даёт одинаковый результат и длину |
| Seek generation | Старый callback не удаляет PCM новой перемотки |
| FFT | Пик собственного синусоидального сигнала находится в ожидаемой области |
| SQLite | Индексация, повторный scan, поиск, обложки, избранное, плейлисты с порядком и повторами |
| Импорт | Границы EQ, запрет XML entities, индексируются только файлы выбранного плейлиста |

Фикстуры созданы локально через FFmpeg из собственного сигнала 997 Hz: [описание](../crates/player-audio/tests/fixtures/README.md). В файлах нет сторонней музыки. Проверен синтаксис всех frontend ES-модулей и native smoke через `node --check`.

Сборка сообщает upstream future-incompatibility warning для `block v0.1.6` из macOS/media bindings. На текущем Rust тесты и Clippy с `-D warnings` проходят.

Перед финальным коммитом 1 января 2027 все перечисленные команды повторены успешно. `actionlint v1.7.12` проверил workflow без замечаний, `git diff --check` и `node --check` для всех семи JS-файлов прошли. GitHub Actions checkout/setup-node/upload-artifact v7 и Tauri CLI 2.13.1 доступны. Игнорирование `.runtime/`, target, tooling, установщиков в artifacts/dist и временных файлов проверено через `git check-ignore`; отслеживаемых runtime-артефактов нет.

## Проверка живого приложения на Mac

Собран и запущен debug app bundle:

```sh
npm exec --yes --package=@tauri-apps/cli@2.13.1 -- tauri build --debug --bundles app
```

Путь: `target/debug/bundle/macos/Lumen Audio.app`, размер около 58.2 MiB. Сборка и CoreAudio-проверка выполнены вне песочницы: внутри неё CPAL не получает список устройств.

Debug-only сценарий [native_smoke.js](../scripts/native_smoke.js) создаёт отдельную тестовую медиатеку, управляет реальным Tauri/WKWebView и получает данные реального CPAL output. Итог: **18/18 checks**, `error: null`, пустой массив JS errors. Полные результаты: [native-smoke-report.json](native-smoke-report.json).

- Активен настоящий **NSGlassEffectView**. Проверены Dark Glass, Light Glass и Clear.
- Созданы шесть собственных тихих тестовых сигналов с оригинальными обложками. Проверены SQLite, поиск и lyrics.
- Работают pause/resume, seek, повторные seeks, 10/15 EQ, Album ReplayGain, очередь и отдельное mini-окно.
- За двухсекундный интервал получено **60 FFT-событий в секунду**. Это частота событий backend; аппаратный FPS дисплея и время показа каждого кадра не измерялись.
- Через transport, seek, EQ и смену окон: **1 открытие stream, 0 underruns**. Явный выбор output затем дал **2 открытия, 0 underruns**.
- Переход с исходных 44.1 на 48 kHz прошёл при неизменном output 44.1 kHz и одном stream.
- Осмотрены 1240×820, минимальное окно 860×640 и mini 460×112. В минимальном размере sidebar и длинная EQ-панель имеют внутреннюю вертикальную прокрутку.

На раннем нагрузочном прогоне были underruns; после исправления поколений ring/seek и обработки EOF финальный сценарий прошёл с нулём. Это результат конкретного прогона, а не гарантия для любой нагрузки и устройства.

Дополнительные исполняемые probes в `crates/player-audio/examples/`:

| Probe | Результат на этом Mac |
| --- | --- |
| `audio_probe` | Все шесть форматов, output 44100 Hz, 1 stream, 0 underruns; ненулевая FFT energy |
| `transport_probe` | Собственные WAV 48/44.1/48 kHz, repeated seeks, 15-band EQ, выбор output; достигнут третий трек, 2 stream opens, 0 underruns |
| `throughput_probe` | В debug: 3 s SRC за ~0.870 s, 3 s DSP с 15 полосами за ~0.095 s; это локальная оценка throughput, не latency |

При повторной предпубликационной проверке `audio_probe` и `transport_probe` снова прошли вне песочницы: соответственно 1 и 2 открытия stream, **0 underruns**, `error: None`. `audio_probe` прошёл все шесть форматов с FFT peak 0.4751; `transport_probe` после repeated seeks, 15-band EQ и смены output достиг третьего трека. Аудиодвижок и DSP в финальном коммите не менялись.

## Снимки и обзор дизайна

[Снимки всех состояний](screenshots/) сохранены после финальных UI-исправлений. Большинство получены WKWebView snapshot: они показывают содержимое WebView и не включают нативные traffic lights. [native-window.png](screenshots/native-window.png) дополнительно снят macOS compositor только с собственного окна и включает нативную рамку/кнопки. Каждый снимок содержит embedded origin и JSON с происхождением.

Свежий `.runtime/final/captures/native-window.png` просмотрен при подготовке релиза; его RGBA-пиксели совпадают с сохранённым `docs/screenshots/native-window.png`. Дополнительных UI-правок не потребовалось.

Вердикт локального обзора: **ship**, область — показанные macOS-состояния и размеры. [Подробный обзор](DESIGN_REVIEW.md). Отдельные reviewer/documenter дважды не запустились из-за ошибки доступности модели; обзор и документация завершены локально по резервным инструкциям Impeccable. Независимое одобрение не заявляется. Web detector не запускался для нативного desktop-приложения.

## Windows и оставшиеся проверки

MSVC target установлен; оба Rust-крейта проверены после финальных изменений. Для player-library отключён bundled SQLite, чтобы проверить Rust-часть без Windows C toolchain на Mac. Новый модуль `src-tauri/src/windows.rs` дополнительно прошёл `cargo check` и `cargo clippy -- -D warnings` для x86_64-pc-windows-msvc в изолированном harness внутри игнорируемой `.runtime/windows-api-check/`, который подключает сам исходный файл и windows-sys 0.61.2. Это проверка типов DWM API без линковки; полная Windows-сборка приложения и установщиков локально не выполнялась.

[GitHub Actions](../.github/workflows/build.yml) по умолчанию выполняет полную сборку/тесты только на Windows; ручной `target=all` добавляет macOS. `actionlint v1.7.12` проверил изменённый workflow, отдельно проверены матрицы обоих вариантов и игнорирование `dist-windows/`. В приватном `BuSd777/lumen-audio` 1 января 2027 успешно завершён [запуск №53109076468](https://github.com/BuSd777/lumen-audio/actions/runs/53109076468) для коммита `d70d621`: единственное задание `windows-x64` прошло форматирование, tests всех targets, doctests, Clippy с `-D warnings`, сборку NSIS/WiX и выгрузку EXE/MSI за 12 минут 10 секунд. macOS runner не запускался. EXE скачан в `dist-windows/`, PE-заголовок проверен, SHA-256 сохранён в `SHA256SUMS.txt` и [статусе сборки](../RELEASE_READY.md).

Windows-код сначала применяет Acrylic, затем Mica как fallback, запрашивает DWMWCP_ROUND у обоих окон и сохраняет системные кнопки главного окна. Актуальные имена артефактов и инструкция для Windows — в [README](../README.md#windows-для-друга).

Аппаратные медиаклавиши, Windows Mica/Acrylic, работа Windows audio device и подпись/notarization не проверены. Shared CoreAudio проверен на текущем output; WASAPI exclusive и ASIO не реализованы. Аппаратная end-to-end latency не измерялась. Длительный stress-test, очень большая пользовательская коллекция и все возможные варианты MP4 edit lists требуют отдельной проверки. Seek читает от начала трека и на длинных файлах может быть медленным.

## Clean-room и размер

Прочитан только текстовый MUSICBEE_AUDIT.md. Сторонние DLL, C#, vendor/decompiled и чужие ассеты в проект не переносились. Фронтенд занимает около 312 KiB, без node_modules. Rust target около 2.3 GiB исключён из Git; dev/test собираются без debug symbols и incremental. SQLite, cover cache и runtime-данные также исключены из коммита.

Перед первым push проверены все 103 файла Git-индекса и пути в истории: `musicbee-research`, сторонних EXE/MSI/DLL и секретных конфигов среди отслеживаемых файлов нет. Бинарные ассеты — изображения интерфейса, собственные иконки и исходные инженерные тоны из `scripts/create_test_fixtures.py`. Приватность GitHub-репозитория подтверждена до отправки кода.
