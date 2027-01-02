"""The banner of the front page, which GitHub also shows when somebody shares the link: a slice of each look of the sky, the icon and the name.  python docs/social.py (after docs/make.sh)"""
from PIL import Image, ImageDraw, ImageFilter, ImageFont

W, H, AT = 1280, 640, "target/public/sky/shots/sky-%d.png"
out = Image.new("RGB", (W, H), (7, 9, 16))
# Which look, and the middle of its slice in the picture of 1600 x 900.
slices = [(0, 800, 520), (3, 560, 560), (1, 860, 520), (4, 330, 560), (5, 800, 560), (2, 760, 520), (8, 820, 560)]
lean, wide = 92, (W + 92) / len(slices)
for i, (n, cx, cy) in enumerate(slices):
    p = Image.open(AT % n).convert("RGB")
    w, h = int(wide + lean) + 4, H
    s = 430 / H  # a little closer than it is
    part = p.crop((int(cx - w * s / 2), int(cy - 215), int(cx + w * s / 2), int(cy + 215))).resize((w, h), Image.LANCZOS)
    x = int(i * wide - lean)
    m = Image.new("L", (w * 4, h * 4), 0)
    g = 5 * 4
    ImageDraw.Draw(m).polygon([(lean * 4 + g, 0), (w * 4 - g, 0), (w * 4 - lean * 4 - g, h * 4), (g, h * 4)], fill=255)
    out.paste(part, (x, 0), m.resize((w, h), Image.LANCZOS))
# Darker where the name is.
dark = Image.new("L", (1, H))
for y in range(H):
    dark.putpixel((0, y), int(255 * min(1, max(0, (y / H - 0.30) / 0.42)) ** 1.15 * 0.97))
out.paste(Image.new("RGB", (W, H), (7, 9, 16)), (0, 0), dark.resize((W, H)))
icon = Image.open("assets/icon-source/icon-512.png").convert("RGBA").resize((148, 148), Image.LANCZOS)
out.paste(icon, (72, 436), icon)
d = ImageDraw.Draw(out)
font = lambda size, bold: ImageFont.truetype("C:/Windows/Fonts/" + ("seguisb.ttf" if bold else "segoeui.ttf"), size)
d.text((250, 434), "Bowerbird", font=font(82, True), fill=(255, 255, 255))
d.text((255, 540), "A home screen for your own things, on Windows", font=font(30, False), fill=(196, 204, 222))
out.save("target/public/social.png")
out.save("docs/banner.webp", quality=92)
