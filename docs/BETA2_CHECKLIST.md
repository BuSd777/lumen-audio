# Lumen Audio v0.2.0-beta.2 — чек-лист

Статус на 2027-01-02: исправления Zw3LYY реализованы, лёгкие локальные проверки выполнены; **нативный Windows CI и приёмка Headphones TE-C ещё обязательны**. Рабочая ветка — `feat/beta2-portable-audiophile`, исходный HEAD перед исправлениями — `26c90ac`. Пакеты beta.2 локально не собирались. Опубликованный beta.1 не изменяется.

## Изменения относительно beta.1

- По исходному замеру beta.1: ZIP **448,4 МБ**, fixed WebView2 занимал **97,4%**, EXE — **26,1 МБ**. Это исходные измерения, а не результаты beta.2.
- По умолчанию Windows собирается как **Portable Lite** с системным **Evergreen WebView2 x64**, без загрузки/включения fixed runtime и без NSIS/MSI. Лимит готового ZIP — **80 MiB = 83 886 080 байт**, включая все файлы внутри архива.
- В ручном `workflow_dispatch` параметр `full_bundle=true` дополнительно собирает **Portable Full** с fixed WebView2 и установщики NSIS/MSI. Отдельный артефакт — `lumen-audio-windows-x64-full`. На push/PR/тегах Full выключен. Лимит 80 MiB применяется только к ZIP Lite, не к Full, установщикам, macOS или внешнему контейнеру Actions artifact.
- Старый `.github/workflows/build.yml` заменён единственным `.github/workflows/lumen-audio-ci.yml` по read-only шаблону; исправлено регулярное выражение проверки версии. Windows x64/macOS arm64, Swatinem/rust-cache с ключом по target; запись кэша только из `main`. Артефакты хранятся 7 дней.
- Lite пакуется по явному списку из **пяти ZIP-записей** внутри одного каталога: `Lumen-Audio-Portable.exe`, `LICENSE`, `README.txt`, `portable.flag`, пустая `data/`. Ни пользовательские данные, ни весь target/, ни WebView2/ в него не попадают.
- CI проверяет x64 PE, allowlist, пустую data/, ZIP CRC и размер **до upload**. Создаёт и повторно читает `SHA256SUMS.txt`, пересчитывая SHA-256 каждого файла. При сборке черновика после download снова проверяет SHA-256, структуру/CRC/размер Lite и полноту Windows/macOS пакетов.
- Теги `v*` готовят только **draft prerelease** с общим `SHA256SUMS.txt`. Уже опубликованный релиз изменять запрещено в самом workflow. Full из ручного запуска автоматически в релиз не добавляется.
- Позиционирование **Audiophile music player / Аудиофильский плеер** добавлено в README EN/RU, Cargo/package/Tauri descriptions, заголовок окна и документа, подпись в настройках «Аудио и движок», README внутри Lite, заголовок и заметки будущего релиза. Это выполняет просьбу Zw3LYY после теста Windows 11.
- Базовая версия приложения остаётся `0.2.0` во всех манифестах; beta.2 — prerelease-метка `v0.2.0-beta.2` и суффикс имён пакетов. Нетеговые сборки также получают суффикс `-beta.2`. CI отклоняет тег с другой базовой версией. Bundle identifier `audio.lumen.player` сохранён. Новые поля внешнего вида имеют совместимые defaults для старых профилей.
- Для **установщиков**, только при Full, явно задан `bundle.windows.webviewInstallMode = {type: downloadBootstrapper, silent: true}`. Этот параметр не устанавливает runtime при запуске Portable Lite.

## Исправления 1–10: реализация и критерии приёмки

PASS относится к реализации и локальным проверкам, а не к работе Windows-драйвера. Все ручные пункты ниже остаются незакрытыми до отчёта тестера. Браузерный smoke использует синтетические данные и подменяет IPC; он не включает звук и не открывает реальные файлы библиотеки.

