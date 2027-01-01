# Аудиоспецификация и границы clean-room

Источник требований — локальный `~/Dev/musicbee-research/MUSICBEE_AUDIT.md`, прочитан 31.12.2026. Каталоги vendor/decompiled не открывались и не копировались. Новый код реализует публичные аудиопринципы независимо.

## Целевые параметры

10 полос: 31.25, 62.5, 125, 250, 500, 1000, 2000, 4000, 8000, 16000 Hz; ширина 1 octave.

15 полос: 31.25, 49.2, 77.5, 122, 192.3, 302.9, 477, 751.3, 1183.3, 1863.7, 2935.3, 4623.1, 7281.4, 11468.3, 18062.5 Hz; ширина 0.79 octave. Коэффициенты — независимый RBJ peaking biquad через открытый biquad, не восстановленный bass_fx.

ReplayGain: Off/Track/Album; `10^(dB/20)`, отсутствующий выбранный тег означает 0 dB без подмены Track/Album. Предусилитель задаётся отдельно; peak protection ограничивает gain при известном peak. Регулировки DSP сглаживаются.

Float32 stereo внутри; один output stream, lock-free SPSC PCM ring и предварительное чтение следующего трека. Shared CoreAudio/WASAPI и опциональные WASAPI Exclusive / Integer-Hog CoreAudio с Shared fallback. ASIO не реализован. Никакого переоткрытия устройства на обычных границах треков. При разных частотах — rubato sinc, с учётом задержки и точного числа выходных кадров. Счётчики underrun и открытий stream относятся к аудиодвижку; аппаратная end-to-end задержка не измерена. В аудите MusicBee WASAPI exclusive запрашивает 0.5/0.3/0.2 s и period 0.05/0.02/0.01 s; эти цифры не являются целевыми настройками Lumen.

## Необязательный импорт

`.sde`: обычный INI, `[Equalizer]`, Bands, LeftPreamp/RightPreamp, Left1/Right1…; импорт в общий для двух каналов EQ усредняет левую и правую полосу. `.ini` MusicBee — XML `<ApplicationSettings>`, распознаются только известные поля ручного EQ; ReplayGain-настройки XML не переносятся. Только явно выбранный файл, read-only; экспортированные M3U/M3U8/PLS для очередей.

`.mbl` — собственный бинарный формат, не SQLite: `(count << 8) | 1`, record markers, .NET 7-bit UTF-8 строки, пары tag-id/value до 255 и trailer. Карта аудита неполная; безопасный импорт `.mbl` отклоняется с предложением экспортировать M3U, без догадок и записи в оригинал.

## Окружение первого батча

macOS 27.3 arm64, Rust/Cargo 1.100.0; x86_64-pc-windows-msvc установлен. Tauri CLI исходно отсутствует. Xcode отсутствует, Apple Command Line Tools/clang доступны. На диске исходно ~56 GiB. `[profile.dev] debug=0, incremental=false` заданы до первой компиляции.

## Волна 1 — переходы и output policy

Полный статус ветки — в [матрице паритета](../MUSICBEE_PARITY.md), результаты — в [PARITY_VALIDATION.md](PARITY_VALIDATION.md).

Crossfade 0–12 s использует ограниченные output-rate tail/head. При 0 source/SRC timeline не меняется; линейные endpoints дают outgoing 1→0, incoming 0→1. RG каждого источника применяется до суммы, EQ/volume/balance/limiter после неё. Все альбомные исключения MusicBee не воспроизводятся.

Shared ring имеет запас около 4 s на начальной частоте, минимум 65 536 frames; Crossfade может увеличить его до fade+2 s. Prebuffer — минимум 250 ms либо короткий остаток. В dev оптимизированы rubato и player-audio. `underruns` включает нехватку ring и CPAL Xrun/processor overload; счётчик сессии не сбрасывается для успешного отчёта.

WASAPI Exclusive: COM MTA и AudioClient/RenderClient на отдельном потоке, negotiation float32/PCM32/PCM16 до передачи render callback. Integer/Hog CoreAudio: UID→device, проверка packed signed stereo 16/32-bit physical format/rate, RAII restoration. Negotiation/construction/start failure один раз повторяется через Shared с output_notice. Отключение устройства во время работы показывается как ошибка; аппаратный overload считается и не вызывает бесконечного restart loop.

Direct PCM разрешён только при Exclusive и Crossfade 0. Он обходит весь DSP, включая громкость, только при совпадении текущей source rate с negotiated output; иначе работает SRC/DSP. Float32 внутри не позволяет обещать произвольный PCM32 bit-perfect; digital loopback не измерялся. В mixed-rate queue аппаратная частота фиксирована до явной перестройки output.

AutoEQ / Equalizer APO import допускает PK/LSC/LSQ/HSC/HSQ с Fc/Gain/Q и Preamp. Shelf — независимые RBJ-фильтры. Измеренного профиля realme Buds Air 8 Pro в проекте нет: подписанный neutral profile не является коррекцией этой модели.
