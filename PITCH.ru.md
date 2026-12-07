# Питч ObsCrawl

*Read this in English: [PITCH.md](PITCH.md)*

## Одна фраза

ObsCrawl объединяет быстрый браузер Obscura на Rust (низкий расход ОЗУ, встроенный V8, рендеринг JavaScript) и богатый функционал Firecrawl (`fetch`, `scrape`, `crawl`, `map`, скриншоты, действия на странице, MCP и HTTP API).

## История за 30 секунд

ObsCrawl переносит краулинг сайтов и инструменты для ИИ-агентов в стиле Firecrawl на браузерный движок Obscura. Вместо запуска тяжёлого Chromium на каждую задачу (550 МБ - 1,1 ГБ ОЗУ) рендеринг JavaScript идёт во встроенном V8 внутри Obscura, а поверх работает готовый слой автоматизации: обход в ширину `crawl` с учётом `robots.txt` и задержкой `--delay`, сбор URL через `map`, очистка Markdown, `--format firecrawl-json`, скриншоты, сценарии `act`, MCP-сервер поверх stdio и локальный HTTP API (`serve`).

Один бинарник на Rust. Лицензия MIT. Всё работает локально, ничего не уходит в облако.

## Доказательства цифрами

Замеры на Windows 11 (07.12.2026): релизный бинарник `obscrawl` с движком Obscura 0.2.8 против `firecrawl-local` 0.1.1 с Google Chrome (`--browser always`). Методика и сырые CSV лежат в [BENCHMARKS.md](BENCHMARKS.md), [bench/results.csv](bench/results.csv) и [bench/results-scale.csv](bench/results-scale.csv).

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

Пиковое потребление ОЗУ ниже в 2,3-13 раз на каждой проверенной задаче. На обходе 20 страниц при параллелизме 20 ObsCrawl укладывается в 7,8 с и 758 МБ: это быстрее и легче, чем `firecrawl-local` + Chrome при параллелизме 10 (12,4 с и 871 МБ).

Честные оговорки:

- **На серверном HTML быстрее статика.** В режиме `--browser never` (без браузера) `firecrawl-local` забрал Хабр за 1,29 с и 22 МБ. Браузерный рендеринг нужен там, где страницу рисует JavaScript.
- **Отставание на GitHub.** Chrome открыл GitHub Trending на 0,5 с быстрее из-за времени навигации внутри Obscura.
- **Антибот-защита никуда не делась.** `old.reddit.com` в первом прогоне заблокировал оба инструмента. DuckDuckGo душит отпечатки движков даже со stealth, поэтому команду `search` удалили в 0.4.0 до интеграции локального SearXNG.

## Три вопроса, которые зададут

**Зачем это, если есть Firecrawl?**
Firecrawl распространяется под лицензией AGPL-3.0, а его браузерный режим тянет Chromium (550 МБ - 1,1 ГБ на задачу в наших тестах). ObsCrawl написан под MIT, работает полностью оффлайн без облачных фоллбэков и потребляет в 2,3-13 раз меньше памяти за счёт Obscura. Нужна экосистема Firecrawl: берите Firecrawl. Нужен локальный рендеринг и краулинг, который потребляет меньше ОЗУ: берите ObsCrawl.

**Зачем это, если есть curl или requests?**
`curl` не исполняет JavaScript и отдаёт сырой HTML. ObsCrawl рендерит страницу в V8, чистит Markdown или отдаёт `firecrawl-json`, проверяет `robots.txt`, разбирает `sitemap.xml`, держит паузы `--delay` и обходит сайт в одну команду.

**Зачем это, если есть сама Obscura?**
Сама Obscura даёт только четыре низкоуровневые команды (`fetch`, `scrape`, `serve`, `mcp`). В ней нет очереди обхода, кэша `robots.txt`, чтения `sitemap.xml`, абсолютизации ссылок в Markdown, `index.json`, точного `--limit`, сценариев `act` и HTTP API со схемой инструментов MCP. Именно этот слой добавляет ObsCrawl.

## Команды на один экран

```bash
obscrawl fetch https://quotes.toscrape.com/js/
obscrawl crawl https://quotes.toscrape.com --limit 50 --out ./out
obscrawl act https://example.com --action "click:#consent" --action "wait:500" --screenshot after.png
obscrawl mcp
obscrawl serve --port 8090
```

Rust 1.80+, тесты `cargo test`, CI на Linux и Windows. Лицензия MIT. Движок Obscura (Apache-2.0) вызывается как внешний бинарник.
