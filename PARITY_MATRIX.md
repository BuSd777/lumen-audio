# Паритет с MusicBee 3.7.9849

Дата среза: **2 января 2027**, Asia/Tomsk. Ветка `feat/musicbee-parity` создана от `main` (`aeef922`, стабильный 0.1.0). Это развитие независимого Rust + Tauri плеера под MIT. Релиз 0.1.0 на `main` не изменён.

**Функциональная готовность по этой матрице: 57.8% (52/90 баллов); бета: 52.2% (47/90, e021abc); Волна 2: 50.6% (45.5/90, 018b85a); вход аудиоэтапа: 44.4% (40/90, 92ea765).**

Это оценка **охвата функций**, а не процент восстановленного исходного кода, качества звука или доказанного совпадения с MusicBee. PCM, UI и драйверы MusicBee в этой работе не запускались и не сравнивались A/B. Утверждение «всё 1-в-1» было бы неверным. Волна 1 существенно реализована, но её приёмка остаётся частичной: нет измеренного профиля realme Buds Air 8 Pro, сертификации bit-perfect и аппаратного Windows-прогона.

## Источники и границы исследования

- **А** — read-only [MUSICBEE_AUDIT.md](../musicbee-research/MUSICBEE_AUDIT.md), [README](../musicbee-research/README.md), [инвентаризация](../musicbee-research/evidence/INVENTORY.md) и `evidence/provenance.json`. Исследуемый EXE — 3.7.9849.25927; версия зафиксирована аудитом 31.12.2026, а не объявлена последней вообще. Аудит устанавливает параметры и ветви, но не измеренное поведение.
- **К** — [официальный каталог MusicBee](https://www.getmusicbee.com/): обзор воспроизведения, тегов, устройств, CD, оформления и интеграций. Это обзор возможностей семейства, не отдельный runtime-тест каждого пункта в 3.7.9849.
- **Т** — функциональные сценарии из задания пользователя (Watch Folders, Column Browser, smart rules, счётчики и организация). Текстовый аудит не содержит полного runtime-протокола этих экранов MusicBee, поэтому совпадение каждой детали поведения не объявляется доказанным.
- **Д** — собственный код и воспроизводимые проверки этой ветки, перечисленные ниже.

Каталоги исследования `vendor/`, `decompiled/`, EXE/DLL, SDK C# и ресурсы **не открывались и не переносились**. В репозитории нет BASS или бинарной зависимости от установленного MusicBee. Читаемые отчёты использованы как поведенческая спецификация; формально независимый двухкомандный clean-room аудит не заявляется. Windows installer стабильного релиза не является проверкой нового кода этой ветки.

## Как считается готовность

Каждая строка A–H — одна равновесная группа пользовательских возможностей: **1** — основной сценарий реализован и проверен, **0.5** — существенный сценарий есть, но имеются перечисленные ограничения/неподтверждённая целевая платформа, **0** — отсутствует. Столбец 0.1.0 — точка до ветки; «Сейчас» — итог ветки. `100 × сумма / число строк`, без округления отдельных групп. Группы сформированы по областям аудита/каталога; детализация влияет на итог, это не универсальная метрика размера MusicBee. Расширения X и неподтверждённые U не увеличивают знаменатель и не завышают результат.

Пересчитать числа можно из этого файла без сети:

```sh
python3 - <<'PY'
import re
from pathlib import Path
rows = re.findall(r'^\| ([A-H]\d{2}) \|.*?\| (0(?:\.5)?|1) \| (0(?:\.5)?|1) \|', Path('PARITY_MATRIX.md').read_text(), re.M)
for column, label in [(1, '0.1.0'), (2, 'Сейчас')]:
    points = sum(float(row[column]) for row in rows)
    print(f'{label}: {points:g}/{len(rows)} = {100*points/len(rows):.1f}%')
PY
```

## Проверка базы текущего аудиоэтапа

Вход: корень репозитория, чистая feat/musicbee-parity, HEAD 92ea765; последние пять коммитов проверены. Запрошенного PARITY_MATRIX.md в этом коммите не было: протокол находился в MUSICBEE_PARITY.md. Здесь сохранены те же **90 строк и веса**; прежнее имя ведёт сюда.

Все незакрытые строки аудио/форматов на входе: **A03, A04, A07, A09, A10, A12, A14, A15, A16, A17, A18, A19, A20, A21, A22, A23, A24; G02, G03, G04, G05, G06, G07, G12**. Связанная аппаратная приёмка **F05/F06** тоже была частичной. Исходные формулировки сохранены в истории 92ea765:MUSICBEE_PARITY.md; таблица ниже показывает текущий результат, включая оставшиеся нули.

Новый аудиопротокол, ограничения и свежие снимки — [AUDIO_VALIDATION.md](docs/AUDIO_VALIDATION.md). Полный паритет 1-в-1 **не достигнут**: отсутствующие ASIO/DSD/CD/plugin backends и неподтверждённые Windows hardware/bit-perfect не закрываются наличием новых экранов.

## Матрица

### Аудиодвижок и DSP

Основание: А §4.1–4.9, §7.2; К. Независимые RBJ-фильтры и rubato не объявляются побитовой копией BASS FX/SRC.

| ID | Возможность | 0.1.0 | Сейчас | Волна / фактический результат и остаток |
|---|---|---:|---:|---|
| A01 | Transport, seek, громкость | 1 | 1 | Есть; seek декодирует от начала, на длинных записях медленный |
| A02 | Непрерывный PCM gapless и предзагрузка | 1 | 1 | В1: один stream; точная граница WAV и непрерывное состояние SRC проверены |
| A03 | Gapless сжатых форматов / encoder delay | 0.5 | 0.5 | MP3/Opus delay, простой MP4 edit и FLAC/CUE boundaries проверены; сложные edit lists и точный trim произвольного ADTS AAC остаются |
| A04 | Настраиваемый Crossfade | 0 | 0.5 | В1: 0–12 s, линейное перекрытие с раздельным RG; В2: исключения альбомов, разные кривые, manual/automatic transitions |
| A05 | ReplayGain Track / Album / Off | 1 | 1 | В1: выбранный отсутствующий gain = 0 dB; Track не подменяется Album |
| A06 | Gain preamp и защита от clipping | 1 | 1 | В1: отдельные RG/EQ preamp, известный peak, soft limiter; универсальность limiter MusicBee аудитом не доказана |
| A07 | Smart ReplayGain All / контекст альбома | 0 | 0 | В2: у MusicBee отдельная политика выбора и fallback; не имитируется названием Album |
| A08 | 10/15 EQ, частоты/ширины, включение | 1 | 1 | Есть; частоты и целевые ширины из текстового аудита, коэффициенты независимые |
| A09 | Пресеты EQ и импорт настроек | 0.5 | 0.5 | В2: менеджер, AutoEQ import/export PK/shelves/LP/HP, до 30 фильтров; отдельные L/R в .sde по-прежнему усредняются |
| A10 | Автовыбор EQ по жанру | 0 | 0 | В2: ручные профили есть, автоматическая привязка не сделана |
| A11 | Баланс L/R / pan | 0 | 1 | В1: плавное ослабление одного канала, без усиления второго |
| A12 | SRC и политика выбора частоты | 0.5 | 0.5 | В2: target rate, match первого источника, down-only, фактический SRC в Signal Path; смешанная очередь сохраняет один stream, автоматической hardware-смены на каждом треке нет |
| A13 | Shared output и выбор устройства | 1 | 1 | CoreAudio проверен; существующий WASAPI shared и fallback сохранены |
| A14 | WASAPI Exclusive | 0 | 0.5 | В2: wasapi event-driven Exclusive, integer/float, aligned period, MMCSS Pro Audio, Shared fallback; MSVC check/Clippy, Windows hardware не проверен |
| A15 | Direct / bit-perfect output | 0 | 0.5 | В2: Signal Path и строгий transparent Direct guard; любой DSP/RG/SRC запрещает положительный вывод; внутренний float32, цифровая bit-perfect сертификация отсутствует |
| A16 | ASIO, mapping и driver buffer | 0 | 0 | В2: независимый backend, не загружать bassasio.dll |
| A17 | Multichannel и явный downmix | 0 | 0 | В2: сейчас поддержаны mono/stereo; прочие файлы отклоняются |
| A18 | Upmix / stereo enhancer | 0 | 0 | В2; баланс не заменяет эти DSP |
| A19 | Tempo / pitch | 0 | 1 | В2: независимые Speed / Tempo / Pitch; streaming stereo WSOLA + sinc, длина/частота/синхронность проверены; не побитовая копия BASS FX |
| A20 | Silence removal / trim / add silence | 0 | 0.5 | В2: leading/trailing Silence Trimmer, сохранение внутренней тишины и исходного времени; полного набора add-silence/переходных политик нет |
| A21 | Пользовательские buffers / load entire file | 0 | 0.5 | В2: настраиваемый output buffer 128–8192 frames в пределах устройства; load-entire-file и все buffer-политики MusicBee не реализованы |
| A22 | Winamp DSP / input bridge | 0 | 0 | В2: плагинная архитектура; чужие DLL не включены |
| A23 | DSD RAW / DoP и отдельная output policy | 0 | 0 | В2; наличие DSD в MusicBee подтверждено, SACD ISO отдельно не подтверждён |
| A24 | Анализ громкости и запись ReplayGain | 0 | 1 | В2: Rust BS.1770 integrated LUFS/true peak, RG2/EBU, album gating, preview, защищённая запись Lofty и проверяемый undo; CUE анализируется, per-track теги общего образа не заменяются |

### Библиотека, поиск, фильтры

Основание: А §5–7, К, Т. Индекс Lumen — собственная SQLite БД, не parser `.mbl`.

| ID | Возможность | 0.1.0 | Сейчас | Волна / фактический результат и остаток |
|---|---|---:|---:|---|
| B01 | Папки, индекс, ручной incremental rescan | 1 | 1 | Есть; mtime/size и кэш метаданных |
| B02 | Watch Folders | 0 | 1 | В1: native notify, debounce 400 ms, создание/изменение/удаление, rescan при overflow |
| B03 | Изменения offline и перенесённые файлы | 0 | 0.5 | В1: scan после подписки, dev/inode или Windows file index, сохранение ID/статистики; перенос между томами не узнаётся |
| B04 | Мгновенный поиск по метаданным | 1 | 1 | Есть: UI debounce 120 ms, Unicode lower; В2: FTS/виртуализация и большой нагрузочный корпус |
| B05 | Column Browser Жанр → Артист → Альбом | 0 | 1 | В1: каскад и общий поиск; фиксированные три колонки, single-select |
| B06 | Альбомы / исполнители / избранное | 1 | 1 | Бета: обложка раскрывает полный список disc/track, duration, Play Album/per-track/current; артист → альбомы → треки; unit + native smoke |
| B07 | Умные правила AND / OR | 0 | 1 | В1: жанр/артист/альбом/title/year/format/bitrate/rating/play/skip/date/duration, вложенные группы |
| B08 | Динамические умные плейлисты | 0 | 1 | В1: в БД хранится правило; результат пересчитывается, не фиксированный список ID |
| B09 | Рейтинг 0–5 | 0 | 1 | В1: целые звёзды в SQLite; перенос рейтинга в файловые теги — В2 |
| B10 | Play/Skip Count, Added/Last Played | 0 | 0.5 | В1: фактически отрендеренное время, половина трека/240 s; Next = skip. В2: настраиваемые пороги и точный ledger коротких переходов |
| B11 | Поиск дубликатов | 0 | 1 | В3: SHA-256 идентичных файлов + normalized title/artist и duration ±1 с; отчёт ошибок, без автоудаления |
| B12 | Несколько библиотек / inbox | 0 | 0 | В2: единая библиотека приложения, `LUMEN_DATA_DIR` только для изоляции данных |
| B13 | Virtual/custom tags и произвольные фильтры | 0 | 0 | В2: whitelist правил не является языком формул MusicBee |
| B14 | Отдельные политики audiobook/podcast progress | 0 | 0.5 | В3: persistent podcast bookmark, локальный кэш и resume; отдельных audiobook-политик нет |

### Теги, обложки, организация файлов

Основание: А §5, §7; К, Т. Любая запись — явное действие в редакторе; scan не меняет исходные файлы.

| ID | Возможность | 0.1.0 | Сейчас | Волна / фактический результат и остаток |
|---|---|---:|---:|---|
| C01 | Чтение тегов и свойств файла | 1 | 1 | Lofty: базовые теги, genre, bitrate, RG, lyrics; поддержка зависит от контейнера |
| C02 | Редактор тегов одного файла | 0 | 1 | В1: title/artist/album/album artist/genre/year/track/disc/lyrics |
| C03 | Массовое редактирование | 0 | 1 | В1: выбор изменяемых полей, staging/reparse/sync, оригинал в sibling .bak, отчёт по файлам |
| C04 | Встроенные и folder/cover обложки | 1 | 1 | Есть; производный JPEG-кэш, исходные изображения не подменяются при scan |
| C05 | Замена / удаление embedded artwork | 0 | 1 | В1: выбор изображения, проверка формата/размера, пакетная запись |
| C06 | Переименование по шаблону / organise | 0 | 1 | В3: 8 tokens, обязательный dry-run, collisions, audio+.lrc и ID; persistent write-ahead journal, SHA-256 Undo / interrupted recovery; один filesystem |
| C07 | Автоорганизация при добавлении | 0 | 0 | В2: сейчас только явный preview/apply, scan ничего не переносит |
| C08 | Получение тегов из имени/пути | 0 | 0 | В2: обратный parser шаблонов не сделан |
| C09 | Online auto-tag / идентификация альбома | 0 | 0 | В2: сетевые провайдеры, сопоставление, подтверждение результата |
| C10 | Online artwork / artist data | 0 | 0 | В2: есть только локальные изображения |
| C11 | Все custom/multi-value поля, advanced tools | 0 | 0 | В2: редактор ограничен перечисленными полями, не полная схема тегов MusicBee |

### Очередь и плейлисты

Основание: А §5; К, Т. Auto-DJ использует тот же безопасный rule compiler, что и Smart Playlists.

| ID | Возможность | 0.1.0 | Сейчас | Волна / фактический результат и остаток |
|---|---|---:|---:|---|
| D01 | Очередь, reorder/remove, запуск альбома | 1 | 1 | Есть; порядок и повторяющиеся ID сохраняются |
| D02 | Play Next / Enqueue | 0 | 1 | В1: append без открытия stream; Play Next сохраняет current/position, перестраивая источник |
| D03 | Shuffle / repeat и album modes | 0.5 | 0.5 | Есть простые shuffle/repeat queue; В2: repeat track, album shuffle, ограничения повторов |
| D04 | Auto-DJ по правилам | 0 | 0.5 | В1: раннее дозаполнение до 5 случайных кандидатов, исключение history/current/future; В2: веса/альбомные/рекомендательные политики |
| D05 | Импорт M3U / M3U8 / PLS | 1 | 1 | Локальные UTF-8/BOM, relative paths, порядок/повторы, FileN numeric; Windows path на Mac требует переноса |
| D06 | Экспорт M3U / M3U8 / PLS | 0 | 1 | В1: UTF-8, absolute paths, no-overwrite; URL playlists и legacy encodings — В2 |
| D07 | Управление сохранёнными плейлистами | 0.5 | 0.5 | Есть создание/прослушивание; В2: rename/delete/folders и полный редактор сохранённого списка |
| D08 | Stop after current / sleep / automation | 0 | 0 | В2: не выдавать pause за полноценный планировщик |
| D09 | Восстановление queue/session после выхода | 0 | 1 | Бета: очередь с повторами, текущий ID и позиция в session.json; Nothing / Resume с начала / Restore Position в паузе; unit tests |

### Тексты

Основание: А §5, §7; К. Совместимость SYLT/LRC — собственный parser и открытый Lofty.

| ID | Возможность | 0.1.0 | Сейчас | Волна / фактический результат и остаток |
|---|---|---:|---:|---|
| E01 | Embedded USLT / Lyrics | 1 | 1 | Бета: прямое Lofty-чтение USLT/LRC, FLAC/Vorbis LYRICS/SYNCEDLYRICS, MP4 ©lyr, независимо от кэша индекса; реальные tagged fixtures |
| E02 | Синхронный sidecar LRC | 0 | 1 | LRC/.LRC, multi timestamps, offset, highlight, click-to-seek и автоскролл; оба lyrics view следуют audible position |
| E03 | Embedded SYLT | 0 | 1 | Бета: MS и MPEG-frame timestamps через native layer/version/sample rate; реальные MP3-tag fixtures |
| E04 | Редактирование lyrics | 0 | 0.5 | В1: обычный/LRC текст в тегах; В2: timeline editor и запись SYLT |
| E05 | Online lyrics providers | 0 | 0.5 | Бета: LRCLIB exact/search, identity/duration matching, bounded requests, cache; offline HTTP mock. Живой LRCLIB не проверен |

### Окно, визуализация и управление

Основание: А §5–6 и комплектный Theater; К. Сохраняется собственный Liquid Glass дизайн, визуальное копирование MusicBee не является целью.

| ID | Возможность | 0.1.0 | Сейчас | Волна / фактический результат и остаток |
|---|---|---:|---:|---|
| F01 | Основное окно / локальные клавиши | 1 | 1 | Space, Cmd/Ctrl K, Cmd/Ctrl ←/→, Escape; Windows caption controls сохранены |
| F02 | Mini-Player | 1 | 0.5 | Бета: async IPC/spawn_blocking, ready handshake, reuse, native close recovery/watchdog; state test и macOS cycles. Windows UI runtime не проверен |
| F03 | Theater / Cover Fullscreen | 0 | 1 | В1: native fullscreen, обложка/спектр/текст и transport, выход Escape |
| F04 | FFT / визуализация реального output | 1 | 1 | FFT2048 / 96 bins, bars/wave, целевые 60 events/s; не весь набор MusicBee visualizer plugins |
| F05 | Глобальные настраиваемые хоткеи | 0 | 0.5 | В1: Play/Pause/Next/Previous, native registration и rollback; В2: все действия и физическая проверка Windows |
| F06 | Системные медиаклавиши / Now Playing / SMTC | 0.5 | 0.5 | Souvlaki интеграция сохранена; MSVC проверен, физические клавиши/Windows session не проверены |
| F07 | Оформление / пользовательские layouts/skins | 0.5 | 0.5 | Бета: тема в Настройках, Compact/Wide bar, optional queue+lyrics, nav tabs, adaptive cover; редактора MusicBee skins нет |
| F08 | Tray / notifications / desktop widgets | 0 | 0 | В2: Mini-Player не заменяет весь набор |

### Форматы, CD, конвертер, устройства

Основание: А §2, §4.9; К. Наличие компонента в поставке MusicBee доказывает компонент, а не успешность каждого файла. Неподдерживаемый формат в Lumen нельзя считать закрытым по одному расширению файла.

| ID | Возможность | 0.1.0 | Сейчас | Волна / фактический результат и остаток |
|---|---|---:|---:|---|
| G01 | Основные FLAC/MP3/AAC-M4A/Vorbis/Opus/WAV | 1 | 1 | Native Rust: FLAC/WAV/ALAC/AAC-M4A/MP3/Vorbis/Opus/AIFF; собственные PCM fixtures и независимый локальный ffmpeg oracle |
| G02 | WMA/WavPack/APE/TAK/OptimFROG и др. | 0 | 0.5 | В2: native WavPack lossless mono/stereo (декодируется в память); редкие форматы — явный opt-in локального ffmpeg, доступность зависит от его сборки; OptimFROG/MIDI не обещаются |
| G03 | MIDI / tracker / Winamp input formats | 0 | 0 | В2; MIDI synth не реализован |
| G04 | Audio CD playback | 0 | 0 | В2: чтение диска отсутствует |
| G05 | CD ripping / secure verification | 0 | 0 | В2: отдельный путь, не импорт WAV |
| G06 | CD burning | 0 | 0 | В2: отсутствует |
| G07 | Audio converter / encoding presets | 0 | 1 | В2: очередь WAV16/24, FLAC16/24, Opus, Vorbis; MP3/AAC через явный локальный ffmpeg, шаблоны, RG/DSP, теги/обложки, cancel, no-clobber; один трек рендерится в память |
| G08 | Sync/transcode на устройства / playlists | 0 | 0.5 | В3: dry-run → оригиналы + relative M3U8, SHA-256, idempotent copy/update owned files; Android / Hi-Fi-DAP / folder. Без MTP/device DB, удаления и транскодирования |
| G09 | iPod/iPhone integration | 0 | 0 | В2: проприетарные коннекторы MusicBee не включены |
| G10 | Internet radio / URL streams / HLS | 0 | 0.5 | В3: HTTP(S) / Icecast, M3U/PLS и избранное, native decode / bounded reads. Без HLS, ICY song titles и auto reconnect |
| G11 | Podcast subscriptions / downloads | 0 | 1 | В3: RSS/Atom, подписки, ручной refresh, downloads и resume; UTF-8 / bounded HTTP, позиции сохраняются при обновлении и отписке |
| G12 | CUE / image albums / chapter navigation | 0 | 1 | В2: UTF-8/CP1251/Shift-JIS CUE, INDEX00/01 и gaps, virtual tracks/теги/очередь, sample-exact общий decoder/SRC; split export; legacy encoding определяется эвристически |

### Интеграции

Основание: А §5, output Upnp branch; К. Доступность внешнего сервиса на конкретную дату — отдельный вопрос от наличия integration code в MusicBee.

| ID | Возможность | 0.1.0 | Сейчас | Волна / фактический результат и остаток |
|---|---|---:|---:|---|
| H01 | Last.fm scrobbling / love | 0 | 0.5 | В3: Last.fm + ListenBrainz, локальные ключи, durable per-service acknowledgements/retry; Last.fm session key вводится вручную, love API нет |
| H02 | Online recommendations / related artists | 0 | 0 | В2: Auto-DJ сейчас работает только с локальными правилами |
| H03 | Groove catalog integration | 0 | 0 | Упоминается К; В2 только после проверки фактической работоспособности сервиса |
| H04 | UPnP/DLNA remote output | 0 | 0 | В2: не путать с системным выбором локального устройства |
| H05 | Remote control / controller integrations | 0 | 1 | В3: HTTP/JSON transport/status/queue/seek/volume, Bearer, disabled/loopback default и отдельный LAN; read/body bounds, без файлового API |
| H06 | Plugin SDK / addon ecosystem | 0 | 0 | В2: API MusicBee 44/revision 59 не реализуется и не копируется |
| H07 | SoundCloud integration | 0 | 0 | Упоминается К; В2: сетевой провайдер, без загрузки защищённых записей для разработки |

### Дополнения задачи и неподтверждённые пункты (вне процента)

| ID | Возможность | Статус |
|---|---|---|
| X01 | AutoEQ / Equalizer APO import/export | В2: PK/shelves/LP/HP, Preamp/Fc/Gain/Q, до 30 активных фильтров в двух каскадах, JSON-пресеты, export/delete. Graphic Q экспортируется для 48 kHz. Встроенный Air 7 Pro не подменяет Air 8 Pro |
| X02 | realme Buds Air 8 Pro | **Измеренного профиля нет**. Доступна явно подписанная нейтральная отправная точка, это не AutoEQ-коррекция АЧХ. В открытом каталоге AutoEQ точная модель не подтверждена; нужен измеренный preset для конкретного ANC/посадки |
| X03 | macOS Integer/Float Hog | RAII, physical stereo integer16/32 или float32, проверка после старта, восстановление и Shared fallback. На встроенном выходе наушников подтверждён Hog float32 и 0 underruns; integer DAC и digital loopback не проверены |
| X04 | Liquid Glass / Windows 11 Acrylic / DWMWCP_ROUND | macOS NSGlassEffectView проверен живым приложением. Acrylic→Mica и DWMWCP_ROUND сохранены; Windows API типизированы MSVC, визуальная проверка Windows 11 не выполнена |
| X05 | Перенос медиатеки MusicBee .mbl | Не поддержан: схема аудита неполная, пользовательского specimen нет. Переносить через M3U/M3U8/PLS и обычные файловые теги |
| U01 | SACD ISO | Аудит **не подтверждает**; не включать в обещанные форматы MusicBee или Lumen |
| U02 | Произвольные VST/VST3 / x64 в x86 host | DLL в инвентаризации не доказывает такой сценарий. Открытый plugin host — отдельное исследование В2 |
| U03 | Каждый hidden flag / сторонний addon | По доступной базе полного каталога нет. Матрица охватывает наблюдаемые области, а не объявляет все private ветви полностью восстановленными |

## Что сделано в Волне 1

Аудиопуть В2: decoder/CUE region → Silence Trimmer → WSOLA Tempo → непрерывный sinc Speed/Pitch/SRC → ограниченные tail/head перехода → отдельный RG каждого источника → сумма Crossfade → graphic/parametric EQ/preamp → volume/balance → limiter/crossfeed → output. При Crossfade 0 PCM не перекрывается. Direct разрешён только при Exclusive, Crossfade 0 и полностью transparent DSP; effective status проверяет source/output rate и отсутствие внешнего декодера. Signal Path не выдаёт сертификат Bit-Perfect без цифровой проверки.

Shared ring имеет запас около 4 s на начальной частоте (минимум 65 536 frames); Crossfade может увеличить его до fade+2 s. Shared hardware callback запрашивает 1024 frames в пределах поддерживаемого диапазона. Перед стартом/seek готовится минимум 250 ms либо весь короткий остаток. Rubato и аудиокрейт оптимизированы и в dev-сборке: создание sinc-таблиц не должно отнимать весь остаток предыдущего трека. Callback не читает файлы/SQLite и не делает IPC.

WASAPI Exclusive живёт на собственном MTA thread с negotiation до передачи render callback. CoreAudio Hog захватывается только после проверки hardware integer/float format и освобождается после потока. Ошибка negotiation или stream construction/start даёт одну попытку Shared с отдельным `output_notice`; requested mode не подменяет effective mode. В случае потери устройства уже во время работы ошибка показывается пользователю; бесконечный restart loop не запускается.

Библиотека: native watcher и сервис Auto-DJ работают вне UI/audio callback. SQLite rules используют whitelist колонок/операторов и SQL parameters, Unicode lower, depth≤8/nodes≤128; JSON не превращается в произвольный SQL. Старый JSON-кэш genre/bitrate инвалидируется и дополняется из тегов, пользовательская статистика сохраняется отдельно. Перенос файла по известной identity сохраняет playlist links и rating.

Теги пишутся через собственный sibling staging-файл с повторным чтением, sync и сохранением оригинала `имя.lumen-<nonce>.bak`. Массовая операция имеет результат по каждому файлу, не обещает атомарность всей партии. Организация файлов требует preview/apply, не заменяет коллизии, переносит `.lrc`, сохраняет ID; ошибка БД возвращает файлы назад. В3 добавляет write-ahead журнал, SHA-256 Undo и восстановление незавершённого перемещения; перенос между томами не поддерживается.

Реализация: [engine/DSP](crates/player-audio/src/), [library/rules/watch/tags/lyrics](crates/player-library/src/), [Tauri-команды](src-tauri/src/parity.rs), [хоткеи](src-tauri/src/shortcuts.rs), [UI](frontend/js/parity.js). Настройки сохраняются в `dsp.json`, `preferences.json`, `eq-profiles.json`, очередь — в `session.json`. Portable направляет их, SQLite, обложки, lyrics-cache, логи и WebView2 profile в sibling `data/`; installed-mode использует app data.

## Проверка и доказательства

Текущий аудиопротокол и снимки: [AUDIO_VALIDATION.md](docs/AUDIO_VALIDATION.md). Историческая Волна 1: [PARITY_VALIDATION.md](docs/PARITY_VALIDATION.md). Автотесты включают точную PCM-границу, Crossfade endpoints/короткие треки, RG/peak/clipping/balance, direct renderer, SQLite/rule injection/миграцию, реальные FSEvents create/rename/delete, batch tags с неизменным PCM и .bak, rollback file+.lrc при deferred commit error, LRC/SYLT, M3U/M3U8/PLS round-trip и AutoEQ shapes.

В3 закрывает базовые radio/podcasts, hash duplicate report, organize journal/Undo, folder sync и Remote API; остаток B/C/D/E/H и границы G08–G11 перечислены в строках таблицы. Бета-этап дополнительно реализовал session restore, embedded synchronized lyrics и LRCLIB-клиент.

Аудиоостаток: сложный gapless AAC/MP4 A03, расширенные переходы A04, Smart RG A07, отдельные L/R пресеты A09, genre EQ A10, hardware rate на каждом треке A12, Windows hardware A14/F06, digital loopback/PCM32 A15, ASIO A16, multichannel A17, upmix/enhancer A18, полные silence/buffer политики A20/A21, Winamp bridge A22, DSD/DoP A23, MIDI/CD G03–G06 и неподдержанные редкие форматы G02. Это реальные незакрытые задачи.


## Фиксация Волны 2 · 1 января 2027

Финальные fmt / Clippy / 52 Rust-теста / 2 JS-теста / MSVC typecheck и Clippy прошли. Нативный GUI 21/21; CoreAudio 44.1/48/96/48 kHz, локальные выходы и Hog F32: 0 underruns, без ошибки смены частоты. Протокол и снимки сохранены в [docs/AUDIO_VALIDATION.md](docs/AUDIO_VALIDATION.md). На момент фиксации Волны 2 полная Windows-линковка и hardware-прогон не были выполнены; release-линковка с bundled SQLite добавлена бета-этапом ниже, аппаратная приёмка остаётся открытой.

## Zw3LYY · Windows Portable и бета-исправления

Доказательства: [BETA_VALIDATION.md](docs/BETA_VALIDATION.md), [GUI JSON](docs/beta-smoke-report.json), [снимки](docs/screenshots/beta/). В исходном запросе девять нумерованных замечаний; portable paths и создание ZIP отдельно учтены как пункты 9/10.

| № | Замечание | Результат | Проверено / остаток |
|---|---|---|---|
| 1 | Mini перестаёт отвечать | Исправлен жизненный цикл | State machine + native macOS create/restore/close/reopen; Windows WebView runtime не запускался |
| 2 | Synced Lyrics | Реализованы | SYLT MS/MPEG, USLT LRC, Vorbis LYRICS/SYNCEDLYRICS, MP4 ©lyr, LRC, LRCLIB mock, highlight/seek/scroll; живой LRCLIB не проверен |
| 3 | Раскрытие альбома / артиста | Реализовано | Нумерация, порядок disc/track, duration, Play Album/per-track/current; unit + native smoke |
| 4 | Правая панель Очередь + Слова | Реализована | Settings toggle, оба lyrics view синхронны; библиотека и panel не пересекаются в 860×640 |
| 5 | Настройки и перенос Dark Glass | Реализованы | Аудио/движок и вид; device/buffer/startup/RG/clipping/trim/crossfade; DSP/Signal shortcuts |
| 6 | Шапка с рабочими кнопками | Исправлена | Mini, Signal Path, Settings; SVG/title/aria-label; native decorations сохранены |
| 7 | Compact / Wide Player Bar | Реализован | Compact max 1120 px; transport/progress/volume/Signal/EQ вместе; снимки 1600×900 и 860×640 |
| 8 | Акцент обложки | Исправлен | Saturation/brightness/hue weighting; отсеивание грязного зелёного/серого; unit tests, migration/rescan |
| 9 | Portable paths | Реализованы | flag / data / exe name / env; lazy AppData fallback не вызывается; SQLite/cache/config/logs/WebView в data |
| 10 | Windows Portable ZIP | Собран локально | Настоящий linked MSVC x64 release EXE + fixed WebView2 + empty data + checksum; packaging tests и CI шаг; запуск на Windows ещё нужен |

Не объявляется доказанным по одному typecheck фактическое поведение Windows WebView/драйверов. ZIP готов к передаче тестеру; аппаратные WASAPI/SMTC и чистый Windows-профиль требуют отдельной runtime-приёмки. `.runtime/`, `target/`, `.tools/`, `dist-windows/` в Git не включены.

## Волна 3 · 0.2.0 beta

Рабочие вкладки библиотеки и плейлистов, ListenBrainz, радио/RSS и файловые операции реализованы как расширения существующего Liquid Glass. Это собственные сценарии с описанными границами, без утверждения о полной поведенческой идентичности MusicBee. [Протокол новой волны](docs/SERVICES_VALIDATION.md), [загрузка и запуск](README.md). Windows hardware и внешние аккаунты проверяются отдельно.
