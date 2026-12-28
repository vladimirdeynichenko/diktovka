#!/usr/bin/env bash
# Проверка собранной программы на облачном Mac: test/macos.sh путь/к/Diktovka.app папка-для-кадров
app=$(cd "$1" && pwd); X=$app/Contents/MacOS/diktovka; ROOT=$(cd "$(dirname "$0")/.." && pwd); mkdir -p "$2"; F=$(cd "$2" && pwd)
export DIKTOVKA_CONFIG_DIR=$F/profile DIKTOVKA_WAV=$ROOT/test/simple.wav; P=$DIKTOVKA_CONFIG_DIR; mkdir -p "$P"; bad=0
ok() { if eval "$2"; then echo "✓ $1"; else echo "✗ $1"; bad=1; fi; }
rec() { pgrep -fl -- 'diktovka --record' | wc -l | tr -d ' '; }
# Облачный Mac бывает медленным: ждём конца записи до 15 секунд.
ended() { for _ in $(seq 15); do [ "$(rec)" = 0 ] && return 0; sleep 1; done; return 1; }
# Без разрешения macOS osascript ждёт ответа на запрос минутами, поэтому предел — 15 секунд.
osa() { perl -e 'alarm 15; exec @ARGV' osascript "$@" || echo "  osascript: код $?"; }
# Нажатие вместе с модификаторами; на облачном Mac управление клавиатурой разрешено.
key() { osa -e "tell application \"System Events\" to key code $1 using {$2}"; }
ini() { printf "lang=ru\ntranslate_to=en\nui=$1\n" > "$P/settings.ini"; }

ini ru; echo "— распознавание"; time "$X" --file "$ROOT/test/simple.wav"
"$X" --tray & T=$!; sleep 3
ok "фоновый режим работает" "kill -0 $T"
echo "— горячие клавиши"; echo > "$F/note.txt"; open -a TextEdit "$F/note.txt"; sleep 4
key 50 "control down, shift down"; sleep 5
ok "Ctrl+Shift+~ начинает запись" '[ "$(rec)" = 1 ]'
echo "  впереди: $(osa -e 'tell application "System Events" to name of first process whose frontmost is true')"
osa -e 'tell application "System Events" to get {name, position, size} of windows of (processes whose name contains "diktovka")'
screencapture -x "$F/screen-record.png"; sleep 2
key 50 "control down"; sleep 1
ok "Ctrl+~ заканчивает запись" ended
cat "$P/history.json"; echo; echo "  буфер: $(pbpaste)"
ok "перевод в буфере" 'pbpaste | grep -qi "good"'
echo "— новая клавиша"; { grep -v '^hotkey=' "$P/settings.ini"; echo "hotkey=Alt+F9"; } > "$P/s" && mv "$P/s" "$P/settings.ini"
python3 -c "import socket,os,tempfile; socket.socket(socket.AF_UNIX,socket.SOCK_DGRAM).sendto(b'1',os.path.join(tempfile.gettempdir(),'diktovka-test/Reload'))"; sleep 2
key 101 "option down"; sleep 3; ok "Option+F9 начинает запись" '[ "$(rec)" = 1 ]'; key 101 "option down"; sleep 4
echo "— удержание и вставка"; echo hold=1 >> "$P/settings.ini"
osa -e 'tell application "TextEdit" to activate'; sleep 2
python3 "$ROOT/test/hold.py" 101 6 & H=$!; sleep 5; ok "запись идёт, пока держат" '[ "$(rec)" = 1 ]'; wait $H; sleep 1
ok "отпустили — запись закончилась" ended
osa -e 'tell application "System Events" to key code 1 using {command down}'; sleep 2
echo "  документ: $(cat "$F/note.txt")"; ok "текст вставился" 'grep -q "Добрый день" "$F/note.txt"'
echo "  память фонового процесса, КБ: $(ps -o rss= -p $T)"

echo "— окна"
cap() { DIKTOVKA_CAPTURE="$F/$1.png|$3" "$X" $2 & C=$!; sleep 12; kill $C 2>/dev/null; ok "кадр $1" "[ -s '$F/$1.png' ]"; }
ini en; cap list --list "wait=2;shot"; cap settings --settings "wait=2;shot"; cap langs --settings "wait=2;click=310,416;wait=1;shot"
ini ru; "$X" --list & L=$!; sleep 4; screencapture -x "$F/screen-list.png"; kill $L
"$X" --quit; sleep 1; ok "фоновый режим закрылся" "! kill -0 $T 2>/dev/null"

echo "— запуск как обычной программы"; unset DIKTOVKA_CONFIG_DIR DIKTOVKA_WAV
open "$app"; sleep 6; ps -ax -o command | grep "[M]acOS/diktovka"
ok "после открытия работают окно и фоновый режим" "pgrep -f 'diktovka --tray' >/dev/null && [ \$(pgrep -f MacOS/diktovka | wc -l) -ge 2 ]"
pkill -f "MacOS/diktovka\$"; sleep 2; ok "после закрытия окна фоновый режим остался" "[ \$(pgrep -f MacOS/diktovka | wc -l) = 1 ]"
open "$app"; sleep 5; ps -ax -o command | grep "[M]acOS/diktovka"
ok "повторное открытие показывает окно" "[ \$(pgrep -f MacOS/diktovka | wc -l) -ge 2 ]"
"$X" --quit; pkill -f MacOS/diktovka; rm -rf "$F/profile" "$F/note.txt"
exit $bad
