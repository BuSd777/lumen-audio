# Раунд 4: навигация и плавный текст

Дата: 3 января 2027 года. Ветка: feat/beta2-portable-audiophile. Начальный HEAD: 70959c8; дерево было чистым.

Удалённые элементы:

- Dock: #dock-favorite, aria-label/title «В избранное» / «Убрать из избранного». Удалён его обработчик и синхронизация состояния.
- «Сейчас играет»: #now-queue, aria-label/title «Показать очередь», обработчик toggleQueue. #show-lyrics («Показать текст») и #lyrics-offset-toggle («Сдвиг синхронизации текста») сохранены. #now-favorite сохраняет #ef4444 и aria-pressed; #queue-open («Открыть очередь») остаётся после EQ.
- Сайдбар: [data-view=browser] («Обозреватель»), [data-view=smart] («Умные плейлисты»), весь нижний блок «ПЛЕЙЛИСТЫ» с разделителем, #playlists, #new-playlist («Сохранить очередь»), #import («Импорт MusicBee»), #add-sidebar («Добавить папку») и #source-count. Теперь ровно восемь основных маршрутов. Дополнительный online-пункт и его переключатель удалены из навигации; реализации сервисов сохранены.
- Удалены переключатели скрытых разделов в настройках навигации. Снимки истории, восстановление и активный маршрут нормализуют browser/smart/неизвестные маршруты в library, очищая старые фильтры и поиск. Существующие валидные playlist-снимки продолжают восстанавливаться.

Изменённые файлы:

- frontend/js/app.js: разметка, безопасные необязательные UI hooks для импорта/сохранения очереди, нормализация активного маршрута, aria-pressed верхнего сердца. Логика save_playlist, восстановления плейлистов, импорт MusicBee и backend сохранены.
- frontend/js/parity.js: только состав навигации.
- frontend/js/preferences.js: список доступных переключателей навигации.
- frontend/js/tabs.js: нормализация старых маршрутов при snapshot/restore.
- frontend/js/lyrics.js: подключение скролла, обновление Enhanced LRC при изменении активного слова, освобождение удалённых views.
- frontend/js/lyrics_scroll.js: отменяемый requestAnimationFrame, 440 мс, cubic ease-out. Новый target начинает движение с фактического scrollTop, предыдущий кадр отменяется. Wheel/touch/pointer/клавиши прокрутки прерывают follow. Скрытие/удаление viewport прекращает анимацию. Смена reduced motion сразу доводит текущий скролл до цели; при reduce новый скролл мгновенный.
- frontend/styles/typography.css: постоянный размер и вес 700 для всех состояний строк; opacity/color/scale 1→1.03 за 300 мс, cubic-bezier(0.22, 1, 0.36, 1); слова Enhanced LRC меняют color за 240 мс. Метрики не меняются при активации.
- frontend/styles/beta2.css: сайдбар без зарезервированного gutter, скрытый scrollbar только ниже 720 px; CSS reduced motion выключает transitions и transforms; ограниченный внутренний scroll текста без scroll anchoring.
- scripts/round4_ui.test.mjs: восемь новых проверок поведения/контрактов.
- scripts/zw3lyy_ui.test.mjs: обновлены два прежних ожидания удалённых элементов.
- scripts/beta2_browser_smoke.mjs: обновлены прежние сценарии, добавлены обе геометрии, покадровые замеры, retarget/reduce/исторические маршруты.
- docs/ROUND4_UI_AUDIT.md: этот отчёт.

Проверки:

- Node v26.15.0: 36/36 JS-тестов. Проверены синтаксис frontend JS и браузерного сценария.
- TypeScript 7.1.2: --noEmit --allowJs для всего frontend; строгий checkJs моделей beta2_model/library_model/lyrics_model и нового lyrics_scroll — успешно.
- ESLint 10.17.0: recommended, browser/node globals, allowEmptyCatch; все frontend JS и изменённые тестовые/браузерные scripts — 0 ошибок, 0 предупреждений.
- Vite 8.4.6: production build успешно; output/cache вынесены во временный каталог.
- Chrome 159.0.8154.113, DPR 1, Windows UA, fixture IPC: 23 сценария, errors=[]; 1920×1080 и 1280×720. Сайдбар scrollHeight/clientHeight: 832/832 и 496/496. Оба ряда иконок выровнены, нет наложений. Скриншоты окна и fullscreen визуально просмотрены на обоих размерах.
- Покадровая выборка: 31 и 30 кадров; scrollTop меняется монотонно, промежуточные позиции есть, центр строки достигается с ошибкой менее 1 px. Быстрые forward/backward retarget не изменяют scrollTop синхронно; после окончания приходит последняя цель. Размер/позиция/вес всех строк до/после активации идентичны. Enhanced LRC и ±100 мс по треку, reset, reload, ошибки записи и reduced motion прошли проверки.
- В обычном и fullscreen нет внешнего вертикального переполнения; внутренний scrollbar текста скрыт. Сохранены radius 0, Esc/F11, Google Sans/OFL/cmap, квадратные карточки исполнителей и красные сердца.
- git diff --check — успешно. Rust/Cargo/clippy, push и CI-сборка не запускались.

«Файлы и устройства»: frontend/js/files.js, FileTools.render()/sync(), #files-content, вкладка «На устройство». Кнопок «Добавить папку» и счётчика папок в этом экране нет. #sync-preview — «Выбрать папку · dry-run» для экспорта на устройство. Основная кнопка добавления музыки находится в frontend/js/app.js (#add-music, #empty-add). Экран files.js не изменялся.

Временные зависимости, сборка, логи и скриншоты размещались исключительно в /tmp/lumen-r4. Перед коммитом каталог удалён вместе с алиасом /private/tmp/lumen-r4; оба отсутствуют. target/ и src-tauri/target отсутствуют. Аудиодвижок/WASAPI/24-bit и Rust-файлы не менялись. Это проверка браузерного frontend, не нативного Windows WebView2/аудиоустройства.
