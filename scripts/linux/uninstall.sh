#!/usr/bin/env sh
# Удаление Диктовки. Настройки и тексты (~/.config/diktovka) остаются; ключ --purge удаляет и их.
set -u
id=io.github.vladimirdeynichenko.Diktovka
data=${XDG_DATA_HOME:-$HOME/.local/share}
conf=${XDG_CONFIG_HOME:-$HOME/.config}
dest="$HOME/.local/lib/diktovka"
"$dest/diktovka" --quit 2>/dev/null || true
rm -f "$HOME/.local/bin/diktovka" "$data/applications/$id.desktop" "$data/icons/hicolor/256x256/apps/diktovka.png" "$conf/autostart/diktovka.desktop"
rm -rf "$dest" "$data/diktovka"
command -v update-desktop-database >/dev/null && update-desktop-database -q "$data/applications" 2>/dev/null || true
[ "${1:-}" = --purge ] && rm -rf "$conf/diktovka"
echo "Диктовка удалена / Diktovka removed"
