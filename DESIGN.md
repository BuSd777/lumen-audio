---
name: Lumen Audio
description: Apple Liquid Glass для локальной музыкальной коллекции
colors:
  base: "rgba(16,26,34,.90)"
  glass: "rgba(35,49,57,.48)"
  glass-strong: "rgba(25,39,48,.98)"
  glass-hover: "rgba(219,241,241,.10)"
  text: "#f0f5f4"
  muted: "#b7c8ce"
  subtle: "#98adb6"
  line: "rgba(216,240,244,.15)"
  shine: "rgba(255,255,255,.30)"
  accent: "#bee6df"
  accent-ink: "#173c3c"
  selected: "rgba(195,232,227,.17)"
  light-base: "rgba(225,237,237,.90)"
  light-glass: "rgba(255,255,255,.46)"
  light-glass-strong: "rgba(239,246,245,.98)"
  light-text: "#183439"
  light-muted: "#425e65"
  light-subtle: "#516e75"
  light-accent: "#245c5b"
  light-accent-ink: "#f3fffa"
  clear-base: "rgba(12,25,33,.84)"
  clear-glass: "rgba(28,47,57,.27)"
  clear-glass-strong: "rgba(26,42,51,.97)"
typography:
  display:
    fontFamily: "-apple-system, BlinkMacSystemFont, 'Segoe UI', sans-serif"
    fontSize: "clamp(27px, 3.3vw, 44px)"
    fontWeight: 650
    lineHeight: 1.12
    letterSpacing: "-.035em"
  headline:
    fontFamily: "-apple-system, BlinkMacSystemFont, 'Segoe UI', sans-serif"
    fontSize: "33px"
    fontWeight: 650
    lineHeight: 1.15
    letterSpacing: "-.035em"
  title:
    fontFamily: "-apple-system, BlinkMacSystemFont, 'Segoe UI', sans-serif"
    fontSize: "24px"
    fontWeight: 620
    letterSpacing: "-.025em"
  body:
    fontFamily: "-apple-system, BlinkMacSystemFont, 'Segoe UI', sans-serif"
    fontSize: "14px"
    letterSpacing: "-.015em"
  label:
    fontFamily: "-apple-system, BlinkMacSystemFont, 'Segoe UI', sans-serif"
    fontSize: "12px"
    letterSpacing: "-.015em"
rounded:
  input: "10px"
  cover: "13px"
  now-cover: "19px"
  surface: "24px"
  dock: "28px"
  pill: "30px"
spacing:
  tight: "6px"
  small: "12px"
  medium: "16px"
  large: "24px"
components:
  button-primary:
    backgroundColor: "{colors.accent}"
    textColor: "{colors.accent-ink}"
    rounded: "{rounded.pill}"
    padding: "11px 17px"
  button-secondary:
    backgroundColor: "{colors.glass-hover}"
    textColor: "{colors.text}"
    rounded: "{rounded.pill}"
    padding: "11px 17px"
  input:
    backgroundColor: "{colors.glass-hover}"
    textColor: "{colors.text}"
    rounded: "{rounded.input}"
    padding: "10px 12px"
  navigation:
    textColor: "{colors.muted}"
    rounded: "{rounded.cover}"
    padding: "12px 14px"
  dock:
    backgroundColor: "{colors.glass}"
    textColor: "{colors.text}"
    rounded: "{rounded.dock}"
    padding: "14px 19px"
  mini:
    backgroundColor: "{colors.glass}"
    textColor: "{colors.text}"
    rounded: "25px"
    padding: "14px 15px"
---

# Design System: Lumen Audio

## Overview

**Creative North Star: "Apple Liquid Glass"**

Обложка задаёт цвет комнаты, а прозрачные поверхности собирают управление в несколько устойчивых слоёв. Материал окна создаётся нативным backdrop, локальное стекло — размытием, насыщенностью, верхним бликом и мягкой тенью. Интерфейс рассчитан на вечернее прослушивание за компьютером: Dark Glass открывается первым, Light Glass и Clear доступны постоянно.