| № / приоритет | Реализовано | Локальное доказательство | Обязательно в Windows / CI |
|---|---|---|---|
| 1 / P0 | Детерминированный Shared selector; whitelist F32/F64/I32/I24/I16, U8/U24 исключены. Typed CPAL I24, valid bits вместо размера контейнера. Native Exclusive пробуется до Shared enumeration. Ошибки WASAPI развёрнуты с этапом/HRESULT. | `output_policy` — 4 теста с настоящими CPAL ranges, U8 первым/default, перестановками, rates 44.1/48/96/192, integer fallback и I24↔F32/S24-in-S32. Существующие тесты integer PCM и Direct проходят. | Нативная Windows-компиляция; вся PCM-матрица ниже на TE-C, включая отказ Exclusive и Shared fallback. |
| 2 / P1 | Два масштаба 85–130%, шаг 5%, −/+, slider, reset 100%; отдельные CSS variables, автосохранение только font-полей. Custom font picker с собственными families, UI/lyrics previews RU/EN + формат. | JS model tests; браузер: независимые 130%/85%, смена семейства, CSS computed styles и восстановление профиля. | 85/100/130%, Windows DPI 100/150%, клавиатура dropdown, импорт своего шрифта, Mini, restart. |
| 3 / P1 | Sticky «К альбомам» внутри `.album-detail.library-scroll`; постоянная «Назад», album/artist links в Now Playing, включая пустой экран. | Браузер: 41 трек, кнопка сохраняет Y при scroll-to-bottom; Now→Back восстанавливает альбом; обе ссылки открывают библиотеку. | Повторить на длинном альбоме в начале/середине/конце, при play/pause/смене трека и размера окна. |
| 4 / P0 | Кнопка Enable / ON→Disable / Shared→Retry по фактическому тракту. Явное предупреждение: программная громкость станет 100%. | Model tests и браузерная смена состояний с fixture IPC; actions не исчезают после включения. | Реальные Exclusive, принудительный Shared и повтор. До включения уменьшить hardware volume. |
| 5 / P1 | Переход через transform; native scroll остаётся доступным. Opacity неактивных строк, reduced motion. Enhanced LRC использует только явные timestamps, повреждённые слова → line fallback. | 6 Cargo LRC tests + activeWord tests; браузер: follow/scroll/reduced motion. | Обычный/Enhanced LRC, offset ±, seek назад, повреждённые метки, длинная строка, pause/manual scroll. |
| 6 / P1 | Разделы «Альбомы» / «Исполнители» / «Треки», cover/year/album artist; открытие полного альбома. | Grouped model tests; браузер: один альбом с годом + все 41 трек и переходы. | Поиск по названию альбома из фидбека: карточка альбома и треки одновременно, кириллица, no-results, одинаковые названия у разных авторов. |
| 7 / P1 | Публичные IDs `android` / `dap` / `folder`; Android-смартфон / планшет, Hi-Fi / DAP плеер, Сменный диск / USB-флешка / папка. UI/README/примеры/логи обезличены. | Браузер проверяет три подписи и payload IDs; integration sync test проверяет preview/apply/idempotence/ownership. | Все три dry-run на копии коллекции. Оригиналы без transcoding; MTP напрямую не обещается. Пользовательское имя профиля не добавлялось: это опция, не блокер. |
| 8 / P1 | 6 Canvas 2D modes: mirror bars, FFT + peak-hold, signed waveform, независимые L/R VU, filled gradient curve, Off. Сохранение в profile; caption/tooltip текущего и следующего режима. | 6 visualizer UI tests, 2 Rust spectrum tests, браузерные mode/persistence/60 FPS/reduced motion/Off checks. | Длительный Now Playing, CPU/60 Hz на ПК тестера, pause, minimize, seek и переключения без накопления RAF. |
| 9 / P2 | Внутренний scroll в sidebar с clipping; убран шов Import. Сплошная seek track/focus. Radio/podcasts и Last.fm скрыты по умолчанию, включаются в Settings, код сохранён. | Браузер: clipping и hidden defaults; CSS/integration guards. | Визуальная приёмка sidebar/seekbar на исходном проблемном треке и Windows WebView2; toggles ON→OFF→restart. |
| 10 | Audiophile / аудиофильский плеер сохранён; этот checklist и release notes обновлены. | Проверки исходников/тестов; CI включает новый JS test glob и синтаксическую проверку всех JS. | Успешный GitHub Actions Windows runner, реальный артефакт и отчёт Zw3LYY. CI не запускался, push не выполнялся. |

