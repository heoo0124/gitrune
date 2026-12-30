import math

def dec(c):
    return c / 12.92 if c <= 0.04045 else ((c + 0.055) / 1.055) ** 2.4

def enc(c):
    return c * 12.92 if c <= 0.0031308 else 1.055 * c ** (1.0 / 2.4) - 0.055

def hx(b):
    return "#%02x%02x%02x" % tuple(int(round(x)) for x in b)

# 17a linear-lane mixes (before.exe): decode operands, lerp linear, encode byte
def lin_mix(a, b2, t):
    la = [dec(x / 255.0) for x in a]
    lb = [dec(x / 255.0) for x in b2]
    return tuple(la[i] + (lb[i] - la[i]) * t for i in range(3))

def lin_mix_bytes(a, b2, t):
    lm = lin_mix(a, b2, t)
    return tuple(int(round(enc(x) * 255)) for x in lm)

def srgb_mix_bytes(a, b2, w1, w2, aa=1.0, ab=1.0):
    al = w1 * aa + w2 * ab
    out = [(x * aa * w1 + y * ab * w2) / al for x, y in zip(a, b2)]
    return al, tuple(int(round(x)) for x in out)

accent = (0x38, 0x71, 0xE1)
bgapp_d = (0x19, 0x1A, 0x1C)
fgs_d = (0xDF, 0xE1, 0xE5)
bgapp_l = (255, 255, 255)
fgs_l = (0, 0, 0)
bgpopup_d = (0x26, 0x28, 0x2C)

print("PRE(17a linear) dark branch ", hx(lin_mix_bytes(bgapp_d, accent, 0.08)))
print("PRE(17a linear) light branch", hx(lin_mix_bytes(bgapp_l, accent, 0.08)))
print("PRE(17a linear) dark hover  ", hx(lin_mix_bytes(accent, fgs_d, 0.14)))
print("PRE(17a linear) light hover ", hx(lin_mix_bytes(accent, fgs_l, 0.14)))
print("POST(17b srgb)  dark branch ", srgb_mix_bytes(accent, bgapp_d, 0.08, 0.92))
print("POST(17b srgb)  light branch", srgb_mix_bytes(accent, bgapp_l, 0.08, 0.92))
print("POST(17b srgb)  dark hover  ", srgb_mix_bytes(accent, fgs_d, 0.86, 0.14))
print("POST(17b srgb)  light hover ", srgb_mix_bytes(accent, fgs_l, 0.86, 0.14))
# old raw/255 era (pre-17a, docs): raw lerp
def raw_mix(a, b2, t):
    return tuple(a[i] + (b2[i] - a[i]) * t for i in range(3))
print("RAW era dark branch", hx(raw_mix(bgapp_d, accent, 0.08)), "light", hx(raw_mix(bgapp_l, accent, 0.08)))
print("RAW era dark hover", hx(raw_mix(accent, fgs_d, 0.14)))

# scrim pixels: source-over in sRGB on page bg
def over(base, top, a):
    return tuple(top[i] * a + base[i] * (1 - a) for i in range(3))

print("dark page #191a1c:")
print("  PRE  fake bg_popup.alpha(.6):", hx(over(bgapp_d, bgpopup_d, 0.6)))
print("  POST spec #000 a=.45       :", hx(over(bgapp_d, (0, 0, 0), 0.45)))
print("light page #ffffff:")
print("  PRE  fake #ffffff.alpha(.6):", hx(over(bgapp_l, (255, 255, 255), 0.6)))
print("  POST spec #000 a=.16       :", hx(over(bgapp_l, (0, 0, 0), 0.16)))
# welcome sidebar bg #212326 dark for sanity
print("dark sidebar #212326 POST:", hx(over((0x21, 0x23, 0x26), (0, 0, 0), 0.45)))
# hex fills of the fakes (dump lane)
print("fake dark scrim fill hex: #26282c99 ; fake light: #ffffff99")
print("spec dark: #00000073 spec light: #00000029")
