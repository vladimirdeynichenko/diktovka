#!/usr/bin/env bash
# Проверка в Linux на виртуальном экране: трей, горячие клавиши X11, запись, буфер обмена, вставка и удержание.
cd "$(dirname "$0")/.."; export ROOT=$PWD X=${X:-$HOME/diktovka-target/release/diktovka} O=${O:-/tmp/dk}; rm -rf "$O"; mkdir -p "$O/profile"
unset WAYLAND_DISPLAY; export DISPLAY=:77 LANG=C.UTF-8 XDG_RUNTIME_DIR=$O DIKTOVKA_CONFIG_DIR=$O/profile DIKTOVKA_WAV=$ROOT/test/simple.wav LIBGL_ALWAYS_SOFTWARE=1
chmod 700 "$O"; Xvfb :77 -screen 0 1280x800x24 >/dev/null 2>&1 & XV=$!; sleep 1.5
printf 'lang=ru\ntranslate_to=en\nui=ru\n' > $O/profile/settings.ini
cat > $O/in.sh <<'I'
rec() { pgrep -fc -- "diktovka --record"; }
bad=0; ok() { if eval "$2"; then echo "✓ $1"; else echo "✗ $1"; bad=1; fi; }
$X --tray & T=$!; sleep 2
echo "— Ctrl+Shift+~ начинает, Ctrl+~ заканчивает"; xdotool key ctrl+shift+grave; sleep 6; ok "запись началась" '[ "$(rec)" = 1 ]'
echo "окно: $(xdotool search --name 'запись' getwindowgeometry | tr '\n' ' ')"; xdotool key ctrl+grave; sleep 4
echo "буфер: $(timeout 3 xclip -o -selection clipboard)"; cat $O/profile/history.json; echo
ok "запись закончилась" '[ "$(rec)" = 0 ]'; ok "перевод в буфере" 'timeout 3 xclip -o -selection clipboard | grep -qi good'
echo "— удержание клавиши даёт одно нажатие"; xdotool keydown ctrl keydown grave; sleep 2; xdotool keyup grave keyup ctrl; ok "запись одна" '[ "$(rec)" = 1 ]'; xdotool key ctrl+grave; sleep 4
echo "— новая клавиша после смены настроек"; sed -i '/hotkey=/d' $O/profile/settings.ini; echo hotkey=Alt+F9 >> $O/profile/settings.ini
python3 -c "import socket,os; socket.socket(socket.AF_UNIX,socket.SOCK_DGRAM).sendto(b'1',os.environ['O']+'/diktovka-test/Reload')"
sleep 2; xdotool key ctrl+grave; sleep 1; ok "старая не работает" '[ "$(rec)" = 0 ]'; xdotool key alt+F9; sleep 2; ok "новая работает" '[ "$(rec)" = 1 ]'; xdotool key alt+F9; sleep 4
echo "— удержание и вставка"; printf 'hold=1\npaste=1\n' >> $O/profile/settings.ini; python3 $ROOT/test/field.py $O/field.txt & E=$!; sleep 2
xdotool keydown alt keydown F9; sleep 6; ok "запись идёт, пока держат" '[ "$(rec)" = 1 ]'; xdotool keyup F9 keyup alt; sleep 4
ok "отпустили — запись закончилась" '[ "$(rec)" = 0 ]'; echo "поле: $(cat $O/field.txt)"; ok "текст вставился" 'grep -q "Добрый день" $O/field.txt'
xdotool key alt+F9; sleep 3; ok "короткое нажатие не заканчивает запись" '[ "$(rec)" = 1 ]'; xdotool key alt+F9; sleep 4
ok "второе нажатие заканчивает" '[ "$(rec)" = 0 ]'; kill $E
echo "текстов: $(grep -c '"id"' $O/profile/history.json), память трея, КБ: $(ps -o rss= -p $T)"; $X --quit; wait $T; ok "трей закрылся" "[ $? = 0 ]"; exit $bad
I
dbus-run-session -- bash $O/in.sh; R=$?
pkill -f -- --hold-clipboard; kill $XV; exit $R