### Почему возникал U8

В исходном HEAD `26c90ac` файл `crates/player-audio/src/engine.rs`, строки **359–364**, выбирал первый `supported_output_configs().find_map(try_with_sample_rate)` при смене частоты без фильтра SampleFormat. CPAL 0.18.2 WASAPI перечисляет U8 раньше более точных форматов. Затем match на строке **478** возвращал `Unsupported device format: U8`; ветки I24 не было. Это ошибка выбора формата устройства при переходе к Shared, а не определение исходного FLAC как 8-bit. Отличающийся результат при 24/192 зависит от принятого Exclusive/config драйвера; без лога TE-C конкретный путь этого трека не утверждается.

Теперь `output_policy.rs` отбрасывает неподдерживаемые форматы независимо от порядка и default, выбирает requested rate, затем stereo/precision, при необходимости реально поддержанную fallback rate. F32 конвертирует 24-bit PCM без потери значащих целых; I24 использует typed CPAL backend, а native WASAPI — существующий `integer_pcm` для packed S24/S24-in-S32. Shared всегда отображается как Shared, с фактической частотой и без обещания bit-perfect. HRESULT `0x80070002` сохраняется вместе с `ERROR_FILE_NOT_FOUND` и этапом сбоя; это код отсутствующего объекта/ресурса Windows, а не доказательство отсутствия музыкального файла. Для этапа MMCSS дана отдельная подсказка о задаче Pro Audio. Вложенное `Ok(Err(...))` в UI не выводится.

## Условия выпуска и облачный прогон

- [ ] После отдельного разрешения на push отправить ветку, открыть PR в main или запустить workflow вручную на ветке. В рамках этой задачи push и запуск Actions не выполняются.
- [ ] Прогнать CI по умолчанию: fmt, UI/portable Python tests, Clippy, Rust tests/doc-tests и release-сборка выполняются **на GitHub runners**. Получить `lumen-audio-windows-x64` и `lumen-audio-macos-arm64` без Full-артефакта.
- [ ] Проверить, что Lite содержит ровно пять записей, а manifest имеет актуальный SHA-256. Записать фактический размер ZIP и EXE; пока эти числа **не измерены**.
- [ ] Отдельно выполнить ручной CI с `full_bundle=true`. Убедиться, что Lite остаётся в основном артефакте, а Full ZIP, NSIS/MSI и их manifest находятся в отдельном артефакте. Fixed runtime скачивается в `runner.temp`, не в кэшируемый target/.
- [ ] После приёмки подготовить тег `v0.2.0-beta.2`. Его push соберёт оба стандартных артефакта, проверит скачанные файлы и создаст черновик с [release notes](RELEASE_NOTES_0.2.0-beta.2.md). До проверки файлов черновик не публиковать. Подписи Windows и нотарификации macOS пока нет.

## Zw3LYY: Windows 11

Для каждого сценария записать версию/сборку Windows 11, CPU x64, версию WebView2, устройство и драйвер вывода, commit/run ID, имя ZIP, его размер в байтах и SHA-256. Результаты ниже пока **PENDING**, это план, не отчёт об успешных тестах.

### Размер и SHA-256

Скачать ZIP и `SHA256SUMS.txt` **из одного релиза или одного платформенного артефакта**. Во внешнем Actions ZIP сначала найти сами release-файлы. PowerShell из папки с загруженными файлами:

```powershell
$zip = 'Lumen-Audio-0.2.0-beta.2-windows-x64-portable-lite.zip'
$bytes = (Get-Item -LiteralPath $zip).Length
if ($bytes -gt 80 * 1024 * 1024) { throw "Lite exceeds 80 MiB: $bytes bytes" }
$lines = @(Get-Content -LiteralPath SHA256SUMS.txt | Where-Object {
    $_.Length -gt 66 -and $_.Substring(66) -ceq $zip
})
if ($lines.Count -ne 1) { throw 'Expected exactly one checksum for this ZIP' }
$expected = ($lines[0] -split '  ', 2)[0]
if ($expected -notmatch '^[0-9a-fA-F]{64}$') { throw 'Invalid SHA-256 manifest entry' }
$actual = (Get-FileHash -LiteralPath $zip -Algorithm SHA256).Hash
if ($actual -ine $expected) { throw 'SHA-256 mismatch' }
"PASS: $bytes bytes; SHA-256 $actual"
```

