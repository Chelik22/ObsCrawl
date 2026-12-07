# ObsCrawl

*English version: [README.md](README.md)*

ObsCrawl это CLI-инструмент и локальный сервер автоматизации, который объединяет быстрый браузер [Obscura](https://github.com/h4ckf0r0day/obscura) на Rust (низкое потребление ОЗУ, встроенный V8, рендеринг JavaScript) и богатый функционал Firecrawl (`fetch`, `scrape`, `crawl`, `map`, скриншоты, действия на странице, MCP-сервер и HTTP API).

Сама Obscura даёт только четыре базовые команды (`fetch`, `scrape`, `serve`, `mcp`), без очередей обхода, `robots.txt`, карт сайта и очистки Markdown. У Firecrawl эти сценарии есть, но его браузерный режим запускает Chromium и забирает от 550 МБ до 1,1 ГБ ОЗУ на задачу. ObsCrawl переносит эти возможности на движок Obscura: рендеринг JavaScript и знакомые команды работают в одном бинарнике под лицензией MIT, полностью локально, без отправки данных в облако.

## Бенчмарки и ограничения

Замеры выполнены на Windows 11 (07.12.2026): релизная сборка `obscrawl` с движком Obscura 0.2.8 против `firecrawl-local` 0.1.1 с установленным Google Chrome (`--browser always`). Методика и сырые данные лежат в [BENCHMARKS.md](BENCHMARKS.md), [bench/results.csv](bench/results.csv) и [bench/results-scale.csv](bench/results-scale.csv).

| Задача | ObsCrawl | firecrawl-local + Chrome |
|---|---|---|
| Hacker News, главная | 2,1 с, 43 МБ | 3,0 с, 552 МБ (заглушка rate-limit в 2 из 4 прогонов) |
| Википедия («Web scraping») | 2,7 с, 115 МБ | 3,1 с, 613 МБ |
| Хабр, лента | 10,4 с, 250 МБ | два таймаута по 30 с, пик 1,1 ГБ |
| GitHub Trending | 4,0 с, 129 МБ | 3,5 с, 663 МБ |
| `quotes.toscrape.com/js/` | 2,4 с, 43 МБ | 3,9 с, 584 МБ |
| Краулинг, 5 страниц | 5,3 с, 231 МБ | 6,7 с, 744 МБ |
| Краулинг, 20 страниц (`-c 10`) | 9,5 с, 384 МБ | 12,4 с, 871 МБ |
| Краулинг, 20 страниц (`-c 20`) | 7,8 с, 758 МБ | не измерялось |

При параллелизме 20 ObsCrawl проходит 20 страниц быстрее и тратит меньше ОЗУ, чем `firecrawl-local` + Chrome при параллелизме 10. Пик памяти на этих задачах ниже в 2,3-13 раз.

Честные ограничения:

- **Статика быстрее любого браузера на серверных страницах.** В режиме без браузера (`--browser never`) `firecrawl-local` скачал Хабр за 1,29 с и 22 МБ, потому что страница отдаётся сервером готовой. Рендеринг нужен там, где контент собирает JavaScript.
- **Цена навигации движка.** GitHub Trending открылся в Chrome на 0,5 с быстрее из-за времени навигации внутри Obscura, а не из-за ожидания после загрузки.
- **Защита от ботов бьёт по обоим движкам.** В первом прогоне `old.reddit.com` заблокировал оба инструмента (заглушка с пикселем для ObsCrawl, экран входа для Chrome). В третьем прогоне Hacker News отдавал Chrome заглушку на 264 байта в половине запусков даже при первом старте с паузами 45-60 с, а ObsCrawl получил настоящую страницу 4 раза из 4.
- **Безключевой веб-поиск не держится.** Проверка в v0.4.0 показала, что DuckDuckGo душит отпечатки движков даже с флагом `--stealth`, публичные API Marginalia и 4get не отвечали, `searx.be` выдавал капчу, а Mojeek требовал API-ключ. Команду `search` убрали в 0.4.0, её вернут через локальный SearXNG.
- **JS-навигация невидима для `crawl`.** Краулер берёт ссылки только из Markdown-дампа страницы, поэтому пункты меню, живущие только в JS-обработчиках, во фронтир не попадают. Для полноты списка URL используйте `obscrawl map`.

## Установка

Для работы нужен Rust 1.80+ и [движок Obscura](https://github.com/h4ckf0r0day/obscura/releases) версии 0.2.8 или новее.

Сборка и установка из исходников:

```bash
git clone https://github.com/Chelik22/ObsCrawl
cd ObsCrawl
cargo install --path .
# Или компактный релизный билд в target/release/:
cargo build --release
```

Готовых архивов и пакета на `crates.io` пока нет.

ObsCrawl ищет бинарник `obscura` в таком порядке:

1. Глобальный флаг `--engine <путь>` (или `-e <путь>`)
2. Переменная окружения `OBSCURA_BIN`
3. Известные пути: `D:\bin\obscura\obscura.exe`, `/usr/local/bin/obscura`, `/usr/bin/obscura`
4. `PATH` (`obscura.exe` или `obscura`)

Проверка установки:

```bash
obscrawl doctor
```

Команда выводит найденный путь к движку, его `--version` (с таймаутом 3 секунды, чтобы зависший бинарник не вешал проверку) и значение `OBSCURA_BIN`.

## Быстрый старт

```bash
# Проверить движок и его версию
obscrawl doctor

# Скачать JS-страницу в чистый Markdown
obscrawl fetch https://quotes.toscrape.com/js/

# Вывести JSON в формате Firecrawl v1
obscrawl fetch https://example.com --format firecrawl-json

# Обойти до 50 страниц в папку ./my-out (.md на страницу + index.json)
obscrawl crawl https://quotes.toscrape.com --limit 50 --out my-out

# Собрать URL из sitemap.xml и ссылок на главной
obscrawl map https://quotes.toscrape.com

# Снять полный скриншот страницы
obscrawl screenshot https://example.com -o page.png

# Нажать на кнопку, подождать 500 мс, прокрутить вниз и сделать скриншот
obscrawl act https://example.com \
  --action "click:#cookie-accept" \
  --action "wait:500" \
  --action "scroll:bottom" \
  --screenshot after.png
```

## Команды

Глобальный флаг для любой команды: `--engine <путь>` (`-e <путь>`).

| Команда | Назначение | Флаги и значения по умолчанию (из `src/main.rs`) |
|---|---|---|
| `obscrawl fetch <url>` | Загрузить один URL и вывести дамп или результат eval | `--format markdown\|html\|text\|links\|assets\|original\|firecrawl-json` (`markdown`), `--eval <js>`, `--selector <css>`, `--main-content` (найти контейнер статьи и дампить только его), `--user-agent <ua>`, `--wait <s>` (необязательно; без него работает smart fetch), `--timeout <s>` (45), `--stealth`, `--output <файл>`, `--raw` |
| `obscrawl scrape <url>...` | Параллельный скрейпинг списка URL через `obscura scrape` | `--concurrency <n>` (10), `--format <fmt>` (`json`, уходит в движок), `--eval <js>`, `--timeout <s>` (45), `--stealth`, `--user-agent <ua>` |
| `obscrawl crawl <url>` | Обход в ширину (BFS) в `<out>/<slug>.md` + `index.json` | `--limit <n>` (100), `--max-depth <n>` (3), `--concurrency <n>` (6), `--delay <ms>` (250), `--wait <s>`, `--out <папка>` (`obscrawl-out`), `--include <regex>`, `--exclude <regex>`, `--entire-domain`, `--timeout <s>` (45), `--stealth`, `--user-agent <ua>`, `--ignore-robots` |
| `obscrawl map <url>` | Список URL из `sitemap.xml` (включая sitemap index) и главной страницы | `--limit <n>` (500), `--search <текст>`, `--timeout <s>` (30) |
| `obscrawl screenshot <url>` | Полный PNG-скриншот через движок Obscura | `--output <png>` / `-o` (`screenshot.png`), `--timeout <s>` (45), `--stealth`, `--user-agent <ua>` |
| `obscrawl act <url>` | Последовательность действий в одной сессии страницы | `--action click:<css>\|scroll:<px\|bottom>\|wait:<ms>\|eval:<js>` (можно несколько), `--screenshot <png>`, `--timeout <s>` (45), `--stealth`, `--user-agent <ua>` |
| `obscrawl mcp` | Запустить MCP-сервер поверх stdio (JSON-RPC 2.0) | Инструменты: `fetch`, `scrape`, `crawl`, `map`, `screenshot`, `act` |
| `obscrawl serve` | Запустить локальный HTTP control API | `--host` (`127.0.0.1`), `--port` (8090), `--workers` (4), `--allow-remote` |
| `obscrawl doctor` | Показать путь к движку, его версию и `OBSCURA_BIN` | Без флагов |

Важная деталь про `scrape`: в CLI `obscrawl scrape` передаёт аргументы напрямую в `obscura scrape` (поэтому `--format` по умолчанию `json`). Внутри MCP и HTTP API инструмент `scrape` вызывает `fetch` по очереди для каждого URL, по умолчанию отдаёт `markdown` и понимает `firecrawl-json`.

## MCP-сервер для ИИ-агентов

`obscrawl mcp` работает по JSON-RPC 2.0 (одна строка на сообщение) через stdio и отдаёт шесть инструментов: `fetch`, `scrape`, `crawl`, `map`, `screenshot` и `act`. Логи прогресса идут в `stderr`, поэтому `stdout` остаётся чистым для протокола. Ошибки инструментов возвращаются как `isError: true` в результате вызова, не ломая транспорт.

Конфиг для MCP-клиента:

```json
{
  "mcpServers": {
    "obscrawl": {
      "command": "obscrawl",
      "args": ["mcp"]
    }
  }
}
```

Особенности MCP-инструментов:

- У `crawl` по умолчанию `limit: 20`, `max_depth: 2`, а папка вывода создаётся во временном каталоге (`obscrawl-mcp-crawl`).
- Пути записи в `crawl` (`out_dir`), `screenshot` (`output`) и `act` (`screenshot`) запрещают переходы `..` вверх по дереву каталогов.
- В `act` движок (`obscura fetch --eval`) не ждёт завершения промисов. Асинхронные действия выполняются на странице, но в текст `stdout` попадают только синхронные значения. Чтобы увидеть результат на странице, передавайте `screenshot`.

## HTTP control API (`serve`)

`obscrawl serve` поднимает HTTP-обёртку над теми же шестью инструментами. По умолчанию сервер слушает `127.0.0.1:8090` и отказывается биндиться на не-loopback адреса (`127.0.0.1`, `localhost`, `::1`, `[::1]` разрешены) без флага `--allow-remote`, так как аутентификации в API нет. Весь сетевой трафик при запросах к сайтам по-прежнему идёт через `obscura`.

Эндпоинты:

- `GET /health` возвращает `{"ok":true,"name":"obscrawl","version":"0.5.0"}`
- `GET /` возвращает список доступных эндпоинтов
- `POST /v1/<tool>` вызывает `fetch`, `scrape`, `crawl`, `map`, `screenshot` или `act` с JSON-телом, совпадающим с аргументами MCP

Ответы приходят в формате `{"ok":true,"result":"..."}` (HTTP 200) или `{"ok":false,"error":"..."}` (400 при битом JSON, 500 при ошибке инструмента или движка, 404 для неизвестных путей).

Пример работы:

```bash
obscrawl serve --port 8090

curl http://127.0.0.1:8090/health

curl -X POST http://127.0.0.1:8090/v1/map \
  -H "Content-Type: application/json" \
  -d '{"url":"https://quotes.toscrape.com","limit":3}'

curl -X POST http://127.0.0.1:8090/v1/fetch \
  -H "Content-Type: application/json" \
  -d '{"url":"https://example.com","format":"firecrawl-json"}'
```

## Скилл для агентов

Если ваш агент понимает стандарт [Agent Skills](https://agentskills.io) (Claude Code, Codex CLI, Cursor, Gemini CLI, Copilot, Cline, Antigravity, OpenCode), в репозитории лежит готовый [skills/obscrawl/SKILL.md](skills/obscrawl/SKILL.md):

```bash
npx skills add Chelik22/ObsCrawl --skill obscrawl -a <ваш-агент>
```

Либо скопируйте папку `skills/obscrawl/` в каталог скиллов вашего инструмента. Чтобы поручить установку и проверку самому ИИ-агенту, передайте ему файл [INSTALL-FOR-AI-AGENTS.md](INSTALL-FOR-AI-AGENTS.md).

## Как ведёт себя краулер

- **Границы обхода:** Только тот же хост (без учёта регистра) и схемы `http`/`https`. По умолчанию обход держится внутри стартового пути с проверкой границы сегмента (старт с `/docs/intro` зайдёт в `/docs/intro/guide`, но не в `/docs/intro-other`). Флаг `--entire-domain` расширяет границы на весь хост. Поверх этого работают регулярные выражения `--include` и `--exclude` по полному URL (`exclude` проверяется первым).
- **robots.txt и паузы:** Загружается для каждого хоста через `obscura` (`original`, `--wait 0`) вне мьютекса кэша, чтобы медленный сайт не тормозил воркеры на других хостах. Правила разбираются через `texting_robots` для того же User-Agent, с которым скачан файл (`ObsCrawl` по умолчанию или значение `--user-agent`). Пустой ответ, 404 или HTML-заглушка (начинается с `<`) считаются разрешением на обход. `--ignore-robots` отключает проверку. Директива `Crawl-delay` из `robots.txt` не учитывается, так как библиотека `texting_robots` её не отдаёт; пауза между запросами к одному хосту задаётся флагом `--delay` (250 мс по умолчанию) через слоты резервирования между воркерами.
- **Файлы и `index.json`:** Страницы сохраняются в `<slug>.md` (хост + очищенный путь + query при наличии, обрезается до 90 символов). Файл захватывается атомарно через `create_new`, поэтому параллельные воркеры не перезаписывают друг друга. В `index.json` лежат `generated_at`, `start` и массив `pages` (`url`, `file`, `depth`). Размер батча ограничен остатком лимита, поэтому `--limit` соблюдается точно и лишних `.md` файлов не остаётся. Прогресс пишется в `stderr`, ошибки страниц помечаются строкой `[skip]`, а сама команда падает только если не сохранено ни одной страницы.
- **Одновызовная архитектура:** Ссылки для очереди обхода `crawl` извлекает прямо из очищенного Markdown-дампа страницы (вырезаются блоки кода, пропускаются картинки Markdown и якоря `#`, сохраняется один уровень вложенных скобок для ссылок вроде вики). На одну страницу уходит один запуск движка вместо двух.
- **Smart fetch:** Когда в `fetch` (`markdown` или `firecrawl-json`), `crawl` или MCP/HTTP `fetch`/`scrape` не задан флаг `--wait`, ObsCrawl сначала забирает страницу с `--wait 0` сразу после события `load`. Если после обрезки пробелов текст короче 1000 символов, делается повторный запрос с адаптивным ожиданием движка (до 5 с). Явный `--wait <s>` отключает эту логику. Ограничение эвристики: если JS-оболочка сразу содержит больше 1000 символов до подгрузки основных данных, повторного запроса не будет, тогда передавайте `--wait` вручную или используйте `act`.

## Безопасность и модель угроз

- **Без собственного сетевого стека:** ObsCrawl не открывает сокеты для скрейпинга. Весь веб-трафик, включая `robots.txt` и карты сайта, идёт через бинарник `obscura`, который отвечает за транспорт и блокировку локальных адресов (SSRF).
- **Блокировка `file://`:** Движок `obscura` сам по себе принимает `file://`, поэтому функция `ensure_http_url` в ObsCrawl пропускает только `http` и `https` до запуска движка. Это закрывает чтение локальных файлов через prompt injection во всех командах, MCP и HTTP API.
- **Исполнение JS в `act` и `--eval`:** Обе опции запускают ваш JavaScript внутри загруженной страницы. Используйте их только на страницах, которым доверяете такой код.
- **Защита путей и сокета:** MCP и `serve` отклоняют `..` в путях сохранения. `serve` по умолчанию слушает только `127.0.0.1` и блокирует внешние адреса без `--allow-remote`.
- **Честные метаданные:** `--format firecrawl-json` отдаёт `statusCode: null` и не выдумывает заголовок страницы, так как дамп движка эти поля не возвращает.

## Дорожная карта

Уже выпущено:

- **0.1.0:** `fetch`, `scrape`, `crawl`, `map`, `screenshot`, `doctor`, `--engine` и `OBSCURA_BIN`.
- **0.2.0:** MCP-сервер `mcp`, `act`, `--selector`, `--user-agent`, отчёт захвата в `screenshot`.
- **0.2.1:** одновызовный `crawl` из Markdown-ссылок, параллелизм обхода 6, `fetch --wait`.
- **0.2.2:** smart fetch (`< 1000` символов), замеры масштабирования на 20 страницах.
- **0.2.3:** `--format firecrawl-json`, запрет `file://`, точный `--limit`, вики-ссылки со скобками, реальный `--delay` по хосту, проверка путей в MCP.
- **0.2.4:** проверка `..` в `act` screenshot для MCP, загрузка `robots.txt` без удержания мьютекса, разбор правил тем же User-Agent.
- **0.3.0 / 0.4.0:** команда `search` (`wikipedia` и `ddg`) вышла в 0.3.0 и была удалена в 0.4.0 из-за блокировок и капч у всех публичных безключевых поисковиков.
- **0.5.0:** локальный HTTP control API `obscrawl serve` (`/health`, `/`, `/v1/<tool>`), проверка имени инструмента до поиска движка.

В планах:

- Поиск через локальный SearXNG (`obscrawl search --backend searxng --searx-url http://localhost:8080`).
- Батч-эндпоинты поверх долгоживущей сессии движка и многошаговые `act` через CDP.
- ~~Автовыбор главного контента страницы через пробный eval селекторов~~ — готово в 0.5.1 как `fetch --main-content` (пробный eval, затем дамп с `--selector <победитель>`; эвристика, два вызова движка).
- Выгрузка HTML-таблиц в CSV/JSON внутри V8 и поиск контактов в Markdown.
- Учёт `Crawl-delay` из сырого `robots.txt`, отслеживание изменений по хэшу контента и обход пагинации (`--follow`).
- Экспорт в PDF, локальный генератор `llms.txt`, сборка RAG-архива в zip и передача `title` в `firecrawl-json`.

## Благодарности и лицензия

- [Obscura](https://github.com/h4ckf0r0day/obscura): движок под лицензией Apache-2.0, который выполняет всю загрузку и рендеринг. ObsCrawl вызывает его бинарник и не меняет его код.
- [Firecrawl](https://github.com/firecrawl/firecrawl): источник идеи набора команд и структуры `firecrawl-json`. Код не копировался, проекты не связаны («Firecrawl» - товарный знак своего владельца).
- Лицензия: MIT. См. [LICENSE](LICENSE).
