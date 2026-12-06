# contrib/firecrawl-local-shim

*English version: [README.md](README.md)*

Крошечный шим на Rust, который позволяет
[firecrawl-local](https://github.com/firecrawl/firecrawl) использовать
движок [Obscura](https://github.com/h4ckf0r0day/obscura) как браузер для
рендеринга JavaScript вместо Chrome.

`FIRECRAWL_CHROME_PATH` обычно указывает на исполняемый Chromium. Этот шим
— подставной исполняемый файл: он игнорирует chromium-флаги, которые
передаёт firecrawl-local, следит, чтобы процесс `obscura serve --port 9223`
был запущен, печатает строку `DevTools listening on ws://...`, которую ждёт
chromiumoxide, и пропускает CDP-сессию в Obscura.

## Сборка

```bash
cargo build --release
```

## Использование

```bash
# Указать firecrawl-local на шим (пример для Windows)
set FIRECRAWL_CHROME_PATH=D:\bin\obscura\shim\target\release\obscura-chrome.exe
firecrawl-local scrape https://example.com --markdown
```

Примечания:

- Используется порт 9223, потому что 9222 на некоторых машинах занят
  резервом службы Windows; при необходимости поменяйте `PORT` в
  `src/main.rs`.
- Шим обходит сетевой guard firecrawl-local; безопасность обеспечивается
  собственной SSRF-защитой Obscura (адреса приватных сетей отклоняются).
- Chrome вообще не запускается — рендеринг идёт на Rust-движке Obscura с
  V8, за долю памяти Chrome.

Лицензия MIT, как и весь ObsCrawl. Сам Obscura — Apache-2.0, и этот шим его
не модифицирует.
