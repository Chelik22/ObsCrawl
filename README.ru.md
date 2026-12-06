# ObsCrawl

*English version: [README.md](README.md)*

Краулинг в стиле Firecrawl на движке Obscura.

ObsCrawl — один CLI на Rust, который превращает сайты в чистый Markdown —
отдельную страницу или весь сайт — с помощью headless-браузера
[Obscura](https://github.com/h4ckf0r0day/obscura) (Rust + встроенный V8,
говорит по CDP). У ObsCrawl **нет собственного сетевого стека**: каждый байт
в сети проходит через бинарник движка, поэтому транспорт, защита от SSRF и
stealth-режим — это Obscura, а не мы.

Командная поверхность вдохновлена [Firecrawl](https://github.com/firecrawl/firecrawl).
Проект не связан с Firecrawl и не одобрен им; «Firecrawl» — товарный знак
своего владельца.

## Почему так

- Страницы с JavaScript возвращаются чистым Markdown — движок рендерит их
  через V8 ещё до конвертации.
- Один бинарник закрывает и рабочие процессы скрейпинга (fetch, scrape,
  crawl, map), и браузерные возможности, которые уже есть в движке
  (скриншоты, stealth).
- CLI — тонкий оркестратор (очередь обхода, robots.txt, sitemap, паузы
  вежливости), весь ввод-вывод остаётся в движке. Благодаря этому дерево
  зависимостей маленькое, а релизный бинарник — ~2 МБ.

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

# Скриншот всей страницы
obscrawl screenshot https://example.com -o page.png
```

## Команды

| Команда | Что делает | Ключевые флаги |
|---|---|---|
| `obscrawl fetch <url>` | Одна страница как дамп | `--format markdown\|html\|text\|links\|assets\|original`, `--selector <css>`, `--eval <js>`, `--raw`, `--output <file>`, `--stealth`, `--user-agent <ua>`, `--timeout <s>` |
| `obscrawl scrape <url>…` | Много URL параллельно через воркеры движка | `--concurrency`, `--format json\|text`, `--eval <js>`, `--stealth`, `--user-agent <ua>`, `--timeout <s>` |
| `obscrawl crawl <url>` | BFS-обход: .md на каждую страницу + `index.json` | `--limit`, `--max-depth`, `--concurrency`, `--delay <ms>`, `--include <regex>`, `--exclude <regex>`, `--entire-domain`, `--ignore-robots`, `--out <dir>`, `--stealth`, `--user-agent <ua>`, `--timeout <s>` |
| `obscrawl map <url>` | Инвентарь URL из sitemap.xml (включая sitemap-index) + ссылок с главной | `--limit`, `--search <text>`, `--timeout <s>` |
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

Инструменты соответствуют командам один-к-одному; результаты приходят
текстом, ошибки — как `isError`-результаты, `screenshot` возвращает путь к
PNG. Пример вызова агента: `act` со списком
`["click:#cookie-accept", "wait:500", "scroll:bottom"]` и путём скриншота —
агент получает состояние страницы после действий.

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

## Движок ObsCrawl внутри firecrawl-local

`contrib/firecrawl-local-shim/` — крошечная подставка-«Chrome»: покажите
firecrawl-local путь к ней через `FIRECRAWL_CHROME_PATH`, и его рендеринг
JavaScript поедет на Obscura вместо Chrome — без процесса Chromium и с
долей его памяти. Настройка из двух строк описана в его README.

## Дорожная карта

- `serve`-режим: HTTP API + batch-скрейп на долгоживущей сессии движка
  (там же откроются многошаговые текстовые `act`-сессии через CDP)
- Экспорт страниц в PDF (захват движком → PDF)
- Поддержка sitemap `lastmod` в выводе `map`

## Благодарности

- [Obscura](https://github.com/h4ckf0r0day/obscura) — движок, который
  делает весь fetch и рендеринг. Apache-2.0. ObsCrawl оборачивает его
  бинарник и не модифицирует и не встраивает его.
- [Firecrawl](https://github.com/firecrawl/firecrawl) — форма CLI и
  словарь команд вдохновлены им. Код не копировался; проект не связан с
  Firecrawl («Firecrawl» — товарный знак своего владельца).

## Лицензия

MIT. См. [LICENSE](LICENSE).
