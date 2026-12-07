# ObsCrawl

*English version: [README.md](README.md)*

Браузер Obscura быстрый и лёгкий. Он рендерит JavaScript через встроенный
V8, ест десятки мегабайт вместо сотен и умеет ровно четыре команды: fetch,
scrape, serve, mcp. Никаких очередей обхода, robots.txt, sitemap, чистки
Markdown.

У Firecrawl эти функции есть. Хорошие, и скорость приличная. Но работают
они на Chromium, а Chromium стоит 550+ МБ ОЗУ на каждый запуск.

ObsCrawl объединяет лучшее из обоих. Вы получаете функции в стиле Firecrawl
(fetch, scrape, crawl, map, скриншоты, действия на страницах, MCP-сервер)
поверх движка Obscura. Фичи остаются, счёт за ОЗУ уходит. Один бинарник на
2 МБ. Лицензия MIT. Ничего не уходит с вашей машины.

Бенчмарки (методика и полные таблицы в [BENCHMARKS.ru.md](BENCHMARKS.ru.md)):

| Задача | ObsCrawl | firecrawl-local + Chrome |
|---|---|---|
| Hacker News, главная | 2,1 с, 43 МБ | 3,0 с, 552 МБ |
| Википедия | 2,7 с, 115 МБ | 3,1 с, 613 МБ |
| Хабр | 10,4 с, 250 МБ | два раза упёрся в таймаут, 1,1 ГБ |
| JS-страница | 2,4 с, 43 МБ | 3,9 с, 584 МБ |
| Краулинг, 20 страниц | 9,5 с, 384 МБ | 12,4 с, 871 МБ |

О честности: у firecrawl-local есть безбраузерный статический режим, и он
забрал Хабр за 1,3 с, потому что страница серверная. Страницы, которым
нужен рендеринг JavaScript, это тот случай, к которому относятся цифры
выше.

У ObsCrawl нет собственного сетевого стека: каждый запрос идёт через
бинарник obscura, поэтому транспорт и SSRF-защита сетевых адресов — на
стороне движка. Две вещи — наша собственная защита: принимаются только
`http(s)`-URL (`file://` и прочие схемы отказываются ещё до запуска
движка), а `act`/`--eval` исполняют ваш JavaScript в контексте загруженной
страницы, так что指向те их только на страницы, которым доверяете этот
скрипт. Вдохновлено Firecrawl, никакой связи с ним нет; «Firecrawl» —
товарный знак своего владельца.

## Установка

