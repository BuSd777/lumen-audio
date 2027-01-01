# Lumen Audio 0.1.0 — сборка Windows

Проверено 1 января 2027, macOS arm64 и Windows Server 2022 x64, Rust 1.100.0. Windows EXE/MSI успешно собраны в GitHub Actions.

- Свежий `native-window.png` просмотрен; пиксели совпадают со снимком в `docs/screenshots/`. UI и аудиодвижок сохранены.
- 15 Rust/DSP/SQLite-тестов прошли; проверены все targets и doctests, `cargo fmt --all -- --check`, Clippy с `-D warnings` и синтаксис всех JS.
- Живые CoreAudio `audio_probe` и `transport_probe`: **0 underruns**, 1 stream для шести форматов, 2 открытия только при явной смене output в transport probe.
- Rust-ядро проверено для MSVC; новый DWM-модуль отдельно прошёл Windows typecheck/Clippy без линковки.
- `.runtime/`, target, tooling и временные артефакты исключены из Git. Workflow проверен `actionlint v1.7.12`.
- Windows: Acrylic → Mica → CSS Glass, запрос `DWMWCP_ROUND` для обоих окон, системные кнопки главного окна сохранены.

Приватный репозиторий: `BuSd777/lumen-audio`. [Windows Actions №53109076468](https://github.com/BuSd777/lumen-audio/actions/runs/53109076468) собрал коммит `d70d621` с `target=windows` за 12 минут 10 секунд. В артефактах доступны оба установщика:

| Артефакт | Содержимое |
| --- | --- |
| `Lumen-Audio-windows-x64-exe` | NSIS `.exe` для Windows 11 x64 |
| `Lumen-Audio-windows-x64-msi` | Альтернативный `.msi` |

EXE скачан и распакован в `dist-windows/Lumen Audio_0.1.0_x64-setup.exe` (5 135 164 байта). Рядом сохранён `SHA256SUMS.txt`; оба файла исключены из Git. SHA-256 установщика:

```text
ae1ff65191040e7631690db3f5a1e8bf4831ed7b66d3306f74723721a93e7235
```

Workflow по умолчанию собирает только Windows x64. macOS arm64 `.dmg` добавляется при ручном выборе `target=all`. Версии Rust/Tauri CLI зафиксированы; зависимости — `--locked`, наличие каждого установщика проверяется отдельно.

Форматирование, все workspace targets, doctests, Clippy с `-D warnings`, сборка NSIS/WiX и выгрузка обоих установщиков прошли на Windows. Проверен PE-заголовок скачанного EXE; цифровая подпись отсутствует. На Windows 11 остаётся проверить установку, Acrylic/скругления, WASAPI и медиаклавиши. Единственное известное предупреждение локальных Rust-проверок — upstream future-incompatibility `block v0.1.6`.

[Команды сборки и получения пакетов](README.md#windows-для-друга) · [Подробная валидация](docs/VALIDATION.md)
