# Lumen Audio v0.2.0-beta.2 · Audiophile music player

**Аудиофильский плеер / Audiophile music player для Windows и macOS на Rust.** Прозрачный Signal Path, WASAPI Exclusive / CoreAudio, Direct PCM, DSP / AutoEQ и ReplayGain — с отображением фактического режима вывода.

## Что меняется после beta.1

- **Windows Portable Lite:** системный Microsoft Evergreen WebView2 x64 вместо включённого fixed runtime. CI ограничивает ZIP **80 MiB (83 886 080 байт)**; фактический размер подтверждается артефактом успешной сборки. ZIP beta.1 весил 448,4 МБ, из которых 97,4% занимал fixed WebView2.
- Имя архива — `Lumen-Audio-0.2.0-beta.2-windows-x64-portable-lite.zip`. Скачайте также `SHA256SUMS.txt` из того же релиза, сверьте SHA-256 и распакуйте **всю папку**. Запустите `Lumen-Audio-Portable.exe`; `portable.flag` и `data/` должны остаться рядом.
- Если Evergreen отсутствует, установите официальный Microsoft WebView2 Runtime x64 и повторите запуск. Lite не включает и не устанавливает runtime автоматически. Для офлайн-систем предусмотрен **Portable Full** с fixed WebView2: отдельный ручной CI `full_bundle=true` также готовит NSIS/MSI. Full не добавляется в этот черновик автоматически.
- Сохраните свою `data/` при обновлении, распаковывая новую версию отдельно. Не делитесь профилем с ключами подключений. Для Full обновляйте весь пакет вместе с WebView2/.
- Audiophile-позиционирование явно отражено в README EN/RU, описаниях приложения и подписи в настройках аудио по просьбе Zw3LYY (Windows 11).
- Новый облачный CI использует Rust cache, проверяет SHA-256 до upload и после download, отдельно проверяет размер/состав Lite. Windows Lite и macOS arm64 .app.zip/.dmg входят в стандартный черновик; Full — опция ручного прогона.

Аудиодвижок в beta.2 не изменён. **Bit-Perfect ACTIVE описывает фактический режим, а не цифровую сертификацию**; аппаратный loopback не выполнен, внутренний PCM — float32, сохранность PCM32 не гарантируется. Нет ASIO backend, DSD/DoP или новой поддержки аудиоформатов. Базовая версия в манифестах — 0.2.0, release tag — v0.2.0-beta.2; bundle identifier сохранён.

Пакеты пока не подписаны/не нотарифицированы. Полный тест-план для Zw3LYY и границы приёмки — [BETA2_CHECKLIST.md](BETA2_CHECKLIST.md). Этот текст предназначен для **черновика prerelease**; размер и совместимость принимаются по результатам CI и Windows 11.

## English

**Lumen Audio is a Rust audiophile music player** with an inspectable Signal Path, WASAPI Exclusive / CoreAudio and ReplayGain. beta.2 changes packaging and product copy; the audio engine is unchanged.

Windows **Portable Lite** uses system **Evergreen WebView2 x64**. Verify the ZIP against `SHA256SUMS.txt`, extract the entire folder and run `Lumen-Audio-Portable.exe`. Keep `portable.flag` and `data/` beside the executable. Install the official runtime first if it is missing; Lite does not install it automatically. CI rejects Lite archives over **80 MiB**. Actual size and compatibility require the successful CI artifacts and tester acceptance.

**Portable Full** with a fixed runtime and Windows NSIS/MSI installers are optional, separately uploaded outputs of a manual `full_bundle=true` run. Preserve your own data/ on upgrades and never share credentials. The bit-perfect indicator is not hardware loopback certification. Windows packages are unsigned and macOS packages are not notarized.
