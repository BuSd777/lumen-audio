# Lumen Audio v0.2.0-beta.2 — чек-лист

Статус: подготовка к облачному CI и ручной приёмке, **пакеты beta.2 локально не собирались**. База — `feat/musicbee-parity`, `7233a0161e1fe8dba07bfc19b56c53ec56df7811`. Рабочая ветка — `feat/beta2-portable-audiophile`. Опубликованный beta.1 не изменяется.

## Изменения относительно beta.1

- По исходному замеру beta.1: ZIP **448,4 МБ**, fixed WebView2 занимал **97,4%**, EXE — **26,1 МБ**. Это исходные измерения, а не результаты beta.2.
- По умолчанию Windows собирается как **Portable Lite** с системным **Evergreen WebView2 x64**, без загрузки/включения fixed runtime и без NSIS/MSI. Лимит готового ZIP — **80 MiB = 83 886 080 байт**, включая все файлы внутри архива.
- В ручном `workflow_dispatch` параметр `full_bundle=true` дополнительно собирает **Portable Full** с fixed WebView2 и установщики NSIS/MSI. Отдельный артефакт — `lumen-audio-windows-x64-full`. На push/PR/тегах Full выключен. Лимит 80 MiB применяется только к ZIP Lite, не к Full, установщикам, macOS или внешнему контейнеру Actions artifact.
- Старый `.github/workflows/build.yml` заменён единственным `.github/workflows/lumen-audio-ci.yml` по read-only шаблону; исправлено регулярное выражение проверки версии. Windows x64/macOS arm64, Swatinem/rust-cache с ключом по target; запись кэша только из `main`. Артефакты хранятся 7 дней.
- Lite пакуется по явному списку из **пяти ZIP-записей** внутри одного каталога: `Lumen-Audio-Portable.exe`, `LICENSE`, `README.txt`, `portable.flag`, пустая `data/`. Ни пользовательские данные, ни весь target/, ни WebView2/ в него не попадают.
- CI проверяет x64 PE, allowlist, пустую data/, ZIP CRC и размер **до upload**. Создаёт и повторно читает `SHA256SUMS.txt`, пересчитывая SHA-256 каждого файла. При сборке черновика после download снова проверяет SHA-256, структуру/CRC/размер Lite и полноту Windows/macOS пакетов.
- Теги `v*` готовят только **draft prerelease** с общим `SHA256SUMS.txt`. Уже опубликованный релиз изменять запрещено в самом workflow. Full из ручного запуска автоматически в релиз не добавляется.
- Позиционирование **Audiophile music player / Аудиофильский плеер** добавлено в README EN/RU, Cargo/package/Tauri descriptions, заголовок окна и документа, подпись в настройках «Аудио и движок», README внутри Lite, заголовок и заметки будущего релиза. Это выполняет просьбу Zw3LYY после теста Windows 11.
- Базовая версия приложения остаётся `0.2.0` во всех манифестах; beta.2 — prerelease-метка `v0.2.0-beta.2` и суффикс имён пакетов. Нетеговые сборки также получают суффикс `-beta.2`. CI отклоняет тег с другой базовой версией. Bundle identifier `audio.lumen.player`, схема данных и аудиодвижок сохранены.
- Для **установщиков**, только при Full, явно задан `bundle.windows.webviewInstallMode = {type: downloadBootstrapper, silent: true}`. Этот параметр не устанавливает runtime при запуске Portable Lite.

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

Использовать свои локальные WAV/FLAC 16/24 bit 44,1/48/96 kHz, один поддерживаемый lossy-файл, пару треков одного альбома с **разными Track Gain и общим Album Gain**, файл без RG-тегов и копии для записи тегов. Не распространять чужие записи. Слушать на комфортной громкости: кнопка Bit-Perfect поднимает программную громкость до 100%.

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

**ACTIVE — отчёт о фактическом режиме, не сертификат цифровой идентичности.** Внутренний PCM — float32, сохранность исходного PCM32 не гарантируется. Для доказательства bit-perfect нужен отдельный цифровой захват/сравнение с выравниванием задержки и контролем rate/valid bits; сейчас такой loopback не выполнен и движок ради него не меняется.

## Точные модули следующего этапа: Signal Path / ReplayGain / bit-perfect

Это карта для диагностики и последующей отдельной задачи. Перечисленные Rust-модули и аудиологика JS **не изменяются** в beta.2; в preferences.js добавлена только текстовая подпись.

| Модуль | Ответственность и точки проверки |
|---|---|
| `crates/player-audio/src/signal.rs` | `SignalPath` / `SignalStage`, `inspect`: effective stages, reasons, direct_eligible, bit_perfect, verdict/verification; не выводить сертификацию из одного requested Exclusive. Проверить согласованность с dock и lossy/неизвестной точностью. |
| `crates/player-audio/src/engine.rs` | `PlaybackStatus`, `Engine::status`, `set_dsp` / `set_output_options`: requested/effective Exclusive и Direct, source/sample rate, external_decoder, output_format/output_bit_depth, underruns, очередь/границы форматов и реальный bypass. |
| `crates/player-audio/src/output.rs` | `OutputOptions::validate`, `exclusive_formats`, `integer_pcm`: 16/24 valid bits, контейнеры, запрет молчаливого понижения точности в Direct. |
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
| `scripts/audio_ui.test.mjs`, `scripts/polish_ui.test.mjs`, `scripts/beta_ui.test.mjs` | Существующие проверки UI/контрактов; unit-тесты сигналов/DSP/вывода находятся в соответствующих Rust-модулях. Запускать полную проверку только в CI. |

## Что проверено локально и что остаётся

Локальная проверка ограничена чтением Git/исходников, YAML parse (Ruby/Psych), разбором JSON/TOML, синтаксисом встроенных Python/Bash и изменённого JS, проверкой ссылок/`git diff --check`. Эти проверки не доказывают размер реального EXE/ZIP или работоспособность Windows. `cargo build`, `cargo test`, `npm build` и `tauri build` локально не запускались; target/ не создаётся, не удаляется и не пересобирается. Исходный CI blueprint не изменяется. Push, теги, Actions и релиз в этой задаче не выполняются.

Блокеры публикации: успешный облачный CI, фактический ZIP ≤80 MiB с совпавшим SHA-256, приёмка Windows 11/Evergreen Zw3LYY, отсутствие ложных заявлений о bit-perfect. Итог тестера: дата ___; run/commit ___; ZIP bytes ___; SHA-256 ___; WebView2 ___; DAC/driver ___; PASS/FAIL по таблицам ___; замечания без секретов ___.
