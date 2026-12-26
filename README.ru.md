# HyprMC

[English](README.md) · **Русский**

![Версия](https://img.shields.io/badge/version-0.1.0--alpha.1-orange)
![Лицензия](https://img.shields.io/badge/license-GPL--3.0-blue)
[![Сборка пакетов](https://github.com/JstexKU/HyprMC/actions/workflows/build-packages.yml/badge.svg)](https://github.com/JstexKU/HyprMC/actions/workflows/build-packages.yml)

**Нативный менеджер мониторов и конфигурации Hyprland, написанный на Rust с использованием GTK4.**

HyprMC объединяет управление расположением мониторов, анализ конфигурации и резервное копирование в графическом интерфейсе и утилите командной строки. Приложение рассчитано на работу с существующей конфигурацией Hyprland и не требует конкретной оболочки рабочего стола или дистрибутива.

> **Альфа-версия:** сохраняйте резервные копии конфигурации и проверяйте сгенерированные правила перед их постоянным применением.

## Возможности

- Визуальное расположение мониторов, настройка разрешения, частоты обновления, масштаба и поворота.
- Временное применение изменений с подтверждением и откатом.
- Синхронизация с текущим состоянием мониторов Hyprland.
- Поиск и анализ конфигурации, включая возможные подключаемые модули и правила мониторов.
- Экспорт правил в Lua и классический формат Hyprland `.conf`.
- Резервное копирование файлов, восстановление и архивирование конфигурации.
- Графический интерфейс и CLI в одном исполняемом файле.

## Установка

Скачайте подходящий пакет из раздела [Releases](https://github.com/JstexKU/HyprMC/releases) после публикации или используйте артефакты сборок из [GitHub Actions](https://github.com/JstexKU/HyprMC/actions/workflows/build-packages.yml).

| Дистрибутив | Архитектура | Пакет |
| --- | --- | --- |
| Arch Linux | x86_64 | `.pkg.tar.zst` |
| Debian 13 | amd64, arm64 | `.deb` |
| Fedora 43 | x86_64, aarch64 | `.rpm` |

Таблица описывает цели CI-сборки, а не гарантированную совместимость. Установка на Arch Linux проверена локально; установка на Debian и Fedora, а также работа на ARM требуют дополнительной проверки. На целевой системе должен быть доступен Hyprland.

В каталоге со скачанным пакетом выполните подходящую команду, заменив пример имени файла на фактическое имя:

```sh
# Arch Linux
sudo pacman -U ./hyprmc-package.pkg.tar.zst

# Debian
sudo apt install ./hyprmc-package.deb

# Fedora
sudo dnf install ./hyprmc-package.rpm
```

## Сборка из исходников

Для сборки необходимы Rust и Cargo, библиотеки разработки GTK4, компилятор C, pkg-config и Git. Для работы необходимы Hyprland (`hyprctl`), GTK4, coreutils, tar и gzip.

```sh
# Arch Linux
sudo pacman -S --needed base-devel git rust gtk4

# Debian 13
sudo apt install build-essential git pkg-config libgtk-4-dev

# Fedora 43
sudo dnf install gcc gcc-c++ git gtk4-devel pkgconf-pkg-config
```

На Debian или Fedora при необходимости установите актуальную стабильную версию Rust.

```sh
git clone https://github.com/JstexKU/HyprMC.git
cd HyprMC
cargo build --release --locked
./target/release/hyprmc gui
```

Пользователи Arch Linux также могут собрать нативный пакет из исходников:

```sh
cd packaging/arch
makepkg -si
```

## Использование

Запускайте приложение от обычного пользователя внутри активной сессии Hyprland. Не запускайте GUI через sudo.

```sh
hyprmc gui
```

Установленный ярлык приложения также запускает графический интерфейс.

### Командная строка

| Команда | Описание |
| --- | --- |
| `hyprmc` | Список мониторов и доступных режимов |
| `hyprmc gui` | Запуск графического интерфейса |
| `hyprmc resolve-config` | Поиск возможных файлов конфигурации |
| `hyprmc inspect FILE` | Анализ файла конфигурации |
| `hyprmc preview-rules` | Предпросмотр правил Lua |
| `hyprmc preview-config lua` | Экспорт текущей конфигурации мониторов в Lua в stdout |
| `hyprmc preview-config conf` | Экспорт текущей конфигурации мониторов в классическом формате conf в stdout |
| `hyprmc backup-create FILE` | Создание резервной копии файла |
| `hyprmc backup-list` | Список резервных копий |
| `hyprmc backup-archive ROOT_CONFIG` | Создание архива конфигурации |
| `hyprmc backup-restore FILENAME --yes` | Восстановление резервной копии |
| `hyprmc backup-delete FILENAME --yes` | Удаление резервной копии |

Пример экспорта правил в отдельный файл для проверки:

```sh
hyprmc preview-config lua > monitor-preview.lua
```

## Конфигурация и безопасность

Hyprland может загружать правила мониторов из нескольких файлов. Правила, загруженные позднее, и сторонние демоны управления мониторами могут переопределять изменения HyprMC. Рекомендуется использовать один основной источник настроек мониторов, например существующий `monitors.lua` или `monitors.conf`.

- Отключайте конфликтующие автоматические менеджеры мониторов, если они переопределяют расположение экранов.
- Проверяйте активную конфигурацию и подключаемые файлы перед заменой.
- Сохраняйте дополнительные параметры мониторов, включая управление цветом и HDR.
- Проверяйте экспорт перед применением: сгенерированные правила не являются полной копией всех настроек Hyprland.

Поиск конфигурации не гарантирует обнаружение всех динамически загружаемых модулей Lua: может потребоваться ручная проверка. HyprMC не заменяет демоны автоматического переключения профилей при подключении мониторов.

## Разработка

```sh
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test --locked
cargo build --release --locked
```

Сообщайте об ошибках через [GitHub Issues](https://github.com/JstexKU/HyprMC/issues). Указывайте дистрибутив, версии Hyprland и HyprMC, шаги воспроизведения и информацию о мониторах (`hyprctl monitors all -j`). Удаляйте личные данные из логов перед публикацией.

## Лицензия

GNU General Public License v3.0 only (GPL-3.0-only). См. [LICENSE](LICENSE).
