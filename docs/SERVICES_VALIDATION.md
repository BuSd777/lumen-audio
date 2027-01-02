# Проверка сервисов и MusicBee-паритета 0.2.0

Дата: 2 января 2027. Платформа локальной проверки: macOS arm64 / CoreAudio, Rust 1.100.0. Исходная база — e021abcca8e0591fe5f49525350f5a3ee2ca55db. Это расширение существующего Liquid Glass плеера; полная идентичность MusicBee не заявляется.

## Автоматические проверки

| Проверка | Результат |
|---|---|
| cargo fmt --all -- --check; git diff --check | Пройдены |
| cargo test --workspace --all-targets --locked | **76/76** |
| cargo test --workspace --doc --locked | Пройдено; doctests отсутствуют |
| cargo clippy --workspace --all-targets --locked -- -D warnings | Пройдено |
| MSVC x86_64 check / Clippy, --no-default-features | Пройдены; это кросс-проверка, без исполнения Windows GUI |
| node --test scripts/audio_ui.test.mjs scripts/beta_ui.test.mjs scripts/services_ui.test.mjs | **6/6** |
| python3 scripts/test_portable.py | **3/3** |
| Debug приложение / CoreAudio example | Собраны |
| actionlint .github/workflows/build.yml | Пройдено |

Санитизированный [лог проверок](services-checks.txt). Сохранены profile.dev debug = 0 и incremental = false. Сторонняя block 0.1.6 сообщает future-incompatibility notice; это не предупреждение Clippy в коде проекта. Тест FSEvents требует разрешённого запуска вне sandbox; итоговый полный Rust-прогон выполнен в таком окружении, TMPDIR ограничен .runtime/tmp/.

## Проверенные сценарии

- Радио: M3U / PLS, порядок станций, валидация HTTP(S), избранное, отказ HLS; отделение ICY metadata, native decoder, чтение всего 2 MB потока с backpressure. Сетевой worker не блокирует async reactor при заполненной очереди.
- Подкасты: RSS / Atom, повторное обновление без дубликатов, сохранение ID / позиции, чтение состояния после открытия заново, проверенная локальная загрузка и resume через нативный движок.
- Скробблинг: порог фактического прослушивания, локальная очередь после перезапуска, отдельные подтверждения Last.fm / ListenBrainz, retry / backoff; реальные HTTP payloads проверены локальным fixture-сервером. Пользовательские ключи и живые аккаунты не использовались.
- Auto-Organize: предварительный план, постоянный write-ahead journal, SHA-256 аудио и .lrc, сохранение ID / плейлистов, rollback при ошибке SQLite, восстановление прерванной операции; Undo отказывается трогать изменённый файл или занятый исходный путь. Watcher сохраняет ID незавершённой операции.
- Duplicate Finder: SHA-256 одинаковых по размеру файлов и нормализованные title / artist / duration, включая границу округления длительности. UI содержит только отчёт.
- Device Sync: dry-run → copy / skip / update / conflict, относительный M3U8, SHA-256, повторный запуск, чужие / изменённые файлы и устаревшие источники. Нет удаления, прямого MTP или транскодирования.
- Remote API: выключен по умолчанию, loopback и отдельный LAN toggle, bearer authorization, ограничения размера / времени, отказ Origin / chunked; успешные HTTP-команды и отсутствие путей / секретов в JSON.
- Вкладки: независимые query / view / playlist / filters, ограниченное восстановление повреждённого состояния, переключение через нативный UI.

## GUI и CoreAudio

| Нативный сценарий | Результат | Доказательство |
|---|---|---|
| Сервисы: радио → подкаст → local → resume, API, вкладки, темы, минимальное окно | **19/19**, **0 underruns**, один stream | [JSON](services-smoke-report.json) |
| Все 10 бета-исправлений | **18/18**, **0 underruns** | [JSON](services-beta-smoke-report.json) |
| Аудиорегрессия | **21/21**, **0 underruns** | [JSON](services-audio-smoke-report.json) |
| Общая регрессия | **31/31**, **0 underruns** | [JSON](services-regression-smoke-report.json) |
| CoreAudio CLI: 44,1 → 48 → 96 → 48 кГц, наушники / динамики, Hog F32 | **0 underruns**, error=None | [Лог](services-coreaudio.txt) |

В трёх промежуточных расширенных services-прогонах финальная проверка обнаружила по **1 underrun**, без ошибки декодера / WebView. [Все три наблюдения](services-underrun-observation.json) сохранены. Добавлены раздельные диагностические device_underruns / buffer_underruns и статусы этапов; общий счётчик по-прежнему учитывает оба типа без сброса или фильтрации. Диагностический прогон локализовал **аппаратный CoreAudio xrun** до первого capture радио; buffer_underruns оставался равен нулю. Успешный повтор до диагностики прошёл 18/18. Финальный прогон с одной секундой стабилизации после создания HTTP fixtures прошёл **19/19**, device_underruns=0 и buffer_underruns=0. Устранение всех возможных причин аппаратного xrun не заявляется; это не гарантия отсутствия underruns на любом устройстве или под нагрузкой.

GUI harness ограничен **75 секундами**, JavaScript watchdog — **65 секундами**, завершение процесса — terminate / kill. CoreAudio CLI имеет внешний subprocess timeout **60 секунд**, AirPlay исключён через --local-only. Прогоны используют изолированные .runtime/ каталоги и incognito WebView только в debug smoke. Пользовательская музыка не менялась: звучат тихие синтетические сигналы, HTTP fixtures обслуживаются на loopback.

## UI и пакеты

Снимки Dark / Light / Clear, радио, подкастов, настроек подключений, пульта и Sync: [каталог](screenshots/services/) и [provenance](screenshots/services/provenance.json). Источник — нативный WKWebView, Retina 2×, окна 1240×820 и 860×640. Каждый PNG содержит origin metadata; пиксели совпадают с исходным capture. [Визуальное ревью](SERVICES_UI_REVIEW.md) ограничено macOS.

Workflow по тегу v* собирает Windows x64 NSIS / MSI / Portable ZIP с fixed WebView2 и macOS arm64 .app.zip / .dmg, вычисляет SHA-256 и публикует prerelease для beta-тега. Локальные MSVC check / Clippy не заменяют Windows CI build и аппаратную приёмку WASAPI. Старый Portable 0.1.0 не является сборкой 0.2.0.

Пакеты не подписаны / не нотарифицированы. Реальные RSS / Icecast endpoints, Last.fm / ListenBrainz с личными ключами, перенос на реальные Android-устройства и Hi-Fi / DAP плееры, длительная работа и крупная медиатека требуют дальнейшей приёмки. Для Android используется папка / смонтированный носитель; обычный MTP на macOS переносится отдельным клиентом. Подробные ограничения и команды — в [README](../README.md).
