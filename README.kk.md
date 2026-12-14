# ObsCrawl

[![crates.io](https://img.shields.io/crates/v/obscrawl.svg)](https://crates.io/crates/obscrawl)
[![CI](https://github.com/Chelik22/ObsCrawl/actions/workflows/ci.yml/badge.svg)](https://github.com/Chelik22/ObsCrawl/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)

**Сайттарды LLM үшін таза Markdown-ға айналдырады: жергілікті түрде, Chromium-сыз.**

<p align="center">🇬🇧 <a href="README.md">English</a> · 🇷🇺 <a href="README.ru.md">Русский</a> · 🇰🇿 <a href="README.kk.md">Қазақша</a></p>

<p align="center"><img src="docs/demo.gif" alt="obscrawl crawl: сайт Markdown файлдары бар қалтаға айналады" width="760"></p>

ObsCrawl — сайттарды аралап шығуға арналған CLI және MCP-сервер. Ол
[Obscura](https://github.com/h4ckf0r0day/obscura) негізінде жасалған:
бұл Rust тілінде жазылған, ішінде V8 қозғалтқышы бар headless-браузер.
Obscura JavaScript-ті орындайды, ал ObsCrawl сайтты толық жинау үшін
қажеттінің бәрін қосады: аралау кезегі, `robots.txt`, сайт карталары,
Markdown-ға шығару, өзгерістерді бақылау, антибот бітеуіштерінде қайта
сұрау, PDF-ке экспорттау және AI-агенттерге арналған құралдар.

```bash
obscrawl crawl https://docs.example.com --limit 200 --out docs-md
# -> docs-md/*.md (әр бетке бір файл) + index.json
```

- **Жеңіл.** JavaScript-ті бар бетке 43 МБ жедел жады жұмсайды, ал
  Chrome негізіндегі құралдар 550+ МБ алады. 10–20 воркер шағын VPS-ке
  сыяды.
- **Жергілікті.** Аккаунт, кілт, бұлт қажет емес. Лицензия — MIT.
- **Агенттерге дайын.** `obscrawl mcp` Claude Code, Cursor және кез
  келген MCP-клиентке қосылады; `obscrawl serve` дәл сол құралдарды
  өзінің HTTP API-і арқылы береді.
- **Firecrawl-мен үйлесімді шығыс.** `--format firecrawl-json` жауапты
  Firecrawl v1 пішімінде қайтарады (`success`, `data.markdown`,
  `data.metadata`). Сондықтан Firecrawl жауаптарын талдайтын код
  ObsCrawl шығысын өзгеріссіз оқиды. Әдепкі бойынша — қарапайым Markdown.

## Орнату

**Ең оңай жолы: іске қосуға дайын бір архив.** Ішінде `obscrawl` (~3 МБ)
және Obscura қозғалтқышы (~80 МБ) бар. Өз жүйеңізге арналған архивті
жүктеп алып, ашыңыз да, `obscrawl doctor` командасын іске қосыңыз.

| Жүйе | Жүктеу |
|---|---|
| Windows | [obscrawl-windows-x64.zip](https://github.com/Chelik22/ObsCrawl/releases/latest/download/obscrawl-windows-x64.zip) |
| macOS, Apple чипі (M1–M4) | [obscrawl-macos-apple-silicon.tar.gz](https://github.com/Chelik22/ObsCrawl/releases/latest/download/obscrawl-macos-apple-silicon.tar.gz) |
| macOS, Intel | [obscrawl-macos-intel.tar.gz](https://github.com/Chelik22/ObsCrawl/releases/latest/download/obscrawl-macos-intel.tar.gz) |
| Linux | [obscrawl-linux-x64.tar.gz](https://github.com/Chelik22/ObsCrawl/releases/latest/download/obscrawl-linux-x64.tar.gz) |
| ARM-дағы Linux (Raspberry Pi, ARM серверлері) | [obscrawl-linux-arm64.tar.gz](https://github.com/Chelik22/ObsCrawl/releases/latest/download/obscrawl-linux-arm64.tar.gz) |

**Немесе өзіңіз жинаңыз:**

1. `cargo install obscrawl` (Rust 1.80+), немесе репозиторийді клондап,
   `cargo install --path .` орындаңыз.
2. **Obscura қозғалтқышы** — өз ОЖ-ңызға арналған `-stealth` архивін
   [Obscura релиздерінен](https://github.com/h4ckf0r0day/obscura/releases)
   алыңыз (v0.2.8+). Бір архив қалыпты режимді де, stealth режимін де
   қамтиды.
3. `obscura` файлын `obscrawl` жанына немесе `PATH` ішіне салыңыз, не
   болмаса `OBSCURA_BIN=/жол/obscura` айнымалысын орнатыңыз. Тексеру:

```bash
obscrawl doctor
```

## Жылдам бастау

```bash
# Бір бет -> Markdown (JavaScript орындалады)
obscrawl fetch https://quotes.toscrape.com/js/

# Тек мақала мәтіні, Firecrawl v1 пішіміндегі JSON
obscrawl fetch https://example.com/post --main-content --format firecrawl-json

# Сайт бөлімі -> .md файлдар қалтасы + index.json
obscrawl crawl https://quotes.toscrape.com --limit 50 --out my-out

# Қалтаны RAG үшін zip-ке буып-түю
obscrawl pack my-out --out my-site.zip

# Сайттың барлық URL-дері (sitemap.xml + басты беттегі сілтемелер)
obscrawl map https://quotes.toscrape.com

# Скриншот, PDF, llms.txt
obscrawl screenshot https://example.com -o page.png
obscrawl pdf https://example.com -o page.pdf
obscrawl llms https://example.com --output llms.txt

# Cookie-баннерді жабу, төмен айналдыру, скриншот түсіру
obscrawl act https://example.com \
  --action "click:#cookie-accept" --action "wait:500" \
  --action "scroll:bottom" --screenshot after.png
```

## AI-агенттер үшін (MCP)

```json
{
  "mcpServers": {
    "obscrawl": { "command": "obscrawl", "args": ["mcp"] }
  }
}
```

Құралдар: `fetch`, `scrape`, `crawl`, `map`, `screenshot`, `act`. Сондай-ақ
[Agent Skill](skills/obscrawl/SKILL.md) бар
(`npx skills add Chelik22/ObsCrawl --skill obscrawl -a <агентіңіз>`) және
құралдарды өздері орнататын агенттерге арналған нұсқаулық:
[INSTALL-FOR-AI-AGENTS.md](INSTALL-FOR-AI-AGENTS.md).

## Бенчмарктар

Windows 11, нақты сайттар, 07.12.2026. `obscrawl` (Obscura 0.2.8) және
Chrome-мен жұмыс істейтін `firecrawl-local` 0.1.1. Бүкіл процестер
ағашының жедел жадының ең жоғары мәні.

![Жадының ең жоғары мәні және уақыт: ObsCrawl және firecrawl-local + Chrome](docs/benchmarks.png)

| Тапсырма | ObsCrawl | firecrawl-local + Chrome |
|---|---|---|
| Hacker News, басты бет | 2,1 с, 43 МБ | 3,0 с, 552 МБ |
| Википедия мақаласы | 2,7 с, 115 МБ | 3,1 с, 613 МБ |
| GitHub Trending | 4,0 с, 129 МБ | **3,5 с**, 663 МБ |
| Habr лентасы (ауыр JS) | 10,4 с, 250 МБ | екі рет уақыты бітті (ең жоғары 1,1 ГБ) |
| Аралау, 20 бет, 10 воркер | 9,5 с, 384 МБ | 12,4 с, 871 МБ |

Бұл зертханалық өлшем емес: бір компьютер, нақты сайттар. GitHub-та
Chrome навигация есебінен жылдамырақ, ал серверде дайындалған беттерде
браузерсіз қарапайым HTTP-сұрау екеуінен де озады. Әдістеме, CSV және
жеңілген жағдайлар: [BENCHMARKS.md](BENCHMARKS.md).

## Салыстыру

| | ObsCrawl | crawl4ai | Firecrawl (self-hosted) | Jina Reader API | Тек Obscura |
|---|---|---|---|---|---|
| Орнату | 2 бинарник | Python + Playwright + Chromium | Docker-стек (API, воркерлер, Redis, Playwright) | қажет емес (бұлт) | 1 бинарник |
| Браузер | Obscura (Rust + V8) | Chromium | Chromium | Chromium (олардың серверлерінде) | Obscura |
| JS бар бетке жады | ондаған МБ | жүздеген МБ | жүздеген МБ | — | ондаған МБ |
| Сайтты аралау, robots, sitemap | иә | иә | иә | тек беттер | жоқ |
| MCP-сервер | иә | иә (Docker-сервер) | иә (бөлек пакет) | иә | иә (бет деңгейінде) |
| LLM арқылы деректер алу | жоқ | иә | иә | жоқ | жоқ |
| Деректер компьютерден шығады | жоқ | жоқ | жоқ | иә | жоқ |
| Лицензия | MIT | Apache-2.0 негізінде | AGPL-3.0 | бұлттық сервис | Apache-2.0 |

Егер LLM арқылы деректер алу кірістірілген болуы керек болса және
Chromium сізге кедергі болмаса, **crawl4ai** немесе **Firecrawl**
таңдаңыз. Қарапайым жабдықта JS-сайттардан Markdown алатын шағын,
скриптпен басқарылатын, толығымен жергілікті құрал керек болса,
**ObsCrawl** таңдаңыз.

## Командалар

Жаһандық жалау: `--engine <жол>` (`-e`). Барлық жалаулар:
`obscrawl <команда> --help`.

| Команда | Не істейді | Негізгі жалаулар |
|---|---|---|
| `fetch <url>` | Бір бетті Markdown / HTML / мәтін / сілтемелер / JSON түрінде алады | `--format markdown\|html\|text\|links\|assets\|original\|firecrawl-json`, `--main-content`, `--selector <css>`, `--eval <js>`, `--extract contacts`, `--wait <с>`, `--output <файл>` |
| `scrape <url>...` | Көп URL-ді параллель өңдейді | `--concurrency 10`, `--format` |
| `crawl <url>` | Сайтты енімен аралап, `.md` + `index.json` жасайды | `--limit 100`, `--max-depth 3`, `--concurrency 6`, `--delay 250`, `--include/--exclude <regex>`, `--entire-domain`, `--follow <css>`, `--sessions <файл>`, `--no-track-changes`, `--ignore-robots` |
| `map <url>` | Sitemap пен басты бет сілтемелерінен URL тізімі | `--limit 500`, `--search <мәтін>` |
| `screenshot <url>` | Бүкіл беттің PNG суреті | `-o screenshot.png` |
| `pdf <url>` | Браузер дайындаған PDF | `-o page.pdf` |
| `act <url>` | Бір сессияда басу / айналдыру / күту / JS | `--action ...` (қайталанады), `--screenshot <png>` |
| `llms <url>` | Сайт үшін `llms.txt` жасайды | `--limit 20`, `--output llms.txt` |
| `pack <қалта>` | Аралау нәтижесін RAG үшін zip-ке буады | `--out obscrawl-pack.zip` |
| `mcp` | stdio арқылы MCP-сервер | — |
| `serve` | Сол құралдармен жергілікті HTTP API | `--port 8090`, `--allow-remote` |
| `doctor` | Қай қозғалтқыш қолданылатынын және оның нұсқасын көрсетеді | — |

fetch, scrape, crawl, screenshot, pdf, act командаларындағы желілік
жалаулар: `--stealth`, `--proxy <url>`, `--user-agent <ua>`,
`--timezone <tz>` (тек Linux), `--timeout <с>`. `fetch` пен `crawl`
бұғатталған немесе бос беттерді өздері қайта сұрайды: алдымен қарапайым
сұрау, содан кейін stealth, содан кейін ұзағырақ күтумен stealth.

## Шектеулер туралы шынын айтсақ

- Тек JS-мәзір ішінде ғана бар сілтемелерді `crawl` көрмейді; толықтық
  маңызды болса, `map` қолданыңыз.
- Капчаны шешу және кірістірілген прокси пулы жоқ. Қатаң қорғанысы бар
  сайттар үшін өз проксиіңіз керек (`--proxy` немесе
  [сессиялар пулы](docs/GUIDE.md#session-pools)).
- Кілтсіз іздеу жоқ (жария бэкендтер оны шектейді); өз серверіңіздегі
  SearXNG жоспарда бар.
- `firecrawl-json` ішінде `statusCode: null` және бет тақырыбы жоқ
  (қозғалтқыш оларды бермейді).

Толығырақ — [docs/GUIDE.md](docs/GUIDE.md) (ағылшынша): аралау аясының
ережелері, антибот сатысы, сессиялар пулы, HTTP API, сол қозғалтқыштағы
Playwright, қауіпсіздік моделі.

## Қатысу

Issues және pull request-терге қуаныштымыз. PR алдында: `cargo test`
өтуі керек, жаңа код `cargo clippy` ескертулерін қоспауы керек, ал
елеулі өзгерістер [CHANGELOG.md](CHANGELOG.md) ішіне бір жолмен
жазылады. ObsCrawl скрапинг үшін өз желілік қосылымдарын ашпайды:
барлық трафик Obscura қозғалтқышы арқылы өтеді және солай қалуы керек.

## Алғыс және лицензия

- [Obscura](https://github.com/h4ckf0r0day/obscura) (Apache-2.0) барлық
  сұраулар мен рендерингті орындайды. ObsCrawl оның бинарнигін
  өзгертпей және ішіне кірістірмей шақырады.
- [Firecrawl](https://github.com/firecrawl/firecrawl) командалар жиыны
  мен JSON пішімінен шабыт алған. Firecrawl коды қолданылмайды, ObsCrawl
  Firecrawl-мен байланысты емес («Firecrawl» — иесінің тауар белгісі).
- MIT. Қараңыз: [LICENSE](LICENSE).
