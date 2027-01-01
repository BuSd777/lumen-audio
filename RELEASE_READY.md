# Lumen Audio 0.1.0 — готовность к сборке

Проверено 1 января 2027, macOS arm64, Rust 1.100.0. Исходники готовы к запуску Windows CI.

- Свежий `native-window.png` просмотрен; пиксели совпадают со снимком в `docs/screenshots/`. UI и аудиодвижок сохранены.
- 15 Rust/DSP/SQLite-тестов прошли; проверены все targets и doctests, `cargo fmt --all -- --check`, Clippy с `-D warnings` и синтаксис всех JS.
- Живые CoreAudio `audio_probe` и `transport_probe`: **0 underruns**, 1 stream для шести форматов, 2 открытия только при явной смене output в transport probe.
- Rust-ядро проверено для MSVC; новый DWM-модуль отдельно прошёл Windows typecheck/Clippy без линковки.
- `.runtime/`, target, tooling и временные артефакты исключены из Git. Workflow проверен `actionlint v1.7.12`.
- Windows: Acrylic → Mica → CSS Glass, запрос `DWMWCP_ROUND` для обоих окон, системные кнопки главного окна сохранены.

После публикации репозитория: **Actions → Test and build Lumen Audio → Run workflow**. Скачать и распаковать один Windows-артефакт:

| Артефакт | Содержимое |
| --- | --- |
| `Lumen-Audio-windows-x64-exe` | NSIS `.exe` для Windows 11 x64 |
| `Lumen-Audio-windows-x64-msi` | Альтернативный `.msi` |

Workflow по умолчанию собирает только Windows x64. macOS arm64 `.dmg` добавляется при ручном выборе `target=all`. Версии Rust/Tauri CLI зафиксированы; зависимости — `--locked`, наличие каждого установщика проверяется отдельно.

Полная Windows-сборка и запуск workflow ещё не выполнялись; на Windows 11 остаётся проверить установку, Acrylic/скругления, WASAPI и медиаклавиши. Пакеты без подписи. Единственное известное предупреждение локальных Rust-проверок — upstream future-incompatibility `block v0.1.6`.

[Команды сборки и получения пакетов](README.md#windows-для-друга) · [Подробная валидация](docs/VALIDATION.md)
