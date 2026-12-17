# Aegis VPN: установщик для Windows и выпуск релиза

Что здесь: `Aegis-VPN-Installer.exe` — маленький «веб-установщик» (около 200 КБ). Он сам скачивает из интернета всё нужное и ставит программу. Собирает его GitHub Actions, вам ничего собирать руками не нужно.

## 1. Создать репозиторий W3kiss/Aegis_VPN и залить проект

1. На github.com нажмите **New repository**, имя `Aegis_VPN`, владелец `W3kiss`. Сделайте его **Public** (иначе установщик не сможет скачать релиз без авторизации). Галочки «Add README / .gitignore» **не ставьте**.
2. Распакуйте проект, откройте терминал в папке проекта (где лежит `package.json`) и выполните:

```bash
# сначала создайте файл .gitignore с содержимым из блока ниже
git init -b main
git add .
git commit -m "Initial commit"
git remote add origin https://github.com/W3kiss/Aegis_VPN.git
git push -u origin main
```

Рекомендуемый `.gitignore` (положите в корень проекта):

```gitignore
node_modules/
.svelte-kit/
build/
dist/
target/
src-tauri/target/
src-tauri/gen/schemas/
src-tauri/resources/*
!src-tauri/resources/README.txt
*.log
.env
.env.*
.DS_Store
```

## 2. Запустить сборку релиза

Вариант А (кнопкой): на GitHub откройте **Actions → Release → Run workflow**, впишите тег (по умолчанию `v0.1.0`) и нажмите зелёную кнопку.

Вариант Б (тегом):

```bash
git tag v0.1.0
git push --tags
```

Сборка занимает 10–20 минут. По окончании на странице **Releases** появятся два файла: `Aegis-VPN-Setup.exe` и `Aegis-VPN-Installer.exe`. Для нового релиза берите новый тег (`v0.1.1` и т. д.).

## 3. Где скачать и что делает установщик

Скачивайте `Aegis-VPN-Installer.exe` со страницы **Releases** репозитория: https://github.com/W3kiss/Aegis_VPN/releases/latest

Запускается от имени администратора (Windows спросит разрешение) и по шагам ставит:

1. **Microsoft WebView2 Runtime** — только если его ещё нет (на Windows 11 обычно уже есть);
2. **Aegis VPN** — скачивает `Aegis-VPN-Setup.exe` из последнего релиза и ставит в `C:\Program Files\Aegis VPN`;
3. **ядро sing-box и wintun** — только если их нет в папке программы (в релизе они уже вшиты, поэтому шаг обычно пропускается).

Нужен интернет. Если что-то не скачалось, появится окно «Повторить / Отмена». Журнал: `%TEMP%\Aegis-VPN-Installer.log`. Повторный запуск = обновление до последнего релиза.

Тихий режим: `Aegis-VPN-Installer.exe /S` (всё по умолчанию), без загрузки ядра: `/NOCORE`.

## 4. Предупреждение SmartScreen

Файлы не имеют платной цифровой подписи, поэтому Windows может показать синее окно «Windows защитила ваш компьютер». Это нормально для неподписанных программ. Нажмите **Подробнее → Выполнить в любом случае**. Скачивайте файл только со своей страницы Releases. Предупреждение исчезнет, если приобрести сертификат подписи кода.

## 5. Пересобрать установщик для другого репозитория

Нужен Linux/WSL с `makensis` (`sudo apt install nsis`). Из папки проекта:

```bash
cd installer
makensis -DAPP_REPO=ВАШ_ЛОГИН/ВАШ_РЕПО -DAPP_ASSET=Aegis-VPN-Setup.exe -DOUT_FILE=$PWD/../dist/Aegis-VPN-Installer.exe aegis-installer.nsi
```

или `APP_REPO=ВАШ_ЛОГИН/ВАШ_РЕПО bash build.sh` (результат: `dist/Aegis-VPN-Installer.exe`). Если картинки установщика нужно перерисовать: `python3 make-assets.py` (нужен Pillow).
