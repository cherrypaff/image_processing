# Image FFI Project

CLI-приложение, которое загружает изображение, динамически подключает Rust-плагин
в формате `cdylib`, передаёт изображение как изменяемый RGBA-буфер и сохраняет
результат в PNG.

## Сборка

```bash
cargo build --workspace
```

## Запуск

```bash
cargo run -p image_processor -- \
  --input input.png \
  --output out_mirror.png \
  --plugin mirror \
  --params params/mirror.txt

cargo run -p image_processor -- \
  --input input.png \
  --output out_blur.png \
  --plugin blur \
  --params params/blur.txt
```

По умолчанию `--plugin-path` равен `target/debug`. Имя плагина передаётся без
префикса и расширения: `mirror` превращается в `target/debug/libmirror.dylib`
на macOS, `target/debug/libmirror.so` на Linux и `target/debug/mirror.dll` на
Windows.

## Тесты

```bash
cargo test --workspace
```
