# JumpyBall на Rust: классика и 3D-ремейк

- **Классика** — `dist/jumpyball-rust.exe`. Игровая логика и рендерер 240×320 написаны на Rust. Сохранены три трассы, чекпоинты, оригинальные спрайты и музыка. `Enter` — выбрать пункт или вернуться в меню, стрелки — движение, `Пробел` — прыжок. Клавиши можно переназначить в Settings → Controls.
- **JumpyBall 3D** — `dist/jumpyball-3d.exe`. Родные меню, шрифт, фоны и текстуры перенесены на объёмные трассы с портретной камерой 240×320. Шар сохраняет тёмную или светлую окраску оригинала в зависимости от трассы. Все три трассы доступны сразу через Play.

3D-видеокарта не обязательна. При наличии аппаратного OpenGL 3.3 игра использует его, иначе автоматически включает программный рендерер. Он рисует трассу, тени и стеклянный шар на процессоре в 240×320 и масштабирует кадр под окно. Преломление и отражение стекла в этом режиме упрощены. Чтобы включить его даже на ПК с 3D-ускорением, запустите `jumpyball-3d.exe --software`.

В 3D-версии: `Enter` — выбор или возврат в меню, стрелки или `WASD` — движение, `Пробел` — прыжок, `R` — начать трассу заново, `P` — пауза, `Esc` — назад, `F11` — полноэкранный режим, `M` — звук. В Settings можно изменить громкость, автопрыжок и управление.

**На трассе в 3D-версии:** `Ctrl+Shift+C` открывает чит-меню. Стрелки `↑` / `↓` или `W` / `S` выбирают пункт, `Enter` или `Пробел` его активируют, `Esc` закрывает меню. Здесь можно включить свободную камеру, разрешить повторные прыжки в воздухе или перенестись к следующему чекпоинту. Прыжки в воздухе отключены по умолчанию и сбрасываются при перезапуске трассы.

`F2` включает или выключает полёт камеры. Мышь — обзор, `WASD` — полёт по горизонтали, `Пробел` / `Ctrl` — вверх / вниз, `Shift` — ускорение. `Esc` или `F2` возвращают к шару. Пока открыто чит-меню или активна свободная камера, шар и таймер стоят на паузе.

Ассеты встроены в оба EXE. Копировать папки `BITMAP`, `Musics`, `Sounds` или `SDL2.dll` рядом с ними не нужно. Сборки C для консолей используют свои прежние исходники.

## Сборка в WSL

Из корня репозитория, с Rust 1.88+, CMake и установленным MinGW-w64 (`x86_64-w64-mingw32-gcc`):

```sh
rustup target add x86_64-pc-windows-gnu
export CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER=x86_64-w64-mingw32-gcc
export CMAKE_POLICY_VERSION_MINIMUM=3.5
cargo build --manifest-path rust/Cargo.toml --workspace --locked --release --target x86_64-pc-windows-gnu
mkdir -p dist
cp rust/target/x86_64-pc-windows-gnu/release/jumpyball-rust.exe dist/
cp rust/target/x86_64-pc-windows-gnu/release/jumpyball-3d.exe dist/
```

Для одной программы вместо `--workspace` используется `-p jumpyball-rust` или `-p jumpyball-3d`. Тесты обеих версий: `cargo test --manifest-path rust/Cargo.toml --workspace --locked --release`.

Оба приложения принимают `--level 1`, `--level 2` или `--level 3` для прямого запуска трассы. `--screenshot кадр.bmp` сохраняет кадр и завершает процесс; без `--level` сохраняется меню. В 3D-версии `--graphics-info gpu.txt` записывает активный рендерер, а снимок с `--software` сохраняется в 240×320 без контекста OpenGL.

## Linux и Windows ARM64

Для нативной сборки нужны Rust 1.88+, CMake, компилятор C и заголовки SDL2-бэкендов системы (на Linux — X11/Wayland и ALSA/PulseAudio). На Windows ARM64 установите Visual Studio Build Tools с инструментами C++ ARM64 и Windows SDK. SDL2 собирается и линкуется статически, ассеты уже внутри программы.

```sh
cargo build --manifest-path rust/Cargo.toml --locked --release -p jumpyball-3d
```

Исполняемый файл находится в `rust/target/release/`. В GitHub Actions рабочий процесс `ports` собирает нативные версии для Linux x86_64/ARM64 (Ubuntu 24.04) и Windows x64/ARM64 и проверяет кадр программного рендерера. Для явного выбора архитектуры при сборке добавьте `--target` (`aarch64-unknown-linux-gnu` или `aarch64-pc-windows-msvc`).

## WebAssembly и Android

Браузерная 3D-версия использует тот же программный рендерер, поэтому не требует WebGL. Нужен современный браузер с Wasm и Canvas 2D. Ввод поддерживает клавиатуру и экранные кнопки; звук включается после первого нажатия.

```sh
rustup target add wasm32-unknown-unknown
sh tools/build_web_3d.sh
node --test web/test.mjs
python3 -m http.server 8000 --directory dist/web
```

Откройте `http://localhost:8000/`. Через `file://` Wasm не загружается. C-версия игры по-прежнему собирается отдельно через `tools/build_web.sh`.

Для Android нужны JDK 17+, Android SDK Platform 35 и Build Tools 35.0.0. Укажите путь к SDK в `ANDROID_SDK_ROOT` и запустите `sh tools/build_android_3d.sh`. Результат — `dist/jumpyball-3d-android.apk` (Android 8.0+, актуальный Android System WebView). APK содержит все файлы игры и не требует сети. Это тестовая подпись; если на устройстве установлена версия с другой подписью, её придётся удалить перед установкой.
