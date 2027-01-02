# Финальная проверка Zw3LYY · 0.2.0-beta.1

2 января 2027 года. Ветка `feat/musicbee-parity`, исходная база `e021abc`. Сохранены все накопленные изменения сервисов, оформления, клика по строке, 12 видимых треков, шрифтов и пересогласования WASAPI. Профили Cargo `debug = 0` и `incremental = false` сохранены.

## Проверки

| Проверка | Результат | Доказательство |
|---|---|---|
| Rustfmt, Clippy workspace/all-targets с `-D warnings` | Пройдены | Финальный локальный прогон |
| Rust workspace/all-targets | **85/85** | [Лог](polish-rust-tests.txt) |
| Doctests | Пройдены, примеров нет | `cargo test --workspace --doc --locked --offline` |
| JS UI | **9/9** | Все четыре `*_ui.test.mjs`, включая polish; добавлен в CI |
| Python Portable | **3/3** | `scripts/test_portable.py` |
| Windows MSVC Clippy/all-targets, без default features | Пройден | [Лог](polish-windows-clippy.txt) |
| Windows MSVC release, bundled SQLite | Собран настоящий x64 GUI PE | [Лог](polish-windows-release.txt) |
| Actionlint, git diff whitespace | Пройдены | `.github/workflows/build.yml` |
| CoreAudio: 44,1 → 48 → 96 → 48 кГц, наушники/динамики, Hog | **0 underruns** | [Лог](polish-coreaudio.txt) |

Зависимость `block 0.1.6` сообщает future-incompatibility notice. Release linker сообщает LNK4099 об отсутствующих Microsoft CRT PDB; исполняемый файл успешно слинкован. Это не ошибки Clippy проекта.

## Нативный GUI

| Сценарий | Результат | Отчёт |
|---|---|---|
| Visual: геометрия альбома, клик по центру, Rubik/импорт, ELRC, ambient, Direct | **20/20**, **0 underruns** | [JSON](polish-visual-smoke-report.json) |
| Polish: логотип/поиск, скролл, боковые настройки, FlexASIO, свои пресеты, Mini | **25/25**, **0 underruns** | [JSON](polish-polish-smoke-report.json) |
| Аудиоинструменты: CUE, DSP, AutoEQ, ReplayGain, converter | **21/21**, **0 underruns** | [JSON](polish-audio-smoke-report.json) |
| Бета-регрессия | **18/18**, **0 underruns** | [JSON](polish-beta-smoke-report.json) |
| Общая регрессия | **31/31**, **0 underruns** | [JSON](polish-regression-smoke-report.json) |
| Сервисы: radio/podcast/local, remote, tabs, themes | **19/19**, **0 underruns** | [JSON](polish-services-smoke-report.json) |

Всего **134/134**. Каждый GUI-процесс ограничен внешними **43 секундами**, ожидание отчёта — 39 секундами, завершение через TERM/KILL. Тесты также запускались с внешним пределом 25–43 секунды. Изолированные данные — только `.runtime/`, музыка пользователя не использовалась. В общей регрессии сохранены все 31 проверки, сокращено число PNG для соблюдения срока. Два предыдущих полных capture-прогона остановлены по таймауту; они не засчитаны как успешные.

## Замечания и визуальная приёмка

- Логотип центрирован по боковой панели, поиск выровнен по контенту; `⌘K` отсутствует, Ctrl/Cmd+K работает. Заголовок библиотеки закреплён, scrollbar начинается с первой обложки, справа есть отступ.
- Альбом: обложка **350×350 CSS px**, строки **36 px**, без прокрутки видны **12**. Клик в центре строки запускает именно её, действия сердца не запускают воспроизведение. Проверены альбом, таблица треков и браузер.
- Lyrics: нет внешней рамки, фона активной строки и видимого scrollbar; активные строка и ELRC-слово — **rgb(255,255,255)**. Smoke ждёт завершения CSS-перехода перед точной проверкой цвета.
- Настройки: вертикальные вкладки слева, размеры 1240×820 и 860×640; четыре встроенных шрифта и импортированный профильный шрифт выбираются независимо для UI и lyrics. Проверен **Lumen Rubik**.
- Ambient берёт реальные доминирующие цвета обложки, смягчает их; фиксированные синие/зелёные градиенты удалены. Цветовой тест проверяет отсутствие перестановки RGB-каналов.
- Mini: прозрачные html/body, ambient ограничен капсулой, corner alpha = 0; два открытия/возврата. Windows-ветка исключает Acrylic/Mica/тень, задаёт прозрачный WebView и DWM без рамки/скруглённого прямоугольника.
- Signal Path: одна кнопка выключает весь DSP, RG, limiter, crossfade и ставит volume 100%; фактический вывод дождался **CoreAudio Hog, 44100→44100, Direct PCM ACTIVE**. WASAPI ACTIVE требует реального integer output с исходной разрядностью. Цифровой loopback не выполнялся.
- Свой EQ-профиль сохранён, повторно загружен, применён после изменения DSP и удалён; встроенные профили сохранились. FlexASIO: проверены UI диагностики и Rust-тест фильтрации полей конфигурации. Нативный ASIO output не реализован и не заявляется.

Просмотрены свежие `polish-now*`, `polish-signal*`, `polish-fonts*`, альбом, библиотека, минимальные настройки, пресеты и Mini. Все 15 оригинальных PNG сохранены без изменения байтов: [снимки](screenshots/polish/), [размеры, SHA-256 и источники](screenshots/polish/provenance.json). Это **macOS WKWebView**, включая CSS-проверку Windows-разметки; приёмка на настоящей Windows 11 и WASAPI-устройстве не выполнялась.

## Portable

Артефакт: `dist-windows/Lumen-Audio-0.2.0-windows-x64-portable.zip`. Fixed WebView2 **159.0.4402.78**, настоящий MSVC x64 EXE, `portable.flag` и пустая `data/`. Проверены CRC, все **260** SHA-256 payload-файлов, совпадение EXE с финальной release-сборкой, отсутствие дубликатов/выхода путей за корень и пользовательских данных. Размер, хеши и fingerprint **131** исходного файла — [метаданные сборки](windows-portable-build.json). Релиз `v0.2.0-beta.1` публикует этот ZIP и контрольные суммы; установщики и macOS-пакеты 0.1.0 не являются сборками 0.2.0.
