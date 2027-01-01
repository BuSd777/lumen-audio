# Lumen Audio

<!-- impeccable:product-schema 1 -->

## Platform
web

## Stack
Rust workspace, Tauri v2, статические HTML/CSS/ES-модули и Canvas; без frontend-сборщика и node_modules.

## Users
Владелец Mac M1 Pro и друг на Windows, слушающие локальную музыкальную коллекцию.

## Product Purpose
Самостоятельный локальный музыкальный плеер: медиатека, поиск, очередь, Now Playing, эквалайзер, Mini-Player.

## Capabilities and Constraints
Float32 DSP, Symphonia/Opus, CPAL/CoreAudio/WASAPI, ReplayGain, biquad EQ, rubato SRC, rustfft, SQLite. Clean-room: чужие бинарники, код и ресурсы MusicBee не используются. Все изменения ограничены новым репозиторием.

## Brand Commitments
Пользователь задал Apple Liquid Glass: обложка и её цвета, стеклянный sidebar и плавающий dock, крупная обложка Now Playing, FFT, Light/Dark/Clear, отдельная капсула Mini-Player. Название Lumen Audio выбрано из предложенного пользователем направления LumenAudio.

## Evidence on Hand
Локальный MUSICBEE_AUDIT.md прочитан как описание поведения. Пользовательская музыка не предоставлена. Для проверки используются собственные синусоидальные/импульсные сигналы; демонстрационные обложки созданы в этом репозитории и явно обозначены.

## Product Principles
Точный непрерывный аудиопоток; честные статусы возможностей; компактный статический frontend; управление с клавиатуры; читаемость поверх обложек.