- [ ] Размер **≤ 83 886 080** байт; SHA-256 совпадает. Если больше/не совпадает — пакет не принимать.
- [ ] Внутри Lite только пять записей из allowlist, нет WebView2/, DLL от fixed runtime, исходников, чужой data/ и логов. После распаковки data/ пуста до первого запуска.
- [ ] Распаковать целиком в новую доступную для записи папку с пробелами и кириллицей. Запустить без прав администратора на Windows без Rust, Node, Python и MSVC SDK; отсутствие runtime/DLL не должно маскироваться установленными средствами разработки.

### Evergreen и fallback

| Среда | Действия | Ожидаемое поведение / что записать |
|---|---|---|
| Windows 11 с Evergreen x64 | Запустить **Lite без WebView2/** онлайн и затем офлайн | Открывается UI, музыка воспроизводится. В процессе используется системный runtime; нет скачивания fixed WebView2. Путь процесса runtime записать без личных данных. |
| Чистая VM/снимок без WebView2 | Запустить Lite; зафиксировать сообщение и код/симптом ошибки, затем установить официальный Evergreen и повторить | До установки runtime UI недоступен: Lite не содержит и не устанавливает его автоматически. Зафиксировать качество системного сообщения; молчаливое завершение считать дефектом UX. После установки тот же распакованный Lite работает, без пересборки или WebView2/ рядом. Не удалять общий WebView2 на рабочей системе ради теста. |
| Без Evergreen и без интернета | Из отдельного CI с `full_bundle=true` запустить **Full** из новой папки | Соседний `WebView2/msedgewebview2.exe` выбран существующим стартовым кодом. UI/воспроизведение работают офлайн; автоматический переход на несуществующий runtime не обещается. |
| NSIS/MSI из Full, VM без Evergreen | Запустить установщик с интернетом и затем повторить сценарий без интернета на снимке | Bootstrapper загружает Evergreen при доступной сети; отсутствие сети даёт диагностируемую ошибку/запрос. Этот сценарий отдельный от Portable, обязательность прав на установку записать по факту. |
| Переход Full → Lite | Распаковать Lite **отдельно**, перенести копию data/ из beta.1/Full и запустить при установленном Evergreen | Нет оставшейся WebView2/ рядом, иначе existing fixed runtime имеет приоритет и проверка Lite недействительна. Библиотека/настройки/очередь/позиция сохранены; оригинал data/ не менять. |

Не задавать глобально `WEBVIEW2_BROWSER_EXECUTABLE_FOLDER` для этих проверок. Если она уже задана в тестовой VM, зафиксировать это и проверить чистое окружение. Основной код в `src-tauri/src/main.rs` выбирает соседний fixed runtime только при существующем `WebView2/msedgewebview2.exe`; отсутствие каталога оставляет выбор системного runtime WebView2. Этот код в beta.2 не менялся.

### Portable и интерфейс

- [ ] После первого запуска и перезапуска данные/логи/WebView-профиль находятся в соседней data/. Повторить перенос всей portable-папки с доступными путями к музыке.
- [ ] Каталог без права записи даёт явную ошибку; библиотека и профиль не создаются молча в AppData.
- [ ] Видны «Аудиофильский плеер / Audiophile player» в настройках аудио; заголовок окна/документа корректен. Русские подписи, переносы и кнопка сохранения не сломаны при минимальном размере окна и масштабе Windows 100%/150%.
- [ ] Импорт папки, открытие альбома, поиск, очередь, seek, пауза/продолжение, медиаклавиши, Mini и закрытие/восстановление позиции работают. Тестировать на копии профиля; data/ с ключами подключений не пересылать.

### Аудиосценарии и диагностика

Использовать свои локальные WAV/FLAC 16/24 bit 44,1/48/96/192 kHz, один поддерживаемый lossy-файл, пару треков одного альбома с **разными Track Gain и общим Album Gain**, файл без RG-тегов и копии для записи тегов. Не распространять чужие записи. Слушать на комфортной громкости: кнопка Bit-Perfect поднимает программную громкость до 100%.

#### P0: обязательная матрица Headphones TE-C

Каждую строку запускать отдельно из остановленного состояния: сначала запрошенные Direct/Exclusive, затем обычный Shared с match-source-rate. Дополнительно повторить с Exclusive, занятым другим приложением, чтобы получить настоящий Shared fallback. Для каждого запуска: звук ≥30 с, pause/resume, seek, отсутствие U8 toast, actual backend/rate/valid bits, output_notice/HRESULT, underruns до/после. Если Exclusive не поддержан, Shared должен играть, явно показывая mixer/SRC; ACTIVE недопустим. Не утверждать поддержку драйвером всех Exclusive форматов заранее.

| Исходный FLAC | Native Exclusive / Direct | Shared / forced fallback | Статус тестера |
|---|---|---|---|
| **16 bit / 44 100 Hz** | Сохранить известный рабочий `Int 16/16 · event · MMCSS Pro Audio`; rate 44 100, без обработки. | Звук есть; F32/F64/I32/I24/I16, никогда U8; фактическая частота видна. | [ ] PENDING |
| **24 bit / 48 000 Hz** | Повторить исходный P0-файл; integer 24/24 или 24/32 при поддержке DAC. | Даже при отказе Exclusive музыка играет; нет `Unsupported device format: U8`. | [ ] PENDING |
| **24 bit / 96 000 Hz** | Проверить и полный трек, и seek; правильные sign/valid bits. | Звук есть, supported rate либо честный SRC к rate устройства. | [ ] PENDING |
| **24 bit / 192 000 Hz** | Не потерять ранее работавший формат; записать фактически принятый контейнер. | Звук есть; readable fallback, без `Ok(Err(...))`. | [ ] PENDING |

- [ ] На `0x80070002` видны исходный HRESULT, `ERROR_FILE_NOT_FOUND` и этап Endpoint / IsFormatSupported / Initialize / EventHandle / MMCSS. Не заменять ошибку общим «файл музыки не найден». Не требовать воспроизведения ошибки, если драйвер её больше не возвращает.
- [ ] Кнопка проходит **«Включить Bit-Perfect (1 клик)» → «Bit-Perfect: ВКЛ · Выключить» → выключение**. При actual Shared и requested Direct: **«Bit-Perfect недоступен (Shared) · Повторить»**; повтор согласует актуальное состояние. Предупреждение 100% видно до клика.

| Сценарий | Ожидаемое состояние / критерий |
|---|---|
| Shared, DSP выключен | Signal Path показывает Shared/микшер ОС; **Bit-Perfect ACTIVE не появляется**. Записать source rate, effective rate, output format/valid bits, device, underruns. |
| «Включить Bit-Perfect (1 клик)», lossless 16/24 bit | Запрошены Exclusive + Direct, volume 100%, RG Off, DSP/PEQ/limiter/trim/crossfeed/speed/tempo/pitch/balance выключены/нейтральны, Crossfade 0, согласование частоты первого источника. ACTIVE допустим только при фактическом WASAPI Exclusive, integer PCM с исходными valid bits и совпавшей частоте. |
| Exclusive занят другим приложением / формат не поддержан | Отказ или Shared fallback отражён в фактическом статусе и причинах Signal Path; нет ложного ACTIVE. Указать устройство и точный output_notice. |
| По одному: EQ/PEQ, RG Track/Album, volume <100%, limiter, баланс/crossfeed, Speed/Tempo/Pitch, trim, Crossfade | Каждый фактор снимает direct/bit-perfect статус; причины понятны. После возврата нейтральных параметров повторить Direct. |
| SRC / смешанная очередь / новый rate или bit depth | При различии source/effective rate виден SRC. Проверить границу 44,1→48 kHz и 16→24 bit: в Direct остановка/пересогласование требует явной приёмки; не обещать непрерывное bit-perfect для смешанного формата. В обычном режиме проверить отсутствие щелчка/пропуска и сохранение устройства. |
| Float output / неизвестная разрядность / PCM32 / lossy / внешний декодер | Не считать такие сценарии подтверждением bit-perfect. Записать фактический вердикт и причины. Для PCM32/неизвестной точности и внешнего декодера текущий отчёт должен указывать ограничения; возможный ложный ACTIVE на lossy зафиксировать для будущей диагностики, не скрывать брендингом. |
| RG Off → Track → Album | Off не меняет gain; Track выравнивает треки по их тегам; Album сохраняет относительную громкость внутри альбома. Устройство/частота не должны самопроизвольно меняться. Сопоставить с известными значениями тегов. |
| RG без нужного тега, preamp 0/+3/−3 dB, peak protection | Нет подстановки Album вместо Track и наоборот. Отсутствующий gain трактуется как 0 dB, заданный RG preamp всё ещё применяется; Off возвращает единичный gain. При валидном peak >0 защита ограничивает gain до 1/peak; отсутствие/некорректный peak не считать доказательством отсутствия клиппинга. Сравнить с включённым limiter отдельно. |
| RG2 / EBU R128 scan → preview → запись → undo | Анализ сам не пишет теги; Track/Album gain и true peak отображаются. Только на копиях файлов: явное разрешение overwrite, резервная копия и восстановление. После записи перечитать библиотеку и повторить Track/Album. CUE не перезаписывает общие теги образа для отдельного трека. |
| Gapless, Crossfade, длительное воспроизведение | Два соседних gapless-трека при Crossfade 0, затем Crossfade 3 с с разными RG. ≥30 минут воспроизведения: нет щелчков/зависаний, счётчик underruns записан до/после. Отдельно unplug/replug USB DAC и системная смена устройства. |

**ACTIVE — отчёт о фактическом режиме, не сертификат цифровой идентичности.** Внутренний PCM — float32, сохранность исходного PCM32 не гарантируется. Для доказательства bit-perfect нужен отдельный цифровой захват/сравнение с выравниванием задержки и контролем rate/valid bits; сейчас такой loopback не выполнен.

### P1/P2: интерфейс и настройки Zw3LYY

- [ ] **Шрифты:** отдельно UI/lyrics 85/100/130%; −/+ ровно 5%, границы не переходятся, reset 100%. Slider обновляет CSS мгновенно, значения переживают закрытие/запуск без общего Save. Выбор dropdown: Tab, стрелки/Home/End/Escape; каждый вариант своим font-family. Превью содержит кириллицу/латиницу и `FLAC · 24 bit / 192 kHz · 03:42`. Проверить минимальное окно, DPI 100/150%, Mini и свой импортированный шрифт; нет обрезанных контролов/горизонтального overflow.
- [ ] **Липкая «К альбомам»:** длинный альбом ≥41 трека; скролл сверху до последнего трека, play/pause, смена текущего трека, favorite и resize. Кнопка остаётся над списком, фон цельный, click возвращает к альбомам. В Now Playing «Назад» видна при пустой очереди и во время воспроизведения; album/artist открывают нужную коллекцию.
- [ ] **LRC:** обычный построчный, Enhanced с реальными `<mm:ss.xx>`, offset ±, повторные line stamps, битый tag/обратный порядок/время слова за следующей строкой. Никаких синтетических таймингов; fallback сохраняет текст. Follow без рывков, soft fade, seek назад, клавиатура/колесо в паузе; Windows reduced motion убирает transition.
- [ ] **Поиск:** на названии альбома видны его cover/year/artist и полная группа треков; авторы отдельной группой. Проверить одноимённые альбомы разных авторов, пустой/кириллический запрос, no-results. Открытие карточки снимает поиск и показывает весь альбом.
- [ ] **Публичные устройства:** только Android-смартфон / планшет; Hi-Fi / DAP плеер; Сменный диск / USB-флешка / папка. Для каждой категории dry-run→apply на тестовой папке, повторный apply без дубликатов; относительный M3U8, без удаления чужих файлов.
- [ ] **Визуализатор:** одной кнопкой циклически все 6 режимов, tooltip/caption меняются вместе; выбранный режим сохраняется после restart. FFT peak-hold работает, осциллограмма имеет знак и использует PCM, VU различает L/R. Проверить mono, один молчащий канал, pause, seek, resize, minimize/restore, уход с Now Playing; Off не рисует Canvas. Сравнить CPU с Off и убедиться в плавности на реальном 60 Hz дисплее; reduced motion ≤4 снимков/с. Локальные synthetic FPS не являются замером Windows CPU.
- [ ] **Sidebar / seekbar:** scrollbar внутри скруглений при скролле сверху/снизу, над Import нет блика/шва. На исходном проблемном треке проверить seekbar в начале/середине/конце, отсутствие левого пунктира и видимый focus с клавиатуры.
- [ ] **Опциональные сервисы:** в старом и новом профиле по умолчанию скрыты Radio/podcasts и Last.fm; Settings включает каждый отдельно, Save/restart сохраняет выбор. Скрытие не удаляет код, подписки или сохранённые ключи. Использовать свои тестовые учётные данные и не включать их в отчёт.

## Модули диагностики и регрессии

Это карта для CI и ручной приёмки. В этой задаче изменены engine/output policy/WASAPI error path, spectrum telemetry, LRC, UI и настройки. Рабочие event-driven Exclusive и MMCSS Pro Audio сохранены; факт работы на конкретном Windows-драйвере подтверждает только повторная приёмка.

| Модуль | Ответственность и точки проверки |
|---|---|
| `crates/player-audio/src/signal.rs` | `SignalPath` / `SignalStage`, `inspect`: effective stages, reasons, direct_eligible, bit_perfect, verdict/verification; не выводить сертификацию из одного requested Exclusive. Проверить согласованность с dock и lossy/неизвестной точностью. |
| `crates/player-audio/src/engine.rs` | `PlaybackStatus`, `Engine::status`, `set_dsp` / `set_output_options`: requested/effective Exclusive и Direct, source/sample rate, external_decoder, output_format/output_bit_depth, underruns, очередь/границы форматов и реальный bypass. |
| `crates/player-audio/src/output.rs` | `OutputOptions::validate`, `exclusive_formats`, `integer_pcm`: 16/24 valid bits, контейнеры, запрет молчаливого понижения точности в Direct. |
| `crates/player-audio/src/output_policy.rs` | Shared whitelist/ranking, bounded rate fallback, CPAL I24 conversion tests и читаемая диагностика HRESULT. |
| `crates/player-audio/src/output/wasapi.rs` | Реальное открытие WASAPI Exclusive, negotiation, event-driven stream, MMCSS, передача integer/float формата и ошибок в engine; приёмка на устройстве Windows обязательна. |
| `crates/player-audio/src/output/macos.rs` | CoreAudio/Hog ownership и physical format; сверить общую диагностику для macOS, не переносить доказательства Windows на CoreAudio. |
| `crates/player-audio/src/decoder.rs`, `crates/player-audio/src/region.rs`, `crates/player-audio/src/mp4_trim.rs` | Нативный декодер, rate/bit depth, float32 PCM, границы CUE и delay/padding. Потери точности и декодирование lossy не маскировать статусом вывода. |
| `crates/player-audio/src/resample.rs`, `crates/player-audio/src/transform.rs` | SRC и Speed/Tempo/Pitch как реальные изменения PCM; согласованность с reasons Signal Path. |
| `crates/player-audio/src/dsp.rs` | `ReplayGain` / `ReplayGainMode`, `ReplayGain::gain`, `DspSettings::transparent` / `without_processing`, `Dsp::process_mixed`: выбор Track/Album, preamp/peak, EQ, limiter и обработка двух источников на crossfade. |
| `crates/player-audio/src/loudness.rs` | `analyze` / `album`, BS.1770 integrated LUFS + true peak, RG2 −18 LUFS, EBU R128 −23 LUFS, альбомная энергия вместо среднего dB. |
| `crates/player-library/src/lib.rs` | `Track.replay_gain`, чтение четырёх RG-тегов через Lofty и передача их в `Track::queued` / `QueueTrack`. Теги и effective gain — разные уровни. |
| `crates/player-library/src/loudness.rs` | `scan` / `apply` / `undo`, группировка Album Artist + Album, source stamp, preview, запрет per-track записи в общий CUE image. |
| `crates/player-library/src/tags.rs` | `write_replaygain`, четыре RG gain/peak поля, запрет неявного overwrite, backup/restore. |
| `src-tauri/src/audio_tools.rs` | IPC `signal_path` / `enable_bit_perfect`, `scan_loudness` / `loudness_status` / `loudness_cancel` / `loudness_apply` / `loudness_undo`. Однокнопочный Direct меняет запрос/настройки; отчёт должен читать effective состояние. |
| `src-tauri/src/main.rs`, `src-tauri/src/parity.rs`, `src-tauri/src/session.rs` | Регистрация IPC, `set_dsp` / `set_preferences` и сохранение состояния. Проверять восстановление выбранного выхода, Direct и RG после перезапуска. |
| `src-tauri/src/diagnostics.rs`, `src-tauri/src/smoke.rs` | `data/logs/lumen.log` и существующие smoke-сценарии; отчёты без ключей/токенов и без передачи всего пользовательского профиля. |
| `frontend/js/audio.js` | Signal Path stages/reasons/verification, кнопка Direct, loudness scan/write/undo. |
| `frontend/js/app.js` | `updatePlayback`: dock Bit-Perfect ACTIVE строится отдельно от `signal.rs`; сверить критерии, включая source/effective rate, codec, valid bits и unknown precision. |
| `frontend/js/eq.js`, `frontend/js/preferences.js`, `frontend/js/bridge.js` | RG mode/preamp/peak и output controls, IPC/периодическое обновление. Не подменять effective статус сохранёнными переключателями. |
| `scripts/*_ui.test.mjs`, `scripts/beta2_browser_smoke.mjs` | 20 Node tests; отдельный Playwright smoke проверяет настоящие DOM/CSS/Canvas с fixture IPC. Browser module/output задаются `PLAYWRIGHT_MODULE` / `BETA2_BROWSER_OUTPUT`. Полная Tauri/Windows-компиляция выполняется только в CI. |

## Что проверено локально и что остаётся

Локальные проверки: синтаксис всех frontend JS, ESLint recommended (empty catch разрешён), TypeScript `checkJs --strict --noEmit` для `beta2_model.js` / `library_model.js`, 20 Node unit tests; `cargo test -p player-audio --lib` — 38 PASS, `cargo test -p player-library --lib lyrics` — 6 PASS, отдельный sync integration test. Rustfmt и Clippy с `-D warnings` проверяют изменённые library/audio модули. Это не полный typecheck DOM-кода: проект на JavaScript, штатного TS pipeline нет. Tauri preferences serde/scale tests выполнятся в workspace CI, локально Tauri не собирался.

Изолированный headless Chrome на macOS: 13 групп UI-проверок, без page errors; повторный 2-секундный synthetic замер — около 60 FPS во всех пяти активных режимах (120–121 кадр, погрешность границы окна), Canvas draw p95 около 0,2 ms; Off — 0 кадров, reduced motion — 5 кадров за 1,25 с. Более ранний прогон давал 52–60 FPS: краткий synthetic прогон не обещает постоянных 60 FPS или определённого CPU на Windows. Снимки проверены локально; общий Windows render/CPU, нативная компиляция WASAPI, фактическое звучание TE-C, исходный seekbar artifact и цифровой loopback остаются PENDING.

Все новые Cargo artifacts, временные зависимости frontend-проверок и browser profile направлены во временный каталог задачи. Корневой `target/` не очищался и не пересобирался. Тяжёлые release/Tauri/Windows cross-build не запускались. Публичные tracked sources/docs/examples просканированы на личные строки; игнорируемые локальные профили/SDK/cache не редактировались. Исходный CI blueprint не изменён. Push, теги, Actions и релиз не выполнялись.

Блокеры публикации: успешный облачный CI, фактический ZIP ≤80 MiB с совпавшим SHA-256, приёмка Windows 11/Evergreen Zw3LYY, отсутствие ложных заявлений о bit-perfect. Итог тестера: дата ___; run/commit ___; ZIP bytes ___; SHA-256 ___; WebView2 ___; DAC/driver ___; PASS/FAIL по таблицам ___; замечания без секретов ___.
