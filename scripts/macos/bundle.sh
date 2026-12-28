#!/usr/bin/env bash
# Собирает Diktovka.app и образ диска для одного вида процессора:
#   bash scripts/macos/bundle.sh apple   — Apple Silicon (M1 и новее)
#   bash scripts/macos/bundle.sh intel   — Intel
# Без ключа — для процессора этого Mac. Нужны Xcode Command Line Tools, Rust и zstd.
set -euo pipefail
cd "$(dirname "$0")/../.."
kind=${1:-$([ "$(uname -m)" = arm64 ] && echo apple || echo intel)}
case $kind in
    apple) target=aarch64-apple-darwin; suffix=apple-silicon ;;
    intel) target=x86_64-apple-darwin; suffix=intel ;;
    *) echo "Нужно apple или intel" >&2; exit 1 ;;
esac
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
bash scripts/models.sh
rustup target add "$target" >/dev/null
MACOSX_DEPLOYMENT_TARGET=11.0 cargo build --release --target "$target"

app=dist/$suffix/Diktovka.app
rm -rf "$app" && mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources/ru.lproj" "$app/Contents/Resources/en.lproj"
bin=target/$target/release/diktovka
cp "$bin" "$app/Contents/MacOS/diktovka"
cp -R models LICENSE "$app/Contents/Resources/"
python3 scripts/licenses.py "$target" "$app/Contents/Resources/THIRD-PARTY-LICENSES.txt"
cp scripts/macos/ru.strings "$app/Contents/Resources/ru.lproj/InfoPlist.strings"
sed "s/@VERSION@/$version/g" scripts/macos/Info.plist > "$app/Contents/Info.plist"

# Значок рисует сама программа. Если на этом Mac она не запускается (сборка для Apple Silicon
# на Intel), для значка собираем её ещё и под этот процессор.
draw=$bin
if [ "$kind" = apple ] && [ "$(uname -m)" != arm64 ]; then
    cargo build --release
    draw=target/release/diktovka
fi
set=$(mktemp -d)/AppIcon.iconset && mkdir -p "$set"
for n in 16 32 128 256 512; do
    "$draw" --write-icon "$set/icon_${n}x$n.png" $n
    "$draw" --write-icon "$set/icon_${n}x$n@2x.png" $((n * 2))
done
iconutil -c icns "$set" -o "$app/Contents/Resources/AppIcon.icns"

# Подпись «ad hoc»: без неё Apple Silicon не запустит программу вовсе.
codesign --force --sign - "$app"
codesign --verify --strict --verbose "$app"
arch=$(lipo -archs "$app/Contents/MacOS/diktovka")
[ "$arch" = "${target%%-*}" ] || [ "$arch/$kind" = arm64/apple ] || { echo "Не тот процессор: $arch" >&2; exit 1; }
otool -L "$app/Contents/MacOS/diktovka" | tail -n +2 | grep -vE '^[[:space:]]/(usr/lib|System)/' && { echo "Лишние библиотеки" >&2; exit 1; }
vtool -show-build "$app/Contents/MacOS/diktovka" | grep -E 'minos|version' || true

stage=$(mktemp -d)
cp -R "$app" "$stage/"
ln -s /Applications "$stage/Applications"
dmg=dist/Diktovka-$version-macos-$suffix.dmg
rm -f "$dmg"
# На облачных Mac hdiutil иногда отвечает «Resource busy» — пробуем несколько раз.
for try in 1 2 3 4 5; do
    hdiutil create -volname "Diktovka $version" -srcfolder "$stage" -ov -format UDZO "$dmg" >/dev/null && break
    [ "$try" -lt 5 ] || exit 1
    sleep $((try * 5))
done
rm -rf "$stage"
echo "$dmg"
