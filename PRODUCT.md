# Lumen Audio

<!-- impeccable:product-schema 1 -->

## Platform
web

## Stack
Rust workspace, Tauri v2, статические HTML/CSS/ES-модули и Canvas; без frontend-сборщика и node_modules.

## Users
Слушатели локальных музыкальных коллекций на macOS Apple Silicon и Windows 11 x64.

## Product Purpose
Самостоятельный локальный музыкальный плеер: медиатека, поиск, очередь, Now Playing, эквалайзер, Mini-Player.

## Capabilities and Constraints
Float32 DSP, Symphonia/Opus, CPAL/CoreAudio/WASAPI shared, ReplayGain, biquad EQ, rubato SRC, rustfft, SQLite. Независимая реализация на открытых библиотеках; сторонние бинарники, код и ресурсы MusicBee не распространяются.

## Brand Commitments
Визуальное направление — Apple Liquid Glass: обложка и её цвета, стеклянный sidebar и плавающий dock, крупная обложка Now Playing, FFT, Light/Dark/Clear, отдельная капсула Mini-Player.

## Evidence on Hand
Результаты Rust/DSP/SQLite-тестов, нативного smoke-теста на macOS и Windows-сборки опубликованы в docs/VALIDATION.md. Для проверки используются собственные синусоидальные/импульсные сигналы; демонстрационные обложки созданы в этом репозитории и явно обозначены.

## Product Principles
Точный непрерывный аудиопоток; честные статусы возможностей; компактный статический frontend; управление с клавиатуры; читаемость поверх обложек.
