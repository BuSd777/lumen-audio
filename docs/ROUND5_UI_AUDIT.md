# Раунд 5: локализация, навигация к альбому и прокрутка

Дата: 3 января 2027 года. Ветка: `feat/beta2-portable-audiophile`. Раунд начат после завершения раунда 4 (`fbe13c6`) и проверки чистого рабочего дерева. Отчёт раунда 4: `docs/ROUND4_UI_AUDIT.md`.

## Реализованные изменения

- Иконка настроек: `settings` в `frontend/js/icons.js`, `viewBox="0 0 24 24"`, общий `stroke-width="2"`, центр `(12,12)`, отверстие радиусом 3. Контур содержит восемь одинаковых зубьев с шагом 45°. Тест проверяет 32 вершины, отражения, вращение и длины сторон.
- Кнопка `#now-back`: «К альбому» / «Back to album». `returnToAlbum()` находит альбом и album artist текущего воспроизводимого трека через `nowAlbumTarget()`, независимо от истории навигации. Для отсутствующих данных/альбома — «К трекам» / «Back to tracks» и переход в список треков. `#now-album-open` использует ту же проверку.
- Полная локализация интерфейса EN/RU: 654 статических сообщения, заголовки, sidebar, библиотека, свойства/теги, настройки, DSP/EQ, очередь, диалоги, контекстное меню, Mini и aria/title. Язык первого запуска — English; только явное `ru` в `lumen-language` выбирает русский.
- Переключатель `#ui-language` в Settings → Appearance → Language применяет выбор сразу, сохраняет его в localStorage и обновляет `html.lang`. Storage event синхронизирует Mini. Смена языка сохраняет черновики и вкладку настроек, не отправляет команды воспроизведения. При недоступном localStorage используется выбор в памяти.
- EN singular/plural и три русские формы для треков, альбомов, файлов, прослушиваний и пропусков, включая 11–14 и 21. Шаблоны переводятся до подстановки пользовательских значений. Названия музыки, пути и текст LRC остаются исходными; перевод диагностик ограничен известными системными сообщениями.
- Нативные файловые диалоги: bridge передаёт необязательный `uiLocale` в 12 picker-команд. Rust helper `ui_text` выбирает только caption/filter; отсутствующая/неизвестная локаль означает EN. Изменения Rust ограничены UI-обвязкой диалогов.

## Прокрутка и обложки

- Ручные scroll-контейнеры используют `scroll-behavior:auto`. Пользовательские wheel-перехватчики и таймеры инерции отсутствуют. Программный RAF-скролл синхронизированного текста раунда 4 сохранён: 440 мс, отмена и перезапуск с текущей позиции, мгновенная установка при reduced-motion.
- Карточки альбомов/исполнителей и строки треков используют `content-visibility:auto` и `contain:layout style paint`. `ResizeObserver` измеряет реальный размер первой карточки и обновляет intrinsic size при изменении размеров, без измерения на каждом scroll. Для треков intrinsic size равен 72 px.
- Убраны тяжёлые эффекты обложек: backdrop-filter, многослойные тени и hover-transform. Оставлена одна лёгкая тень.
- `LibraryGridCache` хранит максимум четыре DOM-сетки, обработчики и scrollTop. При обновлении metadata или языка кэш инвалидируется; удалённые ResizeObserver и passive scroll listeners освобождаются. React в проекте отсутствует.
- `IntersectionObserver` с root margin 240 px загружает обложки по мере приближения к viewport. Используются lazy/async decoding, защита от повторных запросов и переназначения того же src. При смене экрана observer отключается. Существующие thumbnails 640×640 в backend сохранены.

## Изменённые файлы

- Локализация и модели: `frontend/js/i18n.js`, `frontend/js/messages.js`, `frontend/js/system_messages.js`, `frontend/js/library_model.js`, `frontend/js/lyrics_model.js`, `frontend/js/beta2_model.js`.
- Основной UI: `frontend/index.html`, `frontend/mini.html`, `frontend/js/app.js`, `frontend/js/mini.js`, `frontend/js/preferences.js`, `frontend/js/tabs.js`, `frontend/js/icons.js`, `frontend/js/bridge.js`.
- Экраны и диалоги: `frontend/js/audio.js`, `frontend/js/connections.js`, `frontend/js/eq.js`, `frontend/js/files.js`, `frontend/js/lyrics.js`, `frontend/js/online.js`, `frontend/js/parity.js`, `frontend/js/visualizer.js`.
- Прокрутка: `frontend/js/library_grid.js`, `frontend/styles/beta2.css`.
- Нативные picker captions: `src-tauri/src/main.rs`, `src-tauri/src/parity.rs`, `src-tauri/src/audio_tools.rs`, `src-tauri/src/services.rs`, `src-tauri/src/typography.rs`.
- Проверки: `scripts/round5_ui.test.mjs`, `scripts/round5_browser_checks.mjs`, `scripts/beta2_browser_smoke.mjs`, `scripts/round4_ui.test.mjs`, `scripts/polish_ui.test.mjs`, `scripts/zw3lyy_ui.test.mjs`.
- Отчёт: `docs/ROUND5_UI_AUDIT.md`.