Музыкальное содержимое ведёт композицию. Системная типографика, узнаваемые SVG-кнопки и постоянный transport делают работу привычной; амбиент меняет настроение, сохраняя места действий. Плотные панели настроек используют более непрозрачное стекло ради читаемости.

**Key Characteristics:**

- Цвет обложки проходит через размытый амбиент за стеклом.
- Плавающий transport остаётся доступным во всех основных состояниях.
- Три темы меняют материал и контраст, сохраняя геометрию.
- Квадратные обложки и крупный Now Playing дают коллекции основной визуальный вес.

## Colors

Холодное дымчатое стекло удерживает светлый текст и мятный управляющий акцент; медный и лазурный амбиент приходит из обложки. Источник токенов — `frontend/styles/app.css`; frontmatter фиксирует фактические значения.

### Primary

- **Мятный свет** (`accent`) — основное действие, focus, активные диапазоны и спектр.
- **Глубокая хвоя** (`accent-ink`) — текст и значки поверх акцентной заливки.

### Neutral

- **Ночное стекло** (`base`, `glass`, `glass-strong`) — общий фон, плавающие поверхности и плотные рабочие панели.
- **Ледяной текст** (`text`, `muted`, `subtle`) — заголовки, метаданные и вспомогательные подписи.
- **Оптический край** (`line`, `shine`) — разделение и верхний/левый отражённый свет.
- **Молочное стекло** (`light-*`) — светлая тема с тёмным хвойным текстом.
- **Прозрачное ночное стекло** (`clear-*`) — более лёгкие поверхности при сохранённой плотности EQ/очереди. Остальные значения Clear наследует из тёмной темы.

**The Cover Color Rule.** Цветной амбиент берётся из текущей обложки; текст и управляющий акцент определяются выбранной темой.

**The Reading Layer Rule.** Панель EQ, очередь и сообщения используют glass-strong; текст предыдущего рабочего экрана скрывается под EQ.

## Typography

**Display / Body / Label Fonts:** системный стек из frontmatter: SF на macOS и Segoe UI на Windows. Он сохраняет привычные формы desktop-контролов; внешние шрифты не загружаются. Числа времени, уровней и частот используют tabular numerals.

### Hierarchy

- **Display** — название текущего трека с переносом и balance; при высоте окна до 720 px уменьшается до 29 px.
- **Headline** — заголовок раздела библиотеки; отдельный пустой экран использует 30 px.
- **Title** — панели, настройки и заголовки второго уровня.
- **Body** — основное управление и текст песни; lyrics имеет line-height 1.8.
- **Label** — навигация и метаданные. Числа EQ и времени используют 9–11 px рядом с более крупными интерактивными областями.

**The Stable Type Rule.** Размер и вес объясняют иерархию, а перенос и ellipsis удерживают длинные названия внутри доступной ширины.

## Layout

Основное окно стартует с 1240×820 и имеет минимум 860×640. Шапка высотой 78 px оставляет место нативным macOS traffic lights. Sidebar шириной 202 px закреплён слева; рабочая область отступает на 250 px, нижний transport резервирует собственную полосу. Sidebar и рабочая область прокручиваются независимо.

Сетка использует `repeat(auto-fill, minmax(180px, 1fr))` с интервалами 24×22 px. При ширине до 1080 px она становится трёхколоночной с минимумом 145 px, sidebar сужается до 179 px. Now Playing использует две колонки, при ширине до 940 px — равные гибкие колонки. При высоте до 720 px сокращаются обложка, спектр и вертикальные интервалы; EQ остаётся прокручиваемым.

Mini-Player — отдельное окно 460×112 с капсулой высотой 98 px и внешним отступом 7 px. Повторяемые интервалы сведены в spacing frontmatter; фактические исключения остаются в CSS конкретного компонента.

## Elevation & Depth

Нативный слой использует NSGlassEffectView на macOS 26+ с NSVisualEffectView fallback; Windows-код выбирает Mica и затем Acrylic. Эти платформенные материалы дополняются локальным `blur(34px) saturate(180%)` и мягким внутренним бликом. Windows-вариант ещё требует визуальной проверки.

### Shadow Vocabulary