ObsCrawl требует установленный [движок Obscura](https://github.com/h4ckf0r0day/obscura/releases)
(v0.2.8+).

Из исходников:

```bash
git clone https://github.com/Chelik22/ObsCrawl
cd ObsCrawl
cargo install --path .
# или более компактный релизный билд: cargo build --release
```

С crates.io / готовых бинарников: планируется сразу после первой публикации
(`cargo install obscrawl` + архивы под платформы).

Бинарник движка ищется в таком порядке:

1. флаг `--engine <path>`
2. переменная окружения `OBSCURA_BIN`
3. известные расположения (`D:\bin\obscura\obscura.exe`,
   `/usr/local/bin/obscura`, `/usr/bin/obscura`)
4. `PATH`

`obscrawl doctor` покажет, какой бинарник выбран и отвечает ли он.

## Быстрый старт

```bash
# Одна JS-страница в Markdown
obscrawl fetch https://quotes.toscrape.com/js/

# Обход раздела сайта в ./obscrawl-out (.md на страницу + index.json)
obscrawl crawl https://quotes.toscrape.com --limit 50 --out my-out

# Все URL, которые сайт сам анонсирует (sitemap.xml + ссылки с главной)
obscrawl map https://quotes.toscrape.com

# Веб-поиск без ключей (бэкенд wikipedia; ddg = весь веб, best-effort)
obscrawl search "web scraping" --backend wikipedia --limit 5

# Скриншот всей страницы
obscrawl screenshot https://example.com -o page.png
```

## Команды

| Команда | Что делает | Ключевые флаги |
|---|---|---|
| `obscrawl fetch <url>` | Одна страница как дамп | `--format markdown\|html\|text\|links\|assets\|original\|firecrawl-json`, `--selector <css>`, `--eval <js>`, `--raw`, `--output <file>`, `--stealth`, `--user-agent <ua>`, `--timeout <s>` |
| `obscrawl scrape <url>…` | Много URL параллельно через воркеры движка | `--concurrency`, `--format json\|text\|firecrawl-json`, `--eval <js>`, `--stealth`, `--user-agent <ua>`, `--timeout <s>` |
| `obscrawl crawl <url>` | BFS-обход: .md на каждую страницу + `index.json` | `--limit`, `--max-depth`, `--concurrency`, `--delay <ms>`, `--include <regex>`, `--exclude <regex>`, `--entire-domain`, `--ignore-robots`, `--out <dir>`, `--stealth`, `--user-agent <ua>`, `--timeout <s>` |
| `obscrawl map <url>` | Инвентарь URL из sitemap.xml (включая sitemap-index) + ссылок с главной | `--limit`, `--search <text>`, `--timeout <s>` |
| `obscrawl search <запрос>` | Веб-поиск без ключей (бэкенды: wikipedia, ddg) | `--backend wikipedia\|ddg`, `--site <домен>`, `--limit`, `--json`, `--stealth` |
| `obscrawl screenshot <url>` | PNG всей страницы штатным захватом движка | `--output <png>`, `--stealth`, `--user-agent <ua>`, `--timeout <s>` |
| `obscrawl act <url>` | Скриптовые действия на странице + скриншот после | `--action click:<css>`, `--action scroll:<px\|bottom>`, `--action wait:<ms>`, `--action eval:<js>`, `--screenshot <png>`, `--stealth`, `--user-agent <ua>` |
| `obscrawl mcp` | MCP-сервер поверх stdio для ИИ-агентов | инструменты `fetch`, `scrape`, `crawl`, `map`, `screenshot`, `act` |
| `obscrawl doctor` | Какой движок используется, его версия, состояние `OBSCURA_BIN` | — |

Глобально: `--engine <path>` перекрывает поиск движка для любой команды.

## Управление ObsCrawl из ИИ-агентов (MCP)

`obscrawl mcp` говорит по MCP поверх stdio — агенты (Claude, Cursor и любой
MCP-клиент) вызывают все команды как инструменты, не трогая шелл:

```json
{
  "mcpServers": {
    "obscrawl": { "command": "obscrawl", "args": ["mcp"] }
  }
}
```

Инструменты соответствуют командам (scrape в MCP-сервере работает
последовательно внутри процесса); результаты приходят
текстом, ошибки — как `isError`-результаты, `screenshot` возвращает путь к
PNG. Пример вызова агента: `act` со списком
`["click:#cookie-accept", "wait:500", "scroll:bottom"]` и путём скриншота —
агент получает состояние страницы после действий.

## Установка как скилла для агента

MCP — не единственный способ научить агентов ObsCrawl. В репозитории есть
скилл по открытому стандарту [Agent Skills](https://agentskills.io) —
`skills/obscrawl/SKILL.md`, который нативно читают Claude Code, Codex CLI,
Cursor, Gemini CLI, Copilot, Cline, Antigravity, OpenCode и другие.
Установка через skills CLI:

```bash
npx skills add Chelik22/ObsCrawl --skill obscrawl -a <ваш-агент>
```

или скопируйте `skills/obscrawl/` в каталог скиллов вашего рантайма. Чтобы
поручить всю установку ИИ-агенту одной задачей, отдайте ему
[INSTALL-FOR-AI-AGENTS.md](INSTALL-FOR-AI-AGENTS.md) — он сам пройдёт по
файлам, бинарнику и проверкам.

## Как ведёт себя краулер

- **Границы.** Тот же хост и по умолчанию только под стартовым путём —
  `--entire-domain` расширяет на весь хост. `--include`/`--exclude` —
  регулярки по URL поверх этого.
- **robots.txt.** Загружается через движок, парсится по хосту под
  юзер-агентом `ObsCrawl`, кэшируется на время обхода. Отсутствующий или
  «не-robots» ответ (страница 404, HTML-ошибка) означает «разрешено всё».
  `--ignore-robots` пропускает проверку целиком — ваша ответственность.
  Crawl-delay из robots.txt не учитывается (наш парсер его не отдаёт);
  вежливость — ваш собственный `--delay` между запросами к одному хосту,
  по умолчанию 250 мс.
- **Результат.** Файлы `NNN-<slug>.md` плюс `index.json` с `generated_at`,
  `start` и записью на страницу (`url`, `file`, `depth`). Прогресс идёт в
  stderr, файлы — на диск, поэтому поток остаётся пригодным для пайпов.
  Ошибочные страницы пропускаются строкой `[skip]`; обход падает целиком,
  только если не удалось сохранить ничего.
- **Скорость.** Один вызов движка на страницу: ссылки для продолжения
  обхода берутся из собственного Markdown страницы, поэтому движок
  запускается один раз, а не два. Дефолтная стратегия fetch это «сначала
  быстро»: дамп берётся сразу после события загрузки, и только
  подозрительно тонкий дамп (JS-контент, который дорисовывается после
  загрузки) перезапрашивается в надёжном режиме движка. Ссылки, живущие
  только в JS-навигации, краулер не увидит; `obscrawl map` (sitemap +
  главная) это инструмент полноты. `--wait 0..2` вручную разменивает
  терпение рендера на скорость.

## Дорожная карта

### Сделано в 0.3.0: безключевой поиск

`obscrawl search "запрос"` работает: бэкенд `wikipedia` надёжен
(безключевое API, заголовки/URL/сниппеты), бэкенд `ddg` ищет по всему
вебу, но бот-детект DuckDuckGo душит отпечатки движков, поэтому он
best-effort (`--stealth` там включается принудительно). Дальше по поиску:
ещё безключевые бэкенды (публичные SearXNG, Marginalia) и сахар `--fetch`,
который сразу читает верхние попадания в Markdown.

### 0.3/0.4, serve и извлечение

- `serve`-режим: HTTP API + batch-скрейп на долгоживущей сессии движка
  (там же откроются многошаговые текстовые `act`-сессии через CDP)
- Автодетект главного контента: одним eval-вызовом движка прощупываем
  типовые селекторы статьи, потом перезапрашиваем с
  `--selector <победитель>` (без HTML-парсера внутри ObsCrawl).
- Извлечение таблиц: экшен внутри страницы сериализует HTML-таблицы в
  CSV/JSON (работает в V8 страницы, парсер в CLI не нужен).
- Извлечение контактов из Markdown-дампов: почты, телефоны, соцссылки.
- Разбор crawl-delay из сырого текста robots.txt (наш парсер его не
  отдаёт, но в тексте он есть).
- Отслеживание изменений: кэш хэшей контента, повторные обходы
  перезаписывают только реально изменившиеся страницы.
- Обходчик пагинации: `crawl --follow "a[rel=next]"`.

### 0.5, вывод и упаковка

- Экспорт страниц в PDF (захват движком в PDF).
- Генератор `llms.txt`: локальный, эвристический (map + заголовки и
  описания страниц), без облачных вызовов (у Firecrawl это cloud-only).
- RAG-пак: один zip из Markdown-файлов плюс индекс для загрузки в LLM.
- Полный паритет метаданных Firecrawl (заголовок страницы через eval
  движка) и примеры SDK для Python/Node.

## Благодарности

- [Obscura](https://github.com/h4ckf0r0day/obscura) — движок, который
  делает весь fetch и рендеринг. Apache-2.0. ObsCrawl оборачивает его
  бинарник и не модифицирует и не встраивает его.
- [Firecrawl](https://github.com/firecrawl/firecrawl) — форма CLI и
  словарь команд вдохновлены им. Код не копировался; проект не связан с
  Firecrawl («Firecrawl» — товарный знак своего владельца).

## Лицензия

MIT. См. [LICENSE](LICENSE).