## Результаты локальных проверок

- `node --test scripts/*_ui.test.mjs`: 48/48, включая 12 новых проверок раунда 5. Прогон перед очисткой — 526 мс; повтор после правок форматирования Rust — 770 мс, также 48/48.
- ESLint 10.17.0: 29 файлов, 0 ошибок, 0 предупреждений.
- TypeScript 7.1.2: noEmit/allowJs для всего frontend; дополнительно checkJs для i18n, system_messages, library_grid, library_model, beta2_model, lyrics_model и lyrics_scroll. Оба check успешны.
- Vite 8.4.6: production build index + Mini, 35 модулей, успешен.
- `git diff --check`: успешен.
- Chrome 159.0.8154.113 на macOS, headless, Windows UA, fixture IPC: полный прогон 29 сценариев, errors=[]; после последнего изменения aria-label повторена вся матрица раунда 5 и benchmark, errors=[].
- EN/RU × 1920×1080/1280×720: перевод, отсутствие обрезки проверяемых контролов, выравнивание player actions, восемь основных пунктов sidebar, свойства/теги, настройки, очередь, DSP/ASIO, файлы и Mini. При 1920×1080 сетка исполнителей имеет 7 квадратных колонок; при 1280×720 — 4 адаптивные квадратные колонки.
- Sidebar при обеих локалях: clientHeight/scrollHeight 832/832 px и 496/496 px; clientWidth/scrollWidth 174/174 px. Все восемь пунктов внутри панели; видимый scrollbar отсутствует. Удалённые в раунде 4 разделы и блок плейлистов не вернулись.
- Проверен переход к воспроизводимому альбому после открытия Favorites, где history.back привёл бы в другой экран; отсутствие альбома ведёт в All tracks. Picker IPC получает текущую локаль.
- Смена языка сохраняется после reload, обновляет открытый EQ и Mini, сохраняет черновики, не вызывает transport.
- Now Playing в окне и fullscreen: нулевой внешний overflow в обеих локалях и разрешениях, квадратные углы fullscreen, Esc/F11, плавный follow LRC и reduced-motion сохранены. `#now-favorite` и `#queue-open` остаются; `#dock-favorite` и `#now-queue` отсутствуют.
- Выборочно просмотрены снимки библиотеки, Now, fullscreen, настроек и свойств/тегов на обоих размерах и языках.

### Измерение прокрутки

Fixture: 2065 треков, 2025 альбомов, 2013 исполнителей. В каждом view выполнено 14 настоящих wheel events по 280 px.

| View | Первый отклик, полный / повторный прогон | Frame p95 | Максимум кадра | Intrinsic / реальная высота |
| --- | --- | --- | --- | --- |
| Альбомы | 1,3 / 1,5 мс | 16,7 мс | 16,8 мс | 250/250 и 252/252 px |
| Исполнители | 0,9 / 0,9 мс | 16,7–16,8 мс | 16,8 мс | 267/267 px |
| Треки | 0,9 / 0,9 мс | 16,7 мс | 16,8 мс | 72/72 px |

После остановки ввода scrollTop во всех восьми отсчётах с шагом 60 мс оставался 3920 px. Всего четыре cover IPC; возврат в кэшированные сетки и hover не создают новых запросов, DOM и scrollTop повторно используются. Начальная готовность обложек ограничена viewport: 12/2013, 21/2013 и 10/2053 соответственно.

Эти измерения проверяют frontend в Chrome с fixture, а не нативный WebView2 или WASAPI. Rust compile/Clippy/tests и Windows Portable Lite ZIP выполняются только GitHub Actions. Локальный Cargo не запускался.

## Очистка и публикация

Временные зависимости, сборка, профили браузера, снимки и логи находились только в `/tmp/lumen-r5`. Перед коммитом удалены `/tmp/lumen-r5` и его macOS-алиас `/private/tmp/lumen-r5`; проверено отсутствие обоих путей, каталогов раунда 4, `target/` и `src-tauri/target`. После коммита выполнен только `rustfmt --check --edition 2024 --config skip_children=true` пяти изменённых Rust-файлов: первоначальные замечания к переносу новых вызовов исправлены вручную, повторный check успешен. Push этой ветки явно разрешён пользователем; точный CI run ID, статус Windows и размер нового ZIP сообщаются по результату GitHub Actions.
