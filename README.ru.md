# ObsCrawl

[![crates.io](https://img.shields.io/crates/v/obscrawl.svg)](https://crates.io/crates/obscrawl)
[![CI](https://github.com/Chelik22/ObsCrawl/actions/workflows/ci.yml/badge.svg)](https://github.com/Chelik22/ObsCrawl/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)

**Превращает сайты в чистый Markdown для LLM — локально и без Chromium.**

<p align="center">🇬🇧 <a href="README.md">English</a> · 🇷🇺 <a href="README.ru.md">Русский</a> · 🇰🇿 <a href="README.kk.md">Қазақша</a></p>

<p align="center"><img src="docs/demo.gif" alt="obscrawl crawl: сайт превращается в папку Markdown-файлов" width="760"></p>

ObsCrawl — CLI для обхода сайтов и MCP-сервер на базе
[Obscura](https://github.com/h4ckf0r0day/obscura), headless-браузера на
Rust со встроенным V8. Obscura рендерит JavaScript, а ObsCrawl добавляет
всё, что нужно, чтобы реально собрать сайт: очередь обхода, `robots.txt`,
карты сайта, вывод в Markdown, отслеживание изменений, повторы при
антибот-заглушках, экспорт в PDF и инструменты для AI-агентов.

```bash
obscrawl crawl https://docs.example.com --limit 200 --out docs-md
# -> docs-md/*.md (файл на страницу) + index.json
```

- **Лёгкий.** 43 МБ ОЗУ на страницу с JavaScript там, где инструменты на
  Chrome берут 550+ МБ. 10–20 воркеров помещаются на маленький VPS.
- **Локальный.** Без аккаунта, ключей и облака. Лицензия MIT.
- **Готов для агентов.** `obscrawl mcp` подключается к Claude Code,
  Cursor и любому MCP-клиенту; `obscrawl serve` даёт те же инструменты
  через собственный HTTP API.
- **Совместимый с Firecrawl вывод.** `--format firecrawl-json` отдаёт
  ответ в формате Firecrawl v1 (`success`, `data.markdown`,
  `data.metadata`), поэтому код, который уже разбирает ответы Firecrawl,
  читает вывод ObsCrawl без изменений. По умолчанию — обычный Markdown.

## Установка

**Проще всего: один архив, готовый к запуску.** Внутри `obscrawl` (~3 МБ)
и движок Obscura (~80 МБ). Скачайте архив для своей системы, распакуйте,
запустите `obscrawl doctor`.

| Система | Скачать |
|---|---|
| Windows | [obscrawl-windows-x64.zip](https://github.com/Chelik22/ObsCrawl/releases/latest/download/obscrawl-windows-x64.zip) |
| macOS на чипе Apple (M1–M4) | [obscrawl-macos-apple-silicon.tar.gz](https://github.com/Chelik22/ObsCrawl/releases/latest/download/obscrawl-macos-apple-silicon.tar.gz) |
| macOS на Intel | [obscrawl-macos-intel.tar.gz](https://github.com/Chelik22/ObsCrawl/releases/latest/download/obscrawl-macos-intel.tar.gz) |
| Linux | [obscrawl-linux-x64.tar.gz](https://github.com/Chelik22/ObsCrawl/releases/latest/download/obscrawl-linux-x64.tar.gz) |
| Linux на ARM (Raspberry Pi, ARM-серверы) | [obscrawl-linux-arm64.tar.gz](https://github.com/Chelik22/ObsCrawl/releases/latest/download/obscrawl-linux-arm64.tar.gz) |

**Или соберите сами:**

1. `cargo install obscrawl` (Rust 1.80+) или клонируйте репо и выполните
   `cargo install --path .`
2. **Движок Obscura** — архив `-stealth` для вашей ОС из
   [релизов Obscura](https://github.com/h4ckf0r0day/obscura/releases)
   (v0.2.8+). Один архив покрывает и обычный, и stealth-режим.
3. Положите `obscura` рядом с `obscrawl`, или в `PATH`, или задайте
   `OBSCURA_BIN=/путь/к/obscura`. Проверка:

```bash
obscrawl doctor
```

## Быстрый старт

```bash
# Одна страница -> Markdown (с рендерингом JavaScript)
obscrawl fetch https://quotes.toscrape.com/js/

# Только текст статьи, в JSON формата Firecrawl v1
obscrawl fetch https://example.com/post --main-content --format firecrawl-json

# Раздел сайта -> папка .md файлов + index.json
obscrawl crawl https://quotes.toscrape.com --limit 50 --out my-out

# Упаковать папку в zip для RAG
obscrawl pack my-out --out my-site.zip

# Все URL сайта (sitemap.xml + ссылки с главной)
obscrawl map https://quotes.toscrape.com

# Скриншот, PDF, llms.txt
obscrawl screenshot https://example.com -o page.png
obscrawl pdf https://example.com -o page.pdf
obscrawl llms https://example.com --output llms.txt

# Закрыть cookie-баннер, прокрутить, сделать скриншот
obscrawl act https://example.com \
  --action "click:#cookie-accept" --action "wait:500" \
  --action "scroll:bottom" --screenshot after.png
```

## Для AI-агентов (MCP)

```json
{
  "mcpServers": {
    "obscrawl": { "command": "obscrawl", "args": ["mcp"] }
  }
}
```

Инструменты: `fetch`, `scrape`, `crawl`, `map`, `screenshot`, `act`. Есть
также [Agent Skill](skills/obscrawl/SKILL.md)
(`npx skills add Chelik22/ObsCrawl --skill obscrawl -a <ваш-агент>`) и
инструкция для агентов, которые ставят инструменты сами:
[INSTALL-FOR-AI-AGENTS.md](INSTALL-FOR-AI-AGENTS.md).

## Бенчмарки

Windows 11, живые сайты, 07.12.2026. `obscrawl` (Obscura 0.2.8) против
`firecrawl-local` 0.1.1 с Chrome. Пик ОЗУ всего дерева процессов.

![Пик ОЗУ и время: ObsCrawl против firecrawl-local + Chrome](docs/benchmarks.png)

| Задача | ObsCrawl | firecrawl-local + Chrome |
|---|---|---|
| Hacker News, главная | 2,1 с, 43 МБ | 3,0 с, 552 МБ |
| Статья Википедии | 2,7 с, 115 МБ | 3,1 с, 613 МБ |
| GitHub Trending | 4,0 с, 129 МБ | **3,5 с**, 663 МБ |
| Лента Хабра (тяжёлый JS) | 10,4 с, 250 МБ | два таймаута (пик 1,1 ГБ) |
| Краулинг, 20 страниц, 10 воркеров | 9,5 с, 384 МБ | 12,4 с, 871 МБ |

Это не лабораторный замер: одна машина, живые сайты. На GitHub Chrome
быстрее за счёт навигации, а обычный HTTP-запрос без браузера обгоняет
обоих на страницах, отрендеренных сервером. Методика, CSV и проигранные
случаи: [BENCHMARKS.ru.md](BENCHMARKS.ru.md).

## Сравнение

| | ObsCrawl | crawl4ai | Firecrawl (self-hosted) | Jina Reader API | Только Obscura |
|---|---|---|---|---|---|
| Установка | 2 бинарника | Python + Playwright + Chromium | Docker-стек (API, воркеры, Redis, Playwright) | не нужна (облако) | 1 бинарник |
| Браузер | Obscura (Rust + V8) | Chromium | Chromium | Chromium (на их серверах) | Obscura |
| ОЗУ на страницу с JS | десятки МБ | сотни МБ | сотни МБ | — | десятки МБ |
| Обход сайта, robots, sitemap | да | да | да | только страницы | нет |
| MCP-сервер | да | да (Docker-сервер) | да (отдельный пакет) | да | да (на уровне страницы) |
| Извлечение через LLM | нет | да | да | нет | нет |
| Данные уходят с машины | нет | нет | нет | да | нет |
| Лицензия | MIT | на базе Apache-2.0 | AGPL-3.0 | облачный сервис | Apache-2.0 |

Берите **crawl4ai** или **Firecrawl**, если нужно встроенное извлечение
через LLM и Chromium не смущает. Берите **ObsCrawl**, если нужен
маленький скриптуемый полностью локальный инструмент, который достаёт
Markdown из JS-сайтов на скромном железе.

## Команды

Глобальный флаг: `--engine <путь>` (`-e`). Все флаги: `obscrawl <команда> --help`.

| Команда | Что делает | Основные флаги |
|---|---|---|
| `fetch <url>` | Одна страница в Markdown / HTML / текст / ссылки / JSON | `--format markdown\|html\|text\|links\|assets\|original\|firecrawl-json`, `--main-content`, `--selector <css>`, `--eval <js>`, `--extract contacts`, `--wait <с>`, `--output <файл>` |
| `scrape <url>...` | Много URL параллельно | `--concurrency 10`, `--format` |
| `crawl <url>` | Обход сайта в ширину в `.md` + `index.json` | `--limit 100`, `--max-depth 3`, `--concurrency 6`, `--delay 250`, `--include/--exclude <regex>`, `--entire-domain`, `--follow <css>`, `--sessions <файл>`, `--no-track-changes`, `--ignore-robots` |
| `map <url>` | Список URL из sitemap и ссылок главной | `--limit 500`, `--search <текст>` |
| `screenshot <url>` | PNG всей страницы | `-o screenshot.png` |
| `pdf <url>` | PDF, отрендеренный браузером | `-o page.pdf` |
| `act <url>` | Клик / прокрутка / ожидание / JS в одной сессии | `--action ...` (повторяемый), `--screenshot <png>` |
| `llms <url>` | Сгенерировать `llms.txt` для сайта | `--limit 20`, `--output llms.txt` |
| `pack <папка>` | Упаковать результат краулинга в zip для RAG | `--out obscrawl-pack.zip` |
| `mcp` | MCP-сервер через stdio | — |
| `serve` | Локальный HTTP API с теми же инструментами | `--port 8090`, `--allow-remote` |
| `doctor` | Какой движок используется и его версия | — |

Сетевые флаги у fetch, scrape, crawl, screenshot, pdf, act:
`--stealth`, `--proxy <url>`, `--user-agent <ua>`, `--timezone <tz>`
(только Linux), `--timeout <с>`. `fetch` и `crawl` сами повторяют
заблокированные или пустые страницы: обычный запрос, затем stealth,
затем stealth с более долгим ожиданием.

## Честно об ограничениях

- Ссылки, которые есть только внутри JS-меню, `crawl` не видит; если
  важна полнота — используйте `map`.
- Нет решения капчи и встроенного пула прокси. Для жёстких стен нужен
  свой прокси (`--proxy` или [пул сессий](docs/GUIDE.md#session-pools)).
- Нет поиска без ключей (публичные бэкенды его режут); планируется
  self-hosted SearXNG.
- В `firecrawl-json` `statusCode: null` и нет заголовка страницы (движок
  их не отдаёт).

Подробности — в [docs/GUIDE.md](docs/GUIDE.md) (на английском): правила
области обхода, антибот-лестница, пулы сессий, HTTP API, Playwright на
том же движке, модель безопасности.

## Участие

Issues и pull request приветствуются. Перед PR: `cargo test` должен проходить,
новый код не должен добавлять предупреждений `cargo clippy`, заметные изменения — строкой в
[CHANGELOG.md](CHANGELOG.md). ObsCrawl не открывает собственных сетевых
соединений для скрапинга: весь трафик идёт через движок Obscura, и так
должно остаться.

## Благодарности и лицензия

- [Obscura](https://github.com/h4ckf0r0day/obscura) (Apache-2.0) выполняет
  все запросы и рендеринг. ObsCrawl вызывает её бинарник, не изменяя и не
  встраивая его.
- Вдохновлён набором команд и форматом JSON
  [Firecrawl](https://github.com/firecrawl/firecrawl). Код Firecrawl не
  используется, ObsCrawl с Firecrawl не связан («Firecrawl» — товарный знак
  его владельца).
- MIT. См. [LICENSE](LICENSE).
