# Lumen Audio 0.1.0 — статус релиза

Проверено 1 января 2027: macOS arm64 и Windows Server 2022 x64, Rust 1.100.0. Готовые Windows EXE/MSI, macOS DMG и контрольные суммы доступны в [GitHub Release v0.1.0](https://github.com/BuSd777/lumen-audio/releases/tag/v0.1.0).

- Снимки macOS доступны в `docs/screenshots/`; UI и аудиодвижок соответствуют проверенной сборке.
- 15 Rust/DSP/SQLite-тестов прошли; проверены все targets и doctests, `cargo fmt --all -- --check`, Clippy с `-D warnings` и синтаксис всех JS.
- Живые CoreAudio `audio_probe` и `transport_probe`: **0 underruns**, 1 stream для шести форматов, 2 открытия только при явной смене output в transport probe.
- Rust-ядро проверено для MSVC; новый DWM-модуль отдельно прошёл Windows typecheck/Clippy без линковки.
- Runtime-данные, target, tooling и временные артефакты исключены из Git. Workflow проверен `actionlint v1.7.12` при подготовке Windows-сборки.
- Windows: Acrylic → Mica → CSS Glass, запрос `DWMWCP_ROUND` для обоих окон, системные кнопки главного окна сохранены.

[Windows Actions №53109076468](https://github.com/BuSd777/lumen-audio/actions/runs/53109076468) собрал коммит `d70d621` с `target=windows` за 12 минут 10 секунд. После него менялась только документация; исходники приложения в теге релиза совпадают с CI-сборкой.

macOS DMG собран в [Actions №53115178578](https://github.com/BuSd777/lumen-audio/actions/runs/53115178578) с `target=all`, коммит `276fef9` (тег `v0.1.0`). Джоба `macos-arm64` прошла форматирование, тесты, doctests, Clippy и сборку DMG за 8 минут 15 секунд.

| Файл релиза | Содержимое |
| --- | --- |
| `Lumen-Audio_0.1.0_x64-setup.exe` | NSIS-установщик для Windows 11 x64, 5 135 164 байта |
| `Lumen-Audio_0.1.0_x64_en-US.msi` | Альтернативный MSI-установщик, 7 151 616 байт |
| `Lumen-Audio_0.1.0_aarch64.dmg` | Образ для macOS Apple Silicon, 6 149 988 байт |
| `SHA256SUMS.txt` | SHA-256 EXE, MSI и DMG |

Достаточно установить один Windows-пакет. Требуется Microsoft Edge WebView2 Runtime. На macOS откройте DMG и перенесите `Lumen Audio.app` в `Applications`. Проверены PE/NSIS-заголовок EXE и x64-метаданные MSI; `hdiutil verify` подтвердил целостность DMG. SHA-256 пересчитаны по опубликованным Windows-пакетам и DMG из указанного macOS-прогона:

```text
ae1ff65191040e7631690db3f5a1e8bf4831ed7b66d3306f74723721a93e7235  Lumen-Audio_0.1.0_x64-setup.exe
96460e2febd2129d04c88afdc97d3de87eb02f3b768406e2c8246a0973583ef1  Lumen-Audio_0.1.0_x64_en-US.msi
15da2ecbd9483027e5f5d91a0db5cb9cf56cc1727e528fb1e3ff1357658fc86f  Lumen-Audio_0.1.0_aarch64.dmg
```

**Цифровая подпись издателя отсутствует.** Windows SmartScreen может показать предупреждение о неизвестном приложении. macOS DMG не подписан и не нотарифицирован. Перед запуском проверьте источник загрузки и контрольную сумму.

Workflow по умолчанию собирает Windows x64. macOS arm64 `.dmg` создаётся при ручном выборе `target=all` и опубликован в v0.1.0. Версии Rust/Tauri CLI зафиксированы; зависимости — `--locked`, наличие каждого установщика проверяется отдельно.

Форматирование, все workspace targets, doctests и Clippy с `-D warnings` прошли на обеих платформах; сборка NSIS/WiX — на Windows, DMG — на macOS. На Windows 11 остаётся проверить установку, Acrylic/скругления, WASAPI и медиаклавиши. Единственное известное предупреждение локальных Rust-проверок — upstream future-incompatibility `block v0.1.6`.

[Windows 11 x64](README.md#windows-11-x64) · [macOS Apple Silicon](README.md#macos-apple-silicon) · [Подробная валидация](docs/VALIDATION.md)
