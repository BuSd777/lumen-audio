# Lumen Audio 0.1.0 — статус релиза

Проверено 1 января 2027: macOS arm64 и Windows Server 2022 x64, Rust 1.100.0. Готовые Windows EXE/MSI и контрольные суммы доступны в [GitHub Release v0.1.0](https://github.com/BuSd777/lumen-audio/releases/tag/v0.1.0).

- Снимки macOS доступны в `docs/screenshots/`; UI и аудиодвижок соответствуют проверенной сборке.
- 15 Rust/DSP/SQLite-тестов прошли; проверены все targets и doctests, `cargo fmt --all -- --check`, Clippy с `-D warnings` и синтаксис всех JS.
- Живые CoreAudio `audio_probe` и `transport_probe`: **0 underruns**, 1 stream для шести форматов, 2 открытия только при явной смене output в transport probe.
- Rust-ядро проверено для MSVC; новый DWM-модуль отдельно прошёл Windows typecheck/Clippy без линковки.
- Runtime-данные, target, tooling и временные артефакты исключены из Git. Workflow проверен `actionlint v1.7.12` при подготовке Windows-сборки.
- Windows: Acrylic → Mica → CSS Glass, запрос `DWMWCP_ROUND` для обоих окон, системные кнопки главного окна сохранены.

[Windows Actions №53109076468](https://github.com/BuSd777/lumen-audio/actions/runs/53109076468) собрал коммит `d70d621` с `target=windows` за 12 минут 10 секунд. После него менялась только документация; исходники приложения в теге релиза совпадают с CI-сборкой.

| Файл релиза | Содержимое |
| --- | --- |
| `Lumen-Audio_0.1.0_x64-setup.exe` | NSIS-установщик для Windows 11 x64, 5 135 164 байта |
| `Lumen-Audio_0.1.0_x64_en-US.msi` | Альтернативный MSI-установщик, 7 151 616 байт |
| `SHA256SUMS.txt` | SHA-256 обоих установщиков |

Достаточно установить один Windows-пакет. Требуется Microsoft Edge WebView2 Runtime. Проверены PE/NSIS-заголовок EXE и x64-метаданные MSI; SHA-256 рассчитаны из файлов, скачанных из указанного Actions-прогона:

```text
ae1ff65191040e7631690db3f5a1e8bf4831ed7b66d3306f74723721a93e7235  Lumen-Audio_0.1.0_x64-setup.exe
96460e2febd2129d04c88afdc97d3de87eb02f3b768406e2c8246a0973583ef1  Lumen-Audio_0.1.0_x64_en-US.msi
```

**Цифровая подпись издателя отсутствует.** Windows SmartScreen может показать предупреждение о неизвестном приложении. Перед запуском проверьте источник загрузки и контрольную сумму.

Workflow по умолчанию собирает Windows x64. macOS arm64 `.dmg` создаётся при ручном выборе `target=all`, но в v0.1.0 не включён; для macOS Apple Silicon доступна сборка из исходников. Версии Rust/Tauri CLI зафиксированы; зависимости — `--locked`, наличие каждого установщика проверяется отдельно.

Форматирование, все workspace targets, doctests, Clippy с `-D warnings`, сборка NSIS/WiX и выгрузка обоих установщиков прошли на Windows. На Windows 11 остаётся проверить установку, Acrylic/скругления, WASAPI и медиаклавиши. Единственное известное предупреждение локальных Rust-проверок — upstream future-incompatibility `block v0.1.6`.

[Windows 11 x64](README.md#windows-11-x64) · [macOS Apple Silicon](README.md#macos-apple-silicon) · [Подробная валидация](docs/VALIDATION.md)
