# Lumen Audio v0.2.0-beta.2 · Audiophile music player

**Аудиофильский плеер / Audiophile music player для Windows и macOS на Rust.** Прозрачный Signal Path, WASAPI Exclusive / CoreAudio, Direct PCM, DSP / AutoEQ и ReplayGain — с отображением фактического режима вывода.

## Что меняется после beta.1

- **Windows Portable Lite:** системный Microsoft Evergreen WebView2 x64 вместо включённого fixed runtime. CI ограничивает ZIP **80 MiB (83 886 080 байт)**; фактический размер подтверждается артефактом успешной сборки. ZIP beta.1 весил 448,4 МБ, из которых 97,4% занимал fixed WebView2.
- Имя архива — `Lumen-Audio-0.2.0-beta.2-windows-x64-portable-lite.zip`. Скачайте также `SHA256SUMS.txt` из того же релиза, сверьте SHA-256 и распакуйте **всю папку**. Запустите `Lumen-Audio-Portable.exe`; `portable.flag` и `data/` должны остаться рядом.
- Если Evergreen отсутствует, установите официальный Microsoft WebView2 Runtime x64 и повторите запуск. Lite не включает и не устанавливает runtime автоматически. Для офлайн-систем предусмотрен **Portable Full** с fixed WebView2: отдельный ручной CI `full_bundle=true` также готовит NSIS/MSI. Full не добавляется в этот черновик автоматически.
- Сохраните свою `data/` при обновлении, распаковывая новую версию отдельно. Не делитесь профилем с ключами подключений. Для Full обновляйте весь пакет вместе с WebView2/.
- Audiophile-позиционирование явно отражено в README EN/RU, описаниях приложения и подписи в настройках аудио по просьбе Zw3LYY (Windows 11).
- Новый облачный CI использует Rust cache, проверяет SHA-256 до upload и после download, отдельно проверяет размер/состав Lite. Windows Lite и macOS arm64 .app.zip/.dmg входят в стандартный черновик; Full — опция ручного прогона.
- Исправлен выбор Shared-формата при смене частоты: U8 исключён, поддержаны F32/F64/I32/I24/I16. Согласование WASAPI Exclusive сохраняет исходную integer-точность; сообщения об ошибках показывают этап и HRESULT без вложенного Debug. Обязательна повторная приёмка 16/44.1, 24/48, 24/96 и 24/192 на Windows 11.
- Раздельный масштаб шрифтов интерфейса и текстов песен 85–130%, шаг 5%, живое превью и выбор шрифта с его начертанием. Настройки сохраняются в профиле.
- Постоянная кнопка «К альбомам» внутри прокрутки длинного альбома; «Назад», кликабельные альбом и исполнитель в «Сейчас играет». Поиск объединяет альбомы, исполнителей и треки.
- Кнопка Bit-Perfect показывает включение, выключение или повтор после Shared fallback. Перед включением видна подсказка о программной громкости 100%.
- Синхронные тексты используют плавный transform-переход и настоящие Enhanced LRC timestamps; повреждённая разметка остаётся построчной. Учитывается reduced motion.
- Три универсальных профиля экспорта: Android, Hi-Fi / DAP, сменный диск / USB / папка. Шесть режимов визуализации: зеркальные столбики, FFT с peak-hold, осциллограмма, стерео VU, градиентный спектр и выключено; выбор сохраняется. Радио/подкасты и Last.fm скрыты по умолчанию и включаются в настройках.

**Bit-Perfect ACTIVE описывает фактический режим, а не цифровую сертификацию**; аппаратный loopback не выполнен, внутренний PCM — float32, сохранность PCM32 не гарантируется. Нет ASIO backend, DSD/DoP или новых декодеров. Базовая версия в манифестах — 0.2.0, release tag — v0.2.0-beta.2; bundle identifier сохранён.

Пакеты пока не подписаны/не нотарифицированы. Полный тест-план для Zw3LYY и границы приёмки — [BETA2_CHECKLIST.md](BETA2_CHECKLIST.md). Этот текст предназначен для **черновика prerelease**; размер и совместимость принимаются по результатам CI и Windows 11.

## English

**Lumen Audio is a Rust audiophile music player** with an inspectable Signal Path, WASAPI Exclusive / CoreAudio and ReplayGain. beta.2 fixes Shared output format selection (including explicit 24-bit PCM), adds readable WASAPI errors, independent font scales, sticky album navigation, grouped search, accurate Enhanced LRC and six saved visualizer modes. Generic portable profiles replace personal device presets. Radio/podcasts and Last.fm are hidden by default and can be enabled in Settings. Windows hardware acceptance remains required, especially for 24/48 and 24/96 playback.

Windows **Portable Lite** uses system **Evergreen WebView2 x64**. Verify the ZIP against `SHA256SUMS.txt`, extract the entire folder and run `Lumen-Audio-Portable.exe`. Keep `portable.flag` and `data/` beside the executable. Install the official runtime first if it is missing; Lite does not install it automatically. CI rejects Lite archives over **80 MiB**. Actual size and compatibility require the successful CI artifacts and tester acceptance.

**Portable Full** with a fixed runtime and Windows NSIS/MSI installers are optional, separately uploaded outputs of a manual `full_bundle=true` run. Preserve your own data/ on upgrades and never share credentials. The bit-perfect indicator is not hardware loopback certification. Windows packages are unsigned and macOS packages are not notarized.
