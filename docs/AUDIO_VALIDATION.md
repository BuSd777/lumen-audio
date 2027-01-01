# Проверка Волны 2

1 января 2027, macOS arm64. Ветка feat/musicbee-parity, база 92ea765.

- cargo fmt --check, cargo clippy --all-targets -- -D warnings: успешно.
- cargo test: 52 теста успешно, включая реальные FSEvents; TMPDIR внутри .runtime/tmp. Sandbox без доступа к FSEvents отклонял watcher, этот результат не выдаётся за ошибку сервиса.
- MSVC check и Clippy всего workspace/all-targets: успешно с --no-default-features и RC_x86_64_pc_windows_msvc=/opt/homebrew/opt/llvm/bin/llvm-rc. Обычный cross-check с bundled SQLite требует Windows C SDK. Полная линковка и аппаратный Windows-прогон здесь не выполнены.
- node --test scripts/audio_ui.test.mjs: 2/2.
- CoreAudio: 44100 → 48000 → 96000 → 48000 Hz; три локальных выхода; финальный Hog F32. Во всех наблюдениях error=None, underruns=0. [Протокол](audio-wave2-coreaudio.txt).
- Native GUI smoke: 21/21, NSGlassEffectView, CUE через один stream, underruns=0; AutoEQ, EBU/RG preview/write/undo, FLAC converter и минимальное окно. [JSON](audio-wave2-smoke-report.json). [Снимки](screenshots/audio-wave2/).

Перед приёмкой устранены некорректные сравнения canonical /var и /private/var в двух тестах. Задержанное уведомление CoreAudio об изменении частоты могло останавливать новый CPAL stream: собственная смена nominal rate теперь завершается до установки его invalidation listener. Уведомления старого поколения по-прежнему не могут остановить следующий stream.

GUI harness ограничен 75 секундами с terminate/kill, внутренний watchdog — 65 секунд; CLI probe имеет внешний timeout 60 секунд. Использованы только тихие оригинальные тестовые сигналы. Аппаратная Windows-приёмка и digital bit-perfect не заявляются.
