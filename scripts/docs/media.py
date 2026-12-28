# Собирает картинки и видео для README из кадров, которые сохранила сама программа
# (DIKTOVKA_CAPTURE, см. src/capture.rs). Рабочий стол и окно письма нарисованы здесь же.
#   python scripts/docs/media.py <папка с кадрами> <docs>
# В папке: ru/ en/ tr/ — плёнки диктовок («f.миллисекунды.png»), raw/ — окна list|set|langs-ru|en.png.
import glob
import os
import sys

from PIL import Image, ImageDraw, ImageFilter, ImageFont

SRC, DOCS = sys.argv[1], sys.argv[2]
FONTS = os.path.join(os.environ.get("WINDIR", "C:/Windows"), "Fonts")
GREEN = (62, 214, 92)


def font(size, name="segoeui.ttf"):
    return ImageFont.truetype(os.path.join(FONTS, name), size)


def wallpaper(w, h):
    k = 8  # пятна всё равно размыты, считаем их в маленьком размере
    im = Image.new("RGB", (w // k, h // k), (10, 26, 30))
    d = ImageDraw.Draw(im)
    for x, y, r, c in [(0.12, 0.1, 0.34, (16, 92, 88)), (0.85, 0.15, 0.3, (22, 58, 104)), (0.62, 0.95, 0.36, (20, 104, 74)), (0.08, 0.95, 0.26, (18, 44, 84)), (0.98, 0.8, 0.2, (84, 34, 62))]:
        cx, cy, q = x * w / k, y * h / k, r * w / k
        d.ellipse((cx - q, cy - q, cx + q, cy + q), fill=c)
    return im.filter(ImageFilter.GaussianBlur(w / k / 9)).resize((w, h), Image.BICUBIC).convert("RGBA")


def over(bg, top, pos):
    """Кадр окна хранит цвет, уже умноженный на прозрачность."""
    r, g, b, a = top.convert("RGBA").split()
    straight = Image.composite(Image.merge("RGB", (r, g, b)), Image.new("RGB", top.size), a.point(lambda v: 255 if v else 0))
    box = (*pos, pos[0] + top.width, pos[1] + top.height)
    under = bg.crop(box).convert("RGB")
    inv = a.point(lambda v: 255 - v)
    from PIL import ImageChops
    bg.paste(ImageChops.add(straight, ImageChops.multiply(under, Image.merge("RGB", (inv,) * 3))), pos)


def rounded(size, r):
    m = Image.new("L", (size[0] * 2, size[1] * 2), 0)
    ImageDraw.Draw(m).rounded_rectangle((0, 0, size[0] * 2 - 1, size[1] * 2 - 1), r * 2, fill=255)
    return m.resize(size, Image.LANCZOS)


def shadow(bg, box, r, blur=26, alpha=130, dy=14):
    s = Image.new("RGBA", bg.size, (0, 0, 0, 0))
    ImageDraw.Draw(s).rounded_rectangle((box[0], box[1] + dy, box[2], box[3] + dy), r, fill=(0, 0, 0, alpha))
    bg.alpha_composite(s.filter(ImageFilter.GaussianBlur(blur)))


def glass(bg, shot, pos, radius=20):
    """Окно программы: матовое стекло поверх обоев."""
    box = (*pos, pos[0] + shot.width, pos[1] + shot.height)
    shadow(bg, box, radius)
    pane = bg.crop(box).filter(ImageFilter.GaussianBlur(30))
    over(pane, shot, (0, 0))
    bg.paste(pane, pos, rounded(shot.size, radius))
    ImageDraw.Draw(bg).rounded_rectangle(box, radius, outline=(120, 135, 132), width=1)


def window(name, lang):
    return Image.open(f"{SRC}/raw/{name}-{lang}.png").convert("RGBA")


def film(name):
    return sorted((int(p.split(".")[-2]), p) for p in glob.glob(f"{SRC}/{name}/f.*.png"))


def at(frames, ms):
    return Image.open(min(frames, key=lambda f: abs(f[0] - ms))[1]).convert("RGBA")


def keys(d, x, y, names, pressed=False):
    f = font(26, "seguisb.ttf")
    for i, n in enumerate(names):
        if i:
            d.text((x + 9, y + 9), "+", font=f, fill=(170, 190, 188))
            x += 36
        w = max(54, int(d.textlength(n, font=f)) + 34)
        dy = 3 if pressed else 0
        d.rounded_rectangle((x, y + 4, x + w, y + 56), 11, fill=(8, 14, 15))
        d.rounded_rectangle((x, y + dy, x + w, y + 50 + dy), 11, fill=(38, 94, 58) if pressed else (40, 50, 51), outline=GREEN if pressed else (104, 120, 118), width=2)
        d.text((x + w / 2, y + 25 + dy), n, font=f, fill="white", anchor="mm")
        x += w
    return x


def wrap(d, text, f, w):
    lines = [""]
    for word in text.split():
        t = (lines[-1] + " " + word).strip()
        if d.textlength(t, font=f) <= w:
            lines[-1] = t
        else:
            lines.append(word)
    return lines


T = {
    "ru": dict(title="Новое письмо", to="Кому", who="Команда проекта", subj="Тема", what="Макет сайта",
               start="Начать диктовку", talk="Говорите: текст появляется сразу", stop="Закончить", paste="Вставить куда угодно",
               text="Коллеги, макет сайта готов. Посмотрите его, пожалуйста, до пятницы и пришлите свои замечания. В понедельник начинаем вёрстку."),
    "en": dict(title="New message", to="To", who="Project team", subj="Subject", what="Website design",
               start="Start dictation", talk="Speak: the text appears as you go", stop="Finish", paste="Paste it anywhere",
               text="Hello everyone, the website design is ready. Please take a look by Friday and send me your comments. We start building it on Monday."),
}
W, H = 1280, 720


def desktop(lang):
    s, bg = T[lang], wallpaper(W, H)
    box = (70, 48, 930, 470)
    shadow(bg, box, 16)
    d = ImageDraw.Draw(bg)
    d.rounded_rectangle(box, 16, fill=(247, 248, 250))
    d.rounded_rectangle((70, 48, 930, 100), 16, fill=(232, 235, 238), corners=(True, True, False, False))
    d.text((94, 74), s["title"], font=font(21, "seguisb.ttf"), fill=(52, 58, 64), anchor="lm")
    for i in range(3):
        d.ellipse((836 + i * 28, 67, 850 + i * 28, 81), fill=(190, 196, 202))
    for y, k, v in [(130, s["to"], s["who"]), (178, s["subj"], s["what"])]:
        d.text((94, y), k, font=font(21), fill=(136, 144, 152), anchor="lm")
        d.text((190, y), v, font=font(21), fill=(40, 46, 52), anchor="lm")
        d.line((94, y + 24, 906, y + 24), fill=(224, 228, 232), width=1)
    return bg


def demo(lang):
    s, base, shots = T[lang], desktop(lang), film(lang)
    # Конец записи — первый кадр, где красной заливки уже нет.
    def red(p):
        im = Image.open(p).convert("RGBA")
        r, g, b, _ = im.getpixel((im.width - 81, im.height - 81 + 38))
        return r > 150 and g < 110
    talk = [t for t, p in shots[::12] if red(p)]
    end, last = max(talk), shots[-1][0]
    lead, step, f = 1500, 80, font(27)
    stop, paste = lead + end, lead + end + 2300
    out, times = [], []
    for ms in range(0, paste + 3200, step):
        im = base.copy()
        d = ImageDraw.Draw(im)
        x, y = 94, 226
        if ms >= paste:
            for line in wrap(d, s["text"], f, 800):
                d.text((94, y), line, font=f, fill=(32, 38, 44))
                x, y = 94 + d.textlength(line, font=f), y + 40
            y -= 40
        if ms // 520 % 2 == 0:
            d.rectangle((x + 3, y + 5, x + 5, y + 36), fill=(40, 46, 52))
        if lead <= ms <= min(paste - 300, lead + last):
            p = at(shots, ms - lead)
            over(im, p, (W - p.width - 10, H - p.height - 10))
        d = ImageDraw.Draw(im)
        near = lambda t: 0 <= ms - t + 250 < 450
        if ms < lead + 900:
            cap, k, on = s["start"], ["Ctrl", "~"], near(lead)
        elif ms < stop - 700:
            cap, k, on = s["talk"], None, False
        elif ms < paste - 1000:
            cap, k, on = s["stop"], ["Ctrl", "~"], near(stop)
        else:
            cap, k, on = s["paste"], ["Ctrl", "V"], near(paste)
        if k:
            keys(d, 70, 566, k, on)
        # Подпись не должна заходить под текст рядом со значком.
        for i, line in enumerate(wrap(d, cap, font(23), 400)):
            d.text((70, (640 if k else 590) + i * 32), line, font=font(23), fill=(214, 228, 225))
        out.append(im.convert("RGB"))
        times.append(step)
    times[-1] = 1500
    path = f"{DOCS}/demo-{lang}.webp"
    out[0].save(path, save_all=True, append_images=out[1:], duration=times, loop=0, quality=80, method=4)
    print(path, len(out), sum(times) / 1000, os.path.getsize(path) // 1024, "КБ")


def pictures(lang):
    for name in ("list", "set", "langs"):
        shot = window(name, lang)
        bg = wallpaper(shot.width + 160, shot.height + 160)
        glass(bg, shot, (80, 80))
        bg.convert("RGB").save(f"{DOCS}/{name}-{lang}.webp", quality=88, method=6)


def badge():
    shots = film("tr")
    p = at(shots, 7000)
    bg = wallpaper(880, 230)
    over(bg, p, (880 - p.width - 60, 34))
    bg.convert("RGB").save(f"{DOCS}/translate.webp", quality=90, method=6)


def banner(lang):
    bg = wallpaper(W, 640)
    shot = window("list", lang)
    shot = shot.crop((0, 0, shot.width, 582)).resize((610, 423), Image.LANCZOS)
    glass(bg, shot, (624, 50))
    p = at(film(lang), 2700)
    over(bg, p, (W - p.width - 18, 640 - p.height - 0))
    bg.alpha_composite(Image.open(f"{DOCS}/icon.png").convert("RGBA").resize((112, 112), Image.LANCZOS), (70, 96))
    d = ImageDraw.Draw(bg)
    name, lines = {"ru": ("Диктовка", ["Голос превращается в текст", "без интернета"]), "en": ("Diktovka", ["Turns your voice into text,", "fully offline"])}[lang]
    d.text((68, 214), name, font=font(96, "segoeuib.ttf"), fill="white")
    for i, l in enumerate(lines):
        d.text((74, 352 + i * 44), l, font=font(34), fill=(222, 236, 233))
    d.text((76, 470), "Windows  ·  macOS  ·  Linux", font=font(26), fill=(150, 178, 174))
    bg.convert("RGB").save(f"{DOCS}/banner-{lang}.png", optimize=True)


for l in ("ru", "en"):
    pictures(l)
    banner(l)
    if "--no-video" not in sys.argv:
        demo(l)
badge()
