#!/usr/bin/env bash
# Скачивает модели в models/ (их нет в репозитории): распознавание из tinyasr, перевод из diktovka-models (копия моделей Mozilla).
# Готовые файлы с верной контрольной суммой не трогает. Нужны curl, gzip и zstd.
set -euo pipefail
cd "$(dirname "$0")/.."
asr="https://raw.githubusercontent.com/dkaraush/tinyasr/$(tr -d '\r\n' < vendor/tinyasr/COMMIT)/models"
tr=https://github.com/vladimirdeynichenko/diktovka-models/releases/download/v1
sum() { if command -v sha256sum >/dev/null; then sha256sum "$1"; else shasum -a 256 "$1"; fi | cut -d' ' -f1; }
get() { # файл, сумма, адрес, распаковщик
    if [ -f "$1" ] && [ "$(sum "$1")" = "$2" ]; then return; fi
    mkdir -p "$(dirname "$1")"
    curl -fsSL --retry 5 "$3" | $4 > "$1.tmp"
    [ "$(sum "$1.tmp")" = "$2" ] || { echo "Не та контрольная сумма: $1" >&2; rm -f "$1.tmp"; exit 1; }
    mv "$1.tmp" "$1"; echo "$1"
}
get models/en-ru-uk.tzf 78ab8bfdf294829dcc804ec9403283bb9ce4e69483ea59812c49ea5934b7ee69 "$asr/en-ru-uk.tzf.gz" "gzip -dc"
get models/silero_vad.onnx f6f4407b41e05e277e7f5cfd9b9ae957b1dfe763c6076a934734c0b448e09b31 "$asr/silero_vad.onnx.gz" "gzip -dc"
get models/tinypar.tpar 0a1d94dd4580a67ba3a38946ff66681e2640bf02e411604410a12b6103896ac9 "$asr/tinypar.tpar.gz" "gzip -dc"
get models/translate/ru-en/model.ruen.intgemm.alphas.bin aa0efa194b3dbd2da129ba0b8db8ef139126cb0914e57072f62061294746f1e2 \
    "$tr/ru-en.model.ruen.intgemm.alphas.bin.zst" "zstd -dc"
get models/translate/ru-en/vocab.ruen.spm de8af5f87e231ee4016cec4bb482e6b584cb1ca34dcb624fc7b8398f25bb35df \
    "$tr/ru-en.vocab.ruen.spm.zst" "zstd -dc"
