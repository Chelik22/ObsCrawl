# ObsCrawl — правила работы для агентов в этой папке

Проект: Rust-CLI `obscrawl` v0.1.0 — краулинг в стиле Firecrawl на движке
Obscura. Полное состояние и чек-лист продолжения — в `HANDOFF.md`
(прочитай первым делом, если пользователь говорит «продолжай»).

## Команды

- Сборка: `cargo build` (быстрая) / `cargo build --release` (lto+strip)
- Тесты: `cargo test` — должны быть зелёными до любого коммита
- Движок: `D:\bin\obscura\obscura.exe` (переопределение: `--engine` или
  переменная `OBSCURA_BIN`). Сетевого стека в ObsCrawl нет и не добавлять —
  весь трафик обязан идти через движок obscura (см. CHANGELOG, решение 0.1.0).

## Соглашения

- Код, комментарии, README, коммиты — английский; общение с пользователем —
  русский, простым языком (он не профессиональный разработчик).
- Не копировать код Firecrawl (AGPL) и код Obscura — только вызовы их
  бинарников. Свои зависимости — MIT/Apache совместимые.
- Каждое заметное изменение — строка в CHANGELOG.md (Keep a Changelog).
- Порт 9222 на этой машине занят Windows (svchost) — Obscura всегда на 9223.
- Плагины `firecrawl-scrape-plugin` и `tavily-search-plugin` в workspace
  DeepSeek Harness (`C:\Users\jasda\Documents\deepseek-harness\default-workspace`)
  НЕ перемещать — на них живые ссылки профиля.

## Публикация

Репо готовит агент, на GitHub заливает пользователь со своего аккаунта.
Название: **ObsCrawl** (firecrawl в имени проекта не использовать — чужой
товарный знак; допускается только фраза «inspired by Firecrawl» в тексте).
