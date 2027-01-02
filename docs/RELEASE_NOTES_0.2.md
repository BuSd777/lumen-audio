Lumen Audio 0.2.0 · MusicBee parity beta

Rust-плеер для Windows и macOS: CoreAudio / WASAPI Exclusive, фактический Signal Path, Direct PCM, Parametric / AutoEQ, EBU R128, CUE и Synced Lyrics. Bit-Perfect не сертифицирован цифровым loopback.

В этой волне:
- HTTP / Icecast радио, M3U / PLS и избранное.
- RSS / Atom подкасты, локальные эпизоды и продолжение с позиции.
- Last.fm / ListenBrainz: очередь, подтверждения по каждому сервису, retry.
- Auto-Organize: обязательный dry-run, постоянный журнал и проверяемый Undo с .lrc.
- Duplicate Finder: SHA-256 + метаданные / длительность, без удаления.
- Device Sync: Android / Hi-Fi-DAP / папка, dry-run, оригиналы + относительный M3U8, проверка копий и конфликтов.
- HTTP / JSON пульт с Bearer-токеном, выключен по умолчанию; LAN включается отдельно.
- Рабочие вкладки библиотеки / плейлистов, сохранённые поиск и фильтры.
- Сохранены бета-исправления Mini, Lyrics, альбомов, настроек, Compact / Wide и Portable.
- Финальная полировка Zw3LYY: центрированный логотип и поиск без ⌘K, крупная обложка и 12 компактных строк, воспроизведение кликом по строке, белые ELRC без рамки и полосы прокрутки, боковые вкладки настроек и мягкий ambient из обложки.
- Четыре локальных шрифта, включая Rubik, и импорт своих; отдельный выбор для интерфейса и lyrics.
- Bit-Perfect / Direct PCM в один клик с фактическим Signal Path, пользовательские EQ-пресеты и диагностика ASIO / FlexASIO.

Windows Portable: скачайте Lumen-Audio-0.2.0-windows-x64-portable.zip, распакуйте всю папку и запустите Lumen-Audio-Portable.exe. Fixed WebView2 включён. Установка не нужна; данные остаются в соседней data/. Не передавайте свою data/ другим: там могут быть ключи подключений.

В этом бета-релизе опубликован Windows Portable ZIP. Установщики Windows и macOS из 0.1.0 относятся к предыдущей версии. Пакет не подписан; контрольные суммы — SHA256SUMS-0.2.0.txt и соседний .zip.sha256.

Проверки 2 января 2027: Rust 85/85, JS 9/9, Python 3/3, Rustfmt, Clippy macOS/Windows и MSVC release. Шесть нативных GUI-сценариев — 134/134, все с 0 underruns; CoreAudio-переключения частот и устройств — 0 underruns. Полный протокол и свежие скриншоты: docs/POLISH_VALIDATION.md.

Ограничения: аппаратный WASAPI / Windows UI требуют Windows-приёмки. Радио без HLS / DRM и auto reconnect; подкасты обновляются вручную. Last.fm использует уже авторизованный session key, ListenBrainz — user token. Device Sync копирует в файловую папку, не управляет Android по MTP и не транскодирует. Файлы не удаляются. Auto-Organize — в пределах одного filesystem; Undo защищает изменённые файлы. Полный протокол — docs/SERVICES_VALIDATION.md и README.md.
