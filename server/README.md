# Aegis VPN: личный сервер Xray (VLESS + Reality + xtls-rprx-vision)

Комплект для VPS на двоих (`me` и `girlfriend`). Клиент: Happ или любое приложение,
которое импортирует `vless://` ссылки и подписки.

Поддерживается: Ubuntu 22.04 / 24.04, Debian 12, запуск от root.

## Состав

| Файл | Назначение |
|---|---|
| `install.sh` | установка Xray, ключи, конфиг, BBR, ufw, сервис подписок, вывод ссылок и QR |
| `add-user.sh` / `remove-user.sh` | добавить / удалить пользователя (после установки доступны как `aegis-add-user` и `aegis-remove-user`) |
| `aegis-sub.py` + `aegis-sub.service` | сервер подписок (только stdlib Python) |
| `aegis-lib.sh` | общие функции |
| `tests/` | тесты генерации ссылок и сценариев установки |

## Быстрый старт

Скопируйте папку `server/` на VPS (например, `scp -r server root@IP:/root/aegis`) и выполните:

```bash
cd /root/aegis
chmod +x install.sh add-user.sh remove-user.sh
./install.sh
```

Скрипт напечатает для каждого пользователя `vless://` ссылку, адрес подписки и QR-код.
Ссылки также сохраняются в `/root/aegis-clients/<имя>.txt`.

Параметры и переменные окружения (`./install.sh --help`):

```bash
./install.sh --no-sub                      # без сервера подписок
./install.sh --force                       # сгенерировать ВСЕ ключи/UUID заново (старые ссылки перестанут работать)
./install.sh --no-firewall                 # не трогать ufw
XRAY_PORT=8443 ./install.sh                # другой порт Xray (по умолчанию 443)
REALITY_DEST=www.apple.com:443 ./install.sh        # маскировочный сайт (serverNames берётся из него)
REALITY_SERVER_NAMES=www.apple.com,apple.com REALITY_DEST=www.apple.com:443 ./install.sh
SERVER_IP=203.0.113.7 ./install.sh         # если автоопределение IP не сработало (можно указать домен)
SUB_PORT=2096 ./install.sh                 # порт подписок (по умолчанию 2096)
SSH_PORT=2222 EXTRA_TCP_PORTS="80" ./install.sh
DRY_RUN=1 ./install.sh                     # только показать, что будет сделано
```

Повторный запуск безопасен: ключи, UUID и токены сохраняются в `/etc/aegis/state.json`
(права 600) и не меняются без `--force`. `config.json` при повторном запуске пересобирается
из этого state-файла.

Выбор `REALITY_DEST`: сайт должен быть доступен с сервера по TLS 1.3 и HTTP/2, не за Cloudflare-прокси
по возможности и желательно крупный и "скучный" (microsoft, apple и т. п.).

## Что делает установка