- **Плавающее стекло:** `0 20px 58px rgba(3,11,18,.32)` плюс `inset 0 1px 0 var(--shine)` и `inset 1px 0 0 rgba(255,255,255,.07)`; в Light внешняя тень использует `rgba(35,66,75,.13)`.
- **Обложка:** `0 11px 22px rgba(2,13,20,.18)`; hover поднимает её на 4 px и расширяет тень.
- **Now Playing:** `0 27px 55px rgba(0,0,0,.34), 0 15px 85px rgba(var(--ambient-rgb),.25)`. Цветное свечение сопровождает обычную направленную тень.
- **EQ:** `0 24px 85px rgba(0,0,0,.35), inset 0 1px 0 var(--shine)`; панель скрывает текст рабочей области.

**The Slow Light Rule.** Амбиент дрейфует за 24/28 s, цвет обложки переходит за 2.4 s; элементы управления отвечают за 0.2–0.4 s с cubic-bezier(.16,1,.3,1). Reduced motion отключает transitions/animations; FFT отображает текущие данные без CSS-анимации.

## Shapes

Небольшие поля имеют мягкие углы, обложки сохраняют квадрат, крупные панели получают более широкий радиус. Пилюли используются для действий и переключателей. Контуры стекла рисуются бликом, разделители — line; изображения всегда обрезаются через object-fit cover. Иконки — авторские SVG одной толщины; системные traffic lights остаются нативными.

## Components

- **Buttons.** Primary — мятная пилюля с тёмным текстом; secondary — полупрозрачная. Padding и формы заданы в frontmatter. Hover усиливает заливку secondary, active уменьшает масштаб, disabled имеет opacity .4. Все доступны с клавиатуры.
- **Icon buttons.** Круг 36 px с muted SVG; hover добавляет стеклянный тон, active уменьшает масштаб до .92, выбранное действие получает accent/selected.
- **Inputs.** Поиск — пилюля в шапке; обычные поля имеют line border и input radius. Placeholder использует subtle, caret — accent. Focus получает акцентный контур; ошибки показываются отдельным toast с текстом восстановления.
- **Navigation.** Иконка и подпись в одной строке; выбранный пункт заполнен selected целиком. В небольшом окне длинная подпись переносится внутри пункта; sidebar прокручивается.
- **Chips and segments.** Компактные форматы описывают источник звука; segmented control переключает альбомы/треки и 10/15 полос. Выбранный сегмент поднят мягким внутренним бликом.
- **Album cards.** Квадратная обложка, название и метаданные без дополнительной внешней карточки. Hover приближает изображение и показывает play; keyboard focus также раскрывает play.
- **Floating dock.** Обложка/трек, transport/progress и volume/панели образуют три устойчивые зоны. Play — заполненный круг. Время не меняет ширину при обновлении.
- **Equalizer.** Плотное стекло, Canvas АЧХ, 10/15 вертикальных ползунков, отдельные frequency/Q и настройки RG/output. Скрытая рабочая область становится inert; Escape закрывает панель.
- **Mini capsule.** Квадратная обложка слева, название и progress в центре, transport справа. Заголовок восстанавливает полное окно; название использует ellipsis.
- **Feedback.** Пустая библиотека предлагает добавить папку либо создать явно обозначенные тестовые сигналы. Loading снижает opacity; toast с ошибкой содержит сообщение и имеет отдельный контур.

Общий focus — `2px solid var(--accent)` с offset 4 px. Сайдкар содержит самостоятельные примеры десяти существующих примитивов/компонентов; это документационные preview, а production-код остаётся источником поведения.

## Do's and Don'ts

### Do:

- **Do** сохранять тему источником контраста, а обложку — источником амбиента.
- **Do** оставлять transport доступным и резервировать место под него.
- **Do** использовать glass-strong для плотного текста и внутренних настроек.
- **Do** проверять длинные названия, 860×640, три темы и reduced motion при изменении компонентов.

### Don't:

- **Don't** размещать текст двух рабочих экранов в одной оптической плоскости.
- **Don't** подменять SVG-иконки Unicode-глифами или emoji.
- **Don't** загружать внешние шрифты ради смены системного desktop-характера.
- **Don't** выдавать демонстрационные тестовые сигналы за музыкальную коллекцию пользователя.
