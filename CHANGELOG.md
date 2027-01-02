# История изменений

Формат — [Keep a Changelog](https://keepachangelog.com/ru/1.1.0/), версии — [SemVer](https://semver.org/lang/ru/).
Раздел версии целиком становится описанием релиза.

## [0.6.0] — 2027-01-02

### Новое
- Точная модель для английской речи. Выберите в настройках язык речи English и нажмите «Скачать точную модель» (35 МБ). По замерам авторов tinyasr, ошибок примерно на четверть меньше. Без неё английский распознаётся как раньше, удалить модель можно там же.

### Изменения
- Распознавание обновлено до tinyasr 0.2.0. В нём исправлены пропуски слов после паузы и лишние точки посреди предложения. Русская модель прежняя.

### In English
- An accurate model for English speech. Set the speech language to English in Settings and click Download the accurate model (35 MB). By the tinyasr authors' measurements it makes about a quarter fewer mistakes. Without it English works as before, and you can delete the model in the same place.
- Speech recognition updated to tinyasr 0.2.0, which fixes words lost after a pause and extra full stops in the middle of a sentence. The Russian model is unchanged.

## [0.5.0] — 2026-12-30

### Новое
- Обновление из программы. Раз в день Диктовка узнаёт, нет ли новой версии, и сообщает о ней у часов, в списке текстов и в настройках. По кнопке «Обновить» она скачает файл, сверит контрольную сумму, установится и запустится снова. Настройки, тексты и языки перевода сохранятся. О версии можно напомнить завтра или пропустить её.
- В настройках — «Проверить обновления» и переключатель ежедневной проверки.

Эту версию нужно поставить вручную, следующие Диктовка установит сама.

### Важно знать
- macOS после обновления может снова попросить доступ к микрофону и «Универсальный доступ»: программа не подписана сертификатом Apple.

### In English
- Updates from the app. Once a day Diktovka checks for a new version and tells you about it. Click Update and it downloads the file, verifies the checksum, installs it and starts again. Your settings, texts and languages are kept. You can also be reminded tomorrow or skip a version.
- Settings now have a Check for updates button and a switch for the daily check.
- Install this version by hand; Diktovka will install the next ones itself.
- After an update macOS may ask for the Microphone and Accessibility permissions again, because the app is not signed with an Apple certificate.

## [0.4.0] — 2026-12-28

### Новое
- Готовый текст сразу вставляется туда, где стоит курсор. Копия остаётся в буфере обмена. Выключить вставку можно в настройках. В Wayland она недоступна, а macOS попросит разрешение «Универсальный доступ».
- Запись, пока клавиша нажата: отпустили — текст готов. Включается в настройках, короткое нажатие работает как раньше.

После обновления вставка включится сама, если вы не выключали копирование в буфер обмена.

### Исправлено
- Linux: установщик проверяет системные библиотеки и подсказывает, что доставить. Раньше без `libxkbcommon-x11` значок записи не появлялся, и программа ничего не сообщала.

### Важно знать
- Файл для Apple Silicon собран на Mac с Intel, и перед выпуском его не запускали: у GitHub не нашлось свободной машины. Предыдущая сборка почти с тем же кодом проверку на Apple Silicon прошла. Если что-то не работает, напишите в [Issues](https://github.com/vladimirdeynichenko/diktovka/issues).

### In English
- The text is pasted right at the cursor, with a copy kept in the clipboard. You can turn this off in Settings. Not available on Wayland; macOS asks for the Accessibility permission.
- Record while the key is held: release it to get the text. Turn this on in Settings; a short press works as before.
- After an update, pasting turns on by itself unless you had turned off copying to the clipboard.
- Linux: the installer checks for the system libraries the app needs and tells you what to install.
- The Apple Silicon file was built on an Intel Mac and was not launched before the release, because GitHub had no free machine. The previous build, with almost the same code, passed the checks on Apple Silicon. Please report problems in [Issues](https://github.com/vladimirdeynichenko/diktovka/issues).

## [0.3.0] — 2026-12-28

Первый открытый выпуск. Диктовка превращает речь в текст прямо на компьютере, без интернета.

### Что умеет
- Диктовка одной клавишей: Ctrl+~ начинает и заканчивает запись, готовый текст попадает в буфер обмена. Сочетание можно сменить.
- Русский и английский, знаки препинания и заглавные буквы расставляются сами.
- Текст виден рядом со значком записи, пока вы говорите.
- Диктовка сразу с переводом: Ctrl+Shift+~. Перевод с русского на английский встроен, ещё 56 языков докачиваются в настройках и дальше работают без интернета.
- Список последних текстов: от 10 до 100, с копированием и удалением.
- Интерфейс на русском и английском.
- Windows, Linux (X11 и Wayland), macOS 11+ — отдельно для Apple Silicon и Intel.

### Важно знать
- На настоящих компьютерах с Mac и Linux с живым микрофоном программа ещё не проверялась, только автоматически на записанной речи. Если что-то не работает, напишите в [Issues](https://github.com/vladimirdeynichenko/diktovka/issues).
- Программа не подписана: Windows и macOS предупредят об этом при первом запуске. Что нажать, написано в [инструкции](https://github.com/vladimirdeynichenko/diktovka#установка).
- На компьютерах с Intel и AMD для перевода нужен процессор с AVX2, это почти все модели новее 2015 года.

### In English
First public release. Diktovka turns speech into text on your own computer, no internet needed.
- Ctrl+~ starts and stops dictation, and the text goes to the clipboard. The shortcut can be changed.
- Russian and English speech, with punctuation and capital letters.
- Ctrl+Shift+~ dictates with translation. Russian to English is built in, 56 more languages can be downloaded in the settings.
- Windows, Linux (X11 and Wayland) and macOS 11+ (separate builds for Apple Silicon and Intel).
- Not yet tested on real Mac and Linux computers with a live microphone, only automatically on recorded speech. Please report problems in [Issues](https://github.com/vladimirdeynichenko/diktovka/issues).
- The app is not signed, so Windows and macOS warn you at the first launch. See the [instructions](https://github.com/vladimirdeynichenko/diktovka/blob/main/README.en.md#installation).
- On Intel and AMD computers, translation needs a processor with AVX2.