- ставит `curl jq unzip openssl python3 qrencode ufw` и Xray-core через официальный
  [XTLS/Xray-install](https://github.com/XTLS/Xray-install) (он сам проверяет контрольную сумму архива);
- генерирует x25519 ключи, по одному shortId и UUID на пользователя, токены подписки (48 символов);
- пишет `/usr/local/etc/xray/config.json`: inbound VLESS на порту 443, Reality, flow `xtls-rprx-vision`,
  sniffing, outbound `direct`, `block`, блокировка приватных IP и BitTorrent;
- включает BBR (`/etc/sysctl.d/99-aegis-bbr.conf`);
- настраивает ufw: сначала разрешает порт(ы) sshd (определяются автоматически, плюс порт текущей SSH-сессии),
  порт Xray и порт подписок, и только потом включает ufw;
- запускает `xray` и `aegis-sub` (systemd, отдельный пользователь `aegis`, sandbox-опции).

## Открыть порт у провайдера (обязательно)

Фаервол на самом сервере (ufw) настроен скриптом, но у многих провайдеров есть ещё внешний
фаервол или Security Group. В панели VPS (раздел вроде "Firewall", "Security Groups",
"Сетевые правила", "Cloud Firewall") добавьте входящие правила:

- TCP `443` (или ваш `XRAY_PORT`), источник `0.0.0.0/0`;
- TCP `2096` (или `SUB_PORT`), только если используете подписки;
- TCP порт SSH должен остаться открытым.

Протокол именно TCP, UDP не нужен.

## Импорт в Happ

Вариант A, по ссылке или QR:
1. Откройте `/root/aegis-clients/me.txt` (`cat`) и скопируйте строку `vless://...`.
2. В Happ нажмите "+" и выберите вставку из буфера обмена или сканирование QR-кода
   (QR выводится в терминале при установке; на сервере можно повторить: `qrencode -t ANSIUTF8 < /root/aegis-clients/me.txt`).

Вариант B, по подписке:
1. Скопируйте URL вида `http://IP:2096/sub/<токен>` из того же файла.
2. В Happ добавьте подписку по URL. Профиль подтянется сам, обновляется каждые 12 часов.

Название пункта меню зависит от версии приложения. Приложения вроде v2rayNG, Hiddify, Streisand,
Shadowrocket импортируют те же ссылки.

## Пользователи

```bash
aegis-add-user alice          # или ./add-user.sh alice
aegis-remove-user alice
```

Имя: `^[A-Za-z0-9_-]{1,32}$`. Дубликаты отклоняются. Конфиг сначала проверяется
`xray run -test -config`, затем применяется; если проверка или перезапуск не удались, прежний конфиг
восстанавливается (копии в `/etc/aegis/backups/`, хранятся 5 последних). Последнего пользователя удалить нельзя.
Удалённый пользователь теряет доступ сразу, его токен подписки перестаёт работать.

## Проверка и логи

```bash
systemctl status xray
journalctl -u xray -n 100 --no-pager
journalctl -u xray -f
/usr/local/bin/xray run -test -config /usr/local/etc/xray/config.json
ss -tlnp | grep -E ':443|:2096'
systemctl status aegis-sub
journalctl -u aegis-sub -n 50 --no-pager     # токены в логах маскируются
sysctl net.ipv4.tcp_congestion_control       # ожидается bbr
ufw status verbose
```

## Подписки по HTTP: предупреждение

Сервер подписок отдаёт данные по обычному HTTP (без TLS), на отдельном порту, не на 443.
Это значит:

- всё, что видит сеть по пути (провайдер, Wi-Fi, DPI), может прочитать содержимое подписки:
  UUID, публичный ключ и shortId. С ними посторонний сможет пользоваться вашим VPN;
- сам порт подписок не защищён Reality и отличается от обычного сайта, то есть демаскирует сервер.

Что с этим делать:
- принять риск (для двух человек и периодической синхронизации это часто допустимо);
- импортировать подписку один раз и отключить: `systemctl disable --now aegis-sub` и закрыть порт
  (`ufw delete allow 2096/tcp`), либо установить сразу с `--no-sub` и использовать только ссылки/QR;
- импортировать подписку только из доверенной сети, а не из публичного Wi-Fi;
- при наличии домена поставить перед `aegis-sub` HTTPS-реверс-прокси (Caddy/nginx) на отдельном порту,
  а `aegis-sub` ограничить на `127.0.0.1` (правка `--bind` в `/etc/systemd/system/aegis-sub.service`).

Если токен подписки утёк: `./install.sh --force` (меняет всё) или удалите и заново создайте пользователя.

## Решение проблем

| Симптом | Что проверить |
|---|---|
| Клиент не подключается, таймаут | порт открыт в панели провайдера (TCP); `ss -tlnp \| grep xray`; `ufw status`; верный `SERVER_IP` в ссылке |
| Подключается, но нет интернета | `journalctl -u xray -f`; `REALITY_DEST` доступен с сервера: `curl -I https://www.microsoft.com`; время на сервере (`timedatectl`) и на телефоне |
| `xray` не стартует | `journalctl -u xray -n 50`; порт занят другим сервисом (nginx/apache на 443): остановите его или поставьте `XRAY_PORT=8443` |
| Ссылка работает у одного, у другого нет | у каждого пользователя свой UUID и shortId, не делитесь ссылками; проверьте `cat /root/aegis-clients/<имя>.txt` |
| Подписка не открывается | `systemctl status aegis-sub`; порт `SUB_PORT` в панели провайдера; `curl -i http://IP:2096/sub/<токен>` |
| Медленно | `sysctl net.ipv4.tcp_congestion_control` (на OpenVZ/LXC BBR может быть недоступен), попробуйте другой `REALITY_DEST` |
| IP не определился | `SERVER_IP=<ip> ./install.sh` |
| Всё сломалось после правки конфига | бэкапы в `/etc/aegis/backups/`, либо `./install.sh` пересоберёт конфиг из state |

Тесты (на любой машине с `bash`, `jq`, `python3`): `python3 -I tests/test_links.py` и `bash tests/test_scripts.sh`.

## Безопасность

- Рекомендуется отключить вход по паролю в SSH и использовать ключи. Скрипт этого НЕ делает сам.
  Сначала убедитесь, что вход по ключу работает (в отдельной сессии), затем в `/etc/ssh/sshd_config`
  (или `/etc/ssh/sshd_config.d/*.conf`) поставьте `PasswordAuthentication no` и `PermitRootLogin prohibit-password`,
  проверьте `sshd -t` и выполните `systemctl reload ssh`.
- Держите систему обновлённой (`unattended-upgrades`), Xray обновляется повторным запуском официального
  установщика: `XRAY_VERSION=<версия> ./install.sh` либо `bash -c "$(curl -L https://github.com/XTLS/Xray-install/raw/main/install-release.sh)" @ install`.
- `/etc/aegis/state.json` содержит приватный ключ Reality (права 600), файлы клиентов в `/root/aegis-clients` (600). Не публикуйте их.
- BitTorrent и приватные диапазоны IP заблокированы на уровне маршрутизации Xray.
- Ограничьте SSH по IP или поставьте `fail2ban`, если порт SSH открыт всему интернету.
