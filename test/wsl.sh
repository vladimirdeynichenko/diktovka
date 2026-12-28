# Команда cargo в Ubuntu (WSL) с отдельной папкой сборки: wsl.sh check|test|build
cd /mnt/e/Diktovka; . ~/.cargo/env; export CARGO_TARGET_DIR=~/diktovka-target
nice -n 10 cargo "$@" -j 4 2>&1
