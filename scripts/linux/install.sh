#!/usr/bin/env sh
# Установка Диктовки для текущего пользователя в ~/.local (права root не нужны).
set -eu
here=$(cd "$(dirname "$0")" && pwd)
[ -x "$here/diktovka" ] || { echo "Рядом со скриптом нет файла diktovka / diktovka not found next to this script"; exit 1; }
id=io.github.vladimirdeynichenko.Diktovka
data=${XDG_DATA_HOME:-$HOME/.local/share}
dest="$HOME/.local/lib/diktovka"
apps="$data/applications"
icons="$data/icons/hicolor/256x256/apps"
case "${LC_ALL:-${LC_MESSAGES:-${LANG:-}}}" in ru*) say() { echo "$1"; } ;; *) say() { echo "$2"; } ;; esac

[ -x "$dest/diktovka" ] && "$dest/diktovka" --quit 2>/dev/null || true
mkdir -p "$dest" "$HOME/.local/bin" "$apps" "$icons"
# Работающий файл перезаписать нельзя — подменяем его целиком.
cp "$here/diktovka" "$dest/diktovka.new" && chmod 755 "$dest/diktovka.new" && mv -f "$dest/diktovka.new" "$dest/diktovka"
cp -R "$here/models" "$dest/"
cp "$here/LICENSE" "$here/THIRD-PARTY-LICENSES.txt" "$here/uninstall.sh" "$dest/"
chmod 755 "$dest/uninstall.sh"
ln -sf "$dest/diktovka" "$HOME/.local/bin/diktovka"
cp "$here/diktovka.png" "$icons/diktovka.png"
sed "s|@EXEC@|\"$dest/diktovka\"|" "$here/$id.desktop" > "$apps/$id.desktop"

command -v update-desktop-database >/dev/null && update-desktop-database -q "$apps" 2>/dev/null || true
command -v gtk-update-icon-cache >/dev/null && gtk-update-icon-cache -q -f -t "$data/icons/hicolor" 2>/dev/null || true
for k in kbuildsycoca6 kbuildsycoca5; do
    command -v "$k" >/dev/null && { "$k" >/dev/null 2>&1 || true; break; }
done

say "Установлено. Откройте «Диктовка» в меню программ." "Installed. Open Diktovka from the applications menu."
if [ "${XDG_SESSION_TYPE:-}" = wayland ]; then
    say "Система спросит разрешение на горячие клавиши. Если не спросила, назначьте в параметрах клавиатуры команду:" \
        "The system will ask to allow the shortcuts. If it does not, assign this command in the keyboard settings:"
    echo "  $dest/diktovka --record"
fi
say "Удаление: $dest/uninstall.sh" "To uninstall: $dest/uninstall.sh"
