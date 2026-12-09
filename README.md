# jumpyball-decomp

Порт игры JumpyBall (Windows Mobile / Pocket PC, экран 240x320) на C89.
Хост-слой сменный: SDL2 (Windows, Linux, Android) или нативный Win32 API
(Windows и Windows CE, GDI + waveOut, вообще без SDL2).

Логика восстановлена реверс-инжинирингом оригинальных `JumpyBall.exe` и `hss.dll`.
Код порта - собственный; из оригинальной поставки в репозиторий входят только
ассеты (`BITMAP`, `Sounds`, `Musics`), без бинарников и декомпилированных
исходников.

## Готовые сборки

### Мультиплеер

Классические сетевые гонки доступны в [предрелизе 1.4.1](https://github.com/Katamaran21/jumpyball-decomp/releases/tag/v1.4.1-multiplayer),
а не в релизе с отметкой Latest. Скачайте клиент для своей платформы:

| Платформа | Скачать | Что нужно для запуска |
| --- | --- | --- |
| Windows x64 | [ZIP](https://github.com/Katamaran21/jumpyball-decomp/releases/download/v1.4.1-multiplayer/jumpyball-multiplayer-windows-x64.zip) | Распаковать и открыть `jumpyball-windows-multiplayer.exe`. В архиве также есть сервер. |
| Windows ARM64 | [ZIP](https://github.com/Katamaran21/jumpyball-decomp/releases/download/v1.4.1-multiplayer/jumpyball-multiplayer-windows-arm64.zip) | Распаковать и открыть `jumpyball-windows-multiplayer.exe`. |
| Linux x64 | [tar.gz](https://github.com/Katamaran21/jumpyball-decomp/releases/download/v1.4.1-multiplayer/jumpyball-multiplayer-linux-x86_64.tar.gz) | Распаковать и запустить `./jumpyball-multiplayer`. Нужен SDL2. |
| Linux ARM64 | [tar.gz](https://github.com/Katamaran21/jumpyball-decomp/releases/download/v1.4.1-multiplayer/jumpyball-multiplayer-linux-arm64.tar.gz) | Распаковать и запустить `./jumpyball-multiplayer`. Нужен SDL2. |
| Android 5.0+ | [APK](https://github.com/Katamaran21/jumpyball-decomp/releases/download/v1.4.1-multiplayer/jumpyball-multiplayer-android.apk) | Установить отдельное приложение **JumpyBall Multiplayer**. |

Выберите **Online** в главном меню, чтобы войти в публичную комнату по UDP.
Игрокам не нужно устанавливать Playit или запускать сервер. См. [подключение и настройку сервера](#сетевые-гонки).

### Консольные и 3D-порты

[Релиз портов](https://github.com/Katamaran21/jumpyball-decomp/releases/tag/v1.3-ports)
содержит ROM для консолей, JumpyBall 3D для Windows, Linux, Android и браузера,
а также HTML-версию для Kindle 4. Инструкции для классической и 3D-версии
на Rust находятся в [rust/README.md](rust/README.md).

| Платформа | ROM | Запуск |
| --- | --- | --- |
| Game Boy Advance | [jumpyball.gba](https://github.com/Katamaran21/jumpyball-decomp/releases/download/v1.3-ports/jumpyball.gba) | mGBA, игра 240×160 |
| Sega 32X | [jumpyball.32x](https://github.com/Katamaran21/jumpyball-decomp/releases/download/v1.3-ports/jumpyball.32x) | ares или PicoDrive, 320×240 PAL / 320×224 NTSC |
| Nintendo DS | [Обычная](https://github.com/Katamaran21/jumpyball-decomp/releases/download/v1.3-ports/jumpyball.nds) / [3D](https://github.com/Katamaran21/jumpyball-decomp/releases/download/v1.3-ports/jumpyball-3d.nds) | melonDS |
| Nintendo 64 | [Псевдо-3D](https://github.com/Katamaran21/jumpyball-decomp/releases/download/v1.3-ports/jumpyball-n64.z64) / [3D](https://github.com/Katamaran21/jumpyball-decomp/releases/download/v1.3-ports/jumpyball-3d-n64.z64) | Gopher64 |

Ресурсы уже встроены во все ROM. Распаковывать ассеты рядом с ними не нужно.

## Что реализовано

- Псевдо-3D трасса с построчной проекцией, пять тем оформления
- Физика мяча, прыжок (в том числе автопрыжок), респавн
- Уровни, разблокировка, таймер и HUD оригинальным шрифтом
- Меню: главное, выбор уровня, настройки, «о программе»
- Настройка управления: мастер переназначения шести клавиш с сохранением в
  `keys.cfg`
- Звук: WAV-эффекты и музыка `.tkm` (4-канальный ProTracker `M.K.`)
  собственным плеером в `jb_mod.c` / `jb_mod_effects.c`

## Сборка

Код - ANSI C (C89). Нужен компилятор C и, для бэкенда по умолчанию, SDL2.

### CMake (Windows, Linux, куда угодно)

```
cmake -S . -B build-cmake -DCMAKE_BUILD_TYPE=Release
cmake --build build-cmake
```

SDL2 ищется тремя способами по очереди: `find_package(SDL2 CONFIG)`,
`find_package(SDL2)`, затем `pkg-config sdl2`. Если SDL2 лежит в нестандартном
месте, передайте `-DCMAKE_PREFIX_PATH=<префикс sdl2>`; для vcpkg -
`-DCMAKE_TOOLCHAIN_FILE=<vcpkg>/scripts/buildsystems/vcpkg.cmake`.
`BITMAP`, `Sounds` и `Musics` копируются рядом с бинарником после сборки
(отключается `-DJUMPYBALL_COPY_ASSETS=OFF`).

На этой машине конфигурация с готовыми путями лежит в `build-cmake.cmd`.

### Проверка на строгий C89

`tools\c89check.cmd` прогоняет все `.c` через clang (тот, что идёт с Visual
Studio Build Tools) с `-std=c89 -pedantic-errors -Wall`. Компоновки нет - это
проверка того, что код не опирается на расширения MSVC и соберётся другим
компилятором, в том числе gcc/clang под Linux.

`jb_platform_win32.c` и `jb_audio_win32.c` из этой проверки исключены: они
тянут `windows.h`, а заголовки SDK сами по себе не C89 (`inline`, `long long`,
безымянные union), так что `-pedantic-errors` срабатывает внутри SDK, не
доходя до нашего кода. Сам код этих двух файлов - тот же C89.

### MSVC напрямую

Пути к MSVC и SDL2 заданы в начале `build.cmd`:

```
set VCVARS=D:\VS\BuildTools\VC\Auxiliary\Build\vcvars32.bat
set SDL=D:\vcpkg\installed\x86-windows
```

Поправьте их под свою машину и запустите:

```
build.cmd
```

Результат - `build\jumpyball.exe` вместе с `SDL2.dll` и ассетами.

### Нативный Windows / Windows CE (без SDL2)

Весь платформенно-зависимый код сходится в одном заголовке `jb_platform.h`,
поэтому кроме SDL2-бэкенда есть второй, нативный: `jb_platform_win32.c` (окно,
ввод и вывод кадра через GDI) и `jb_audio_win32.c` (звук через waveOut). SDL2
при этом не нужен вообще - линкуются только `gdi32`, `user32` и `winmm`.
Выбирается опцией `-DJUMPYBALL_BACKEND=win32` (по умолчанию `sdl2`):

```
cmake -S . -B build-win32 -DCMAKE_BUILD_TYPE=Release -DJUMPYBALL_BACKEND=win32
cmake --build build-win32 --config Release
```

Кадр рисуется в DIB-секцию 16bpp RGB565 (`CreateDIBSection` с `BI_BITFIELDS`,
сверху вниз) и выводится в окно через `BitBlt`, а при масштабе больше 1 -
`StretchBlt`. Это тот же путь, что у оригинала через GAPI, только буфер отдаёт
GDI, а не драйвер экрана. Звук - четыре голоса WAV и музыка `.tkm`, смешанные
своим микшером и отданные в waveOut отдельным потоком-кормильцем; свой разбор
RIFF заменяет `SDL_LoadWAV`.

Кросс-сборка с Linux - mingw-w64:

```
sudo apt-get install gcc-mingw-w64-i686
sh tools/build_win32.sh
```

Для 64 бит - `MINGW_PREFIX=x86_64-w64-mingw32 sh tools/build_win32.sh`. Скрипт
зовёт CMake с `tools/toolchain-mingw-w64.cmake`; результат -
`build-win32/jumpyball.exe`, запускается и под Wine.

#### Windows CE

Для Windows CE нативный бэкенд - единственный вариант: SDL2 под CE нет.
Собирается cegcc / mingw32ce:

```
CEGCC=/opt/mingw32ce TARGET=arm-mingw32ce sh tools/build_wince.sh
```

`TARGET` - `arm-mingw32ce` или `i386-mingw32ce`. Готовый каталог `build-wince/`
копируется на устройство целиком (например в `\Program Files\JumpyBall`): игра
ищет `BITMAP` / `Sounds` / `Musics` рядом с собой. Из зависимостей у неё только
`coredll.dll`.

Отличия ветки CE собраны под макросом `JB_WINCE` (`jb_platform.h`):

- окно всегда во весь экран (`WS_POPUP`), масштаб подбирается автоматически;
  панель задач и кнопка SIP убираются через `SHFullScreen`, который берётся из
  `aygshell.dll` динамически - на образах без неё игра просто работает как есть
- у CE только широкий API, поэтому все вызовы в бэкенде - `...W`, а узкие
  строки расширяются на входе; в путях `/` заменяется на `\`
- у CE нет окружения процесса и `getenv` в coredll, поэтому переменная
  `JUMPYBALL_ASSETS` там не читается
- собирается как `gnu89`, а не строгий `c89`: `inline` используется в
  `kfuncs.h` самой cegcc

### Android (APK)

`tools/android_prepare.sh` собирает дерево Gradle в `build-android/`: скачивает
исходники SDL2 `release-2.32.10`, раскладывает шаблон `android-project`,
копирует в него `jb_*.c` / `jb_*.h` и ассеты в `app/src/main/assets`. Нужны JDK
17 и Android SDK с NDK (путь берётся из `ANDROID_NDK_HOME` / `ANDROID_NDK_ROOT`).

```
sh tools/android_prepare.sh
cd build-android && ./gradlew assembleDebug
```

Готовый APK - `build-android/app/build/outputs/apk/debug/app-debug.apk`,
универсальный: в одном файле лежат ABI `armeabi-v7a`, `arm64-v8a`, `x86`,
`x86_64`; minSdk 21, ориентация портретная.
Ассеты читаются прямо из APK через `SDL_RWops`, а `keys.cfg` пишется во
внутреннюю память приложения.

### Game Boy Advance

У GBA нет ни SDL2, ни файловой системы, поэтому здесь свой нативный бэкенд
(`jb_platform_gba.c`) и ассеты всегда вшиты в ROM (`JB_EMBED`,
`tools/gen_embed.py` -> `jb_embed_data.c`). Собирается devkitARM:

```
sh tools/build_gba.sh
```

Результат - `build-gba/jumpyball.gba`, самодостаточный: грузится в эмулятор
(mGBA) или прошивается на картридж. По умолчанию тулчейн ищется в
`/opt/devkitpro`; переопределяется через `DEVKITARM` / `DEVKITPRO`.

В игре трасса рисуется на весь экран 240×160 в Mode 3 без масштабирования.
Меню рисуется в 120×160 и отображается по центру. Управление: крестовина —
движение, `A` — прыжок и подтверждение, `START` — меню.

Музыка и звуковые эффекты воспроизводятся через DirectSound GBA.

### Amazon Kindle 4

Пошаговая монохромная версия для экспериментального браузера Kindle 4
(2011, без сенсорного экрана). Все три оригинальные трассы и спрайт мяча
встроены в один HTML-файл. Нужен JavaScript; WebAssembly, Canvas и звук не используются.

```powershell
py -3 tools/build_kindle.py
py -3 -m http.server 8000 --directory dist/kindle
```

Сборка создаёт `dist/kindle/index.html`. На ПК его можно открыть как файл.
На Kindle подключитесь к той же Wi-Fi-сети, откройте **Experimental Browser**
и перейдите на `http://<локальный-IP-компьютера>:8000/` (адрес IPv4 можно
узнать через `ipconfig`). Если мешает брандмауэр, разрешите Python доступ
только для частной сети. Перенос HTML в библиотеку Kindle игру не запускает.

Крестовиной выберите ссылку и нажмите центральную кнопку. «Вперёд» катит мяч
до края, а следующий ход вперёд в разрыв возвращает к последнему чекпоинту.
Для прыжка выберите «Прыжок», укажите полосу посадки ссылками «Влево»/«Вправо»
и нажмите «Подтвердить». Проходимость трасс проверяется командой
`node --test kindle/test.js` после сборки. На реальном Kindle версия не проверялась.

### Nintendo DS

Нужны BlocksDS (`blocksds-toolchain` в Wonderful Toolchain), Python 3 и POSIX-оболочка:

```sh
sh tools/build_nds.sh
```

Если SDK установлен не по умолчанию, задайте `WONDERFUL_TOOLCHAIN` и при
необходимости `BLOCKSDS` (путь к `core`). Результат — `build-nds/jumpyball.nds`;
все ресурсы, музыка и эффекты уже внутри ROM. Для проверки откройте его в melonDS.

В игре весь кадр 240×320 масштабируется на оба экрана без обрезки: дальняя
часть трассы сверху, ближняя часть и шар снизу. Два экрана по 256×192 дают
единое поле 256×384. В melonDS выберите вертикальную раскладку без зазора.
В меню нижний экран по-прежнему показывает подсказку по кнопкам.
Крестовина — движение и навигация, `A` — прыжок и подтверждение, `START` — меню.
Сенсорный экран не используется; переназначение кнопок действует до перезапуска.

Для отдельной версии с аппаратным 3D используйте `JB_NDS_3D=1 sh tools/build_nds.sh`.
Откройте `build-nds-3d/jumpyball-3d.nds` в melonDS: трасса с оригинальными
текстурами и объёмным шаром отображается на верхнем экране, карта ближайших
плиток — на нижнем. Обычная двухэкранная версия при этом не меняется.

### Nintendo 64

Нужны libdragon с MIPS-компилятором и утилитами SDK, Python 3 и POSIX-оболочка:

```sh
N64_INST=/opt/libdragon sh tools/build_n64.sh
```

Обе сборки работают в 320×240 с музыкой и эффектами внутри ROM:

- `build-n64/jumpyball-n64.z64` — оригинальная псевдо-3D проекция в портретной области.
- `build-n64/jumpyball-3d-n64.z64` — полноэкранная 3D-трасса с текстурами оригинала,
  аппаратным Z-буфером и коррекцией перспективы на RDP.

Для запуска подойдёт Gopher64. Крестовина или стик — движение, `A` — прыжок
и подтверждение, `START` — меню.

### Sega 32X

Нужны MarsDev с компиляторами `m68k-elf` и `sh-elf` (с Newlib для SH-2),
Python 3 и POSIX-оболочка. Укажите также путь к 2-КиБ BIOS главного SH-2
(в исходниках ares это `mia/Firmware/Mega 32X/sh2.boot.mrom`). Сборка берёт
из него только штатный загрузочный блок, который проверяет BIOS 32X:

```sh
MARSDEV=/opt/toolchains/mars MARS_MASTER_BIOS=/path/to/sh2.boot.mrom sh tools/build_32x.sh
```

Откройте `build-32x/jumpyball.32x` в ares как «Mega 32X» или в PicoDrive.
Для запуска в ares отдельный файл BIOS не нужен. При автоматическом выборе
региона ROM запускается как PAL (Europe), игровое поле — 320×240. В режиме
NTSC игровое поле — 320×224. Меню сохраняет пропорции в обоих режимах.

Крестовина — движение и навигация (`↑` — разгон), `A` — прыжок и
подтверждение, `START` — назад. Оригинальная музыка и звуковые эффекты
встроены в ROM и воспроизводятся через PWM. Сборка проверена в PicoDrive,
на реальной консоли не проверялась.

### Сборки в CI

`.github/workflows/build.yml` собирает и прогоняет игру на семи
конфигурациях: Linux x86_64 и arm64 (плюс проверка на строгий C89), Windows x86
и ARM64 (обоими бэкендами - SDL2 и нативным), кросс-сборка нативного бэкенда
mingw-w64 с прогоном под Wine, Android APK, Windows CE (cegcc) и
GBA ROM через devkitARM. Настольные сборки проверяются
выгрузкой кадра в headless-режиме - файл обязан быть ровно 240*320*2 байта, -
APK проверяется на наличие `libmain.so` / `libSDL2.so` для всех четырёх ABI и
ассетов внутри архива, а `.gba` - на штамп заголовка (логотип Nintendo на
смещении 0x04) и размер (вшитые ассеты дают большой ROM).

## Управление

По умолчанию: стрелки - движение, `Space` - прыжок, `Escape` - меню.
Переназначить можно в «Настройки» -> «Управление»: мастер по очереди просит
нажать клавишу для «влево», «вправо», «вверх», «вниз», «прыжок» и «меню»; уже
занятая клавиша не принимается.

На Android управление сенсорное: под кадром игры рисуется панель с крестовиной,
кнопкой прыжка и кнопкой меню, работает мультитач (например «вправо» и «прыжок»
одновременно). Размер кнопок считается от размера экрана, поэтому панель
одинаково умещается и на маленьком, и на большом устройстве. Аппаратная кнопка
«Назад» выходит из игры. Ту же панель можно посмотреть на десктопе - переменная
окружения `JUMPYBALL_TOUCH=1`.

Раскладка пишется в `keys.cfg` рядом с исполняемым файлом - шесть десятичных
кодов клавиш SDL, по одному на строку, в том же порядке. Это сознательное
отступление от оригинала: тот хранил `keys.dat` / `keys2.dat` с кодами VK в
кодировке «база 1000 + смещение 100», а коды VK не совпадают с кодами SDL, так
что переносить оригинальный формат было бы бессмысленно. Файл с непривязанной
или повторяющейся клавишей отбрасывается, и берутся значения по умолчанию.

В нативном бэкенде формат `keys.cfg` тот же, но коды в нём - VK (`VK_LEFT`,
`VK_SPACE` и так далее), как в оригинале, а не коды SDL. Два файла между
бэкендами не переносятся. Сенсорной панели в нативном бэкенде нет: она
нарисована через `SDL_Renderer` в `jb_touch_sdl2.c`, а у КПК под управление
есть свои аппаратные клавиши.

## Сетевые гонки

Публичная комната: `udp://lr-rep.tun.ply.gg:56192`. Если имя не разрешается,
используйте `udp://147.185.221.217:56192` — это адрес той же комнаты.
На Android выберите **Online** экранной крестовиной и кнопкой прыжка.
На Linux SDL2 устанавливается пакетом `libsdl2-2.0-0` в Debian и Ubuntu.
Комната доступна, пока запущены сервер и агент Playit.

На компьютере также можно указать адрес вручную:

```powershell
.\jumpyball-windows-multiplayer.exe --connect=udp://lr-rep.tun.ply.gg:56192
```

```sh
./jumpyball-multiplayer --connect=udp://lr-rep.tun.ply.gg:56192
```

Если появляется `The server did not respond`, проверьте, что запущен клиент
версии 1.4.1 и используется **Online** или адрес с префиксом `udp://`.
Клиент 1.4 поддерживает только TCP и не подключается к этому UDP-туннелю.

В сетевой версии остались классический экран 240×320, оригинальные трассы
и управление. Сервер выбирает трассу и запускает общий
отсчёт, когда подключены хотя бы два игрока. В комнате до восьми участников;
на трассе соперники видны как цветные шары и не сталкиваются. Подключившиеся
после старта ждут следующий заезд. Клавиша меню (`Enter` по умолчанию)
отключает от сервера. Пункт **Play** запускает одиночную игру.

Сборка клиента из корня репозитория с Visual Studio Build Tools и Python 3:

```powershell
cmake -S . -B build-win32/multiplayer -G "Visual Studio 17 2022" -A x64 -DJUMPYBALL_BACKEND=win32 -DJUMPYBALL_EMBED_ASSETS=ON -DJUMPYBALL_MULTIPLAYER=ON
cmake --build build-win32/multiplayer --config Release
```

Для Windows ARM64 используйте `-A ARM64` в отдельном каталоге сборки. На Linux
с SDL2 и Python 3:

```sh
cmake -S . -B build/multiplayer -DCMAKE_BUILD_TYPE=Release -DJUMPYBALL_MULTIPLAYER=ON -DJUMPYBALL_EMBED_ASSETS=ON
cmake --build build/multiplayer --parallel
```

Android APK собирается командой `sh tools/build_android_multiplayer.sh` с JDK 17,
Android SDK (`platforms;android-35`, `build-tools;35.0.0`) и NDK `28.2.13676358`.

Выделенный сервер есть в архиве Windows x64 и [отдельном архиве для Linux x64](https://github.com/Katamaran21/jumpyball-decomp/releases/download/v1.4.1-multiplayer/jumpyball-server-linux-x86_64.tar.gz).
Сервер собирается на Windows и Linux с Rust 1.88+ без SDL2:

```sh
cargo build --manifest-path rust/Cargo.toml --locked --release --no-default-features --bin jumpyball-server
```

Для пробы на одном ПК запустите `.\jumpyball-server.exe --bind 127.0.0.1:28740 --level 1`
и дважды выполните `.\jumpyball-windows-multiplayer.exe --connect=udp://127.0.0.1:28740`.
Сервер принимает TCP и UDP на одном номере порта; `--level 1`, `--level 2`
и `--level 3` задают карту для всех заездов.

Для Playit направьте **UDP**-туннель на `127.0.0.1:28740`. В `--bind` указывается
локальный интерфейс, а не внешний адрес Playit (иначе Windows сообщает ошибку
`10049`). Для прямого подключения по TCP укажите адрес без `udp://`.
Аккаунтов, шифрования и защиты от подмены результатов нет: режим
рассчитан на дружеские гонки, а не на рейтинговые турниры.

## Чекпоинты

Чекпоинты берутся из битмапов уровней: чисто красный пиксель (RGB 255,0,0) в
`BITMAP/309.bmp`, `333.bmp`, `334.bmp` - это чекпоинт. Загрузчик карты пишет их
столбец и строку в таблицы, начиная с индекса 1, а респавн после падения
ставит мяч в последний чекпоинт, пройденный раньше текущей позиции камеры.

Второе сознательное отступление от оригинала: в оригинале обход таблицы
чекпоинтов не ограничен их количеством и завершается только записью со строкой
больше порога, поэтому в конце уровня он читает память за таблицей. Порт
ограничивает обход числом фактически найденных красных пикселей.

## Ассеты

`BITMAP`, `Sounds` и `Musics` лежат в репозитории и копируются в `build\` при
сборке. Игра ищет их рядом с исполняемым файлом; путь можно переопределить
переменной окружения `JUMPYBALL_ASSETS`.

## Аргументы командной строки

| Аргумент | Значение |
| --- | --- |
| `--level=N` | стартовать сразу в уровне N |
| `--screen=N` | стартовый экран меню |
| `--index=N` | стартовая позиция в меню |
| `--unlocked=N` | сколько уровней открыто |
| `--connect=udp://ХОСТ:ПОРТ` | подключиться по UDP (сетевая сборка); без `udp://` используется TCP |
| `N` (число) | масштаб окна |
| путь | выгрузить кадр (RAW 16bpp) и выйти |

## tools/

`modtest.c` - офлайн-проверка музыкального плеера: рендерит `.tkm` в WAV и
печатает peak/RMS и длительность, без звуковой карты. Сборка - `tools\modtest.cmd`,
запуск - `modtest.exe <in.tkm> <out.wav> [volume] [loop]`.

`c89check.cmd` - проверка на строгий C89 (см. раздел «Сборка»).

`build_win32.sh` - кросс-сборка нативного (без SDL2) `jumpyball.exe` через
mingw-w64, `build_wince.sh` - то же для Windows CE через cegcc,
`build_gba.sh` - сборка GBA ROM через devkitARM,
`toolchain-mingw-w64.cmake` - файл тулчейна CMake, которым пользуется первый из
них.

`android_prepare.sh` - сборка дерева Gradle для APK (см. раздел «Сборка»).

## Модификация уровней.

В игре есть всего три уровня в котором используются разные BITMAP. Так вот можно сами уровни редактировать используя Paint или другие редакторы. В основном уровни редактируются легко, 309.bmp, 333.bmp, 334.bmp это первый, второй, третий уровень. Их значения: черный - место где можно катать шарик, белый - вода, трава, по которому нельзя катать, красный - чекпоинт
