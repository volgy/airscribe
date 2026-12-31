"""Regenerate the static Field Guide plots with python3 tools/guide_figures.py."""
from html import escape
from math import cos, log10, radians, sin
from pathlib import Path

DOCS = Path(__file__).resolve().parents[1] / "docs"
INK, DIM, GRID = "#e1ebef", "#a2b7c4", "#2a404e"
ES, UAT, REFERENCE = "#55eebc", "#57bcff", "#b8c5cf"


class Plot:
    def __init__(self, height, title):
        self.parts = [
            f'<svg xmlns="http://www.w3.org/2000/svg" width="1080" height="{height}" '
            f'viewBox="0 0 1080 {height}" font-family="monospace">',
            f'<title>{escape(title)}</title>',
            '<rect width="100%" height="100%" rx="10" fill="#0c171f"/>',
        ]
        self.text(32, 40, title, INK, 21)

    def text(self, x, y, value, color=INK, size=18, anchor="start"):
        self.parts.append(f'<text x="{x:.1f}" y="{y:.1f}" text-anchor="{anchor}" '
                          f'font-size="{size}" fill="{color}">{escape(str(value))}</text>')

    def line(self, x, y, u, v, color=GRID, width=1):
        self.parts.append(f'<path d="M{x:.1f} {y:.1f} L{u:.1f} {v:.1f}" '
                          f'stroke="{color}" stroke-width="{width}"/>')

    def point(self, x, y, color):
        self.parts.append(f'<circle cx="{x:.1f}" cy="{y:.1f}" r="6" fill="{color}"/>')

    def save(self, name):
        (DOCS / "figures" / f"{name}.svg").write_text("\n".join(self.parts + ["</svg>", ""]))


def spectrum():
    table = (DOCS / "aircraft.md").read_text().split("| System | MHz |")[1].split("\n\n")[0]
    rows = table.splitlines()[2:]
    end = 103 + 29 * len(rows)
    p = Plot(end + 21, "01  /  CIVIL AIRCRAFT     MHz  ·  LOG SCALE")
    p.text(1048, 40, "RX receive   /   TX transmit", DIM, 17, "end")
    p.text(213, 80, "ROLE", DIM, 16, "middle")

    def x(f):
        return 284 + 98 * (log10(f) + 1)

    for n in range(-1, 5):
        u = x(10**n)
        p.text(u, 80, 10**n, DIM, 16, "middle")
        p.line(u, 90, u, end)
    for i, row in enumerate(rows):
        name, band, role, _ = map(str.strip, row.strip("|").split("|"))
        limits = list(map(float, band.split("–")))
        y = 107 + 29*i
        color = {"1090": ES, "978": UAT}.get(band, REFERENCE)
        p.text(24, y+6, name, color, 17)
        code = {"Receive": "RX", "Transmit": "TX", "Both": "RX/TX"}[role]
        p.text(213, y+6, code, DIM, 16, "middle")
        p.text(1056, y+6, band, color, 17, "end")
        p.line(265, y, 875, y)
        a, b = x(limits[0]), x(limits[-1])
        if b-a < 10:
            p.point((a+b)/2, y, color)
        else:
            p.line(a, y, b, y, color, 10)
    p.save("spectrum")


def ppm():
    p = Plot(320, "02  /  1090ES     ENVELOPE  ·  FIRST 16 µs")
    p.text(60, 88, "PREAMBLE", REFERENCE)
    p.text(540, 88, "BYTE 0    0x8D    DF 17", ES)
    for i in range(17):
        x = 60 + 60*i
        p.line(x, 103, x, 255)
        p.text(x, 286, i, DIM, 16, "middle")
        if 8 <= i < 16:
            p.text(x+30, 134, (0x8D >> (15-i)) & 1, ES, 23, "middle")
    last = 244
    for i in range(32):
        x = 60 + 30*i
        high = i in (0, 2, 7, 9) if i < 16 else i % 2 != ((0x8D >> (15-i//2)) & 1)
        y, color = (161 if high else 244), (REFERENCE if i < 16 else ES)
        p.line(x, last, x, y, color, 4)
        p.line(x, y, x+30, y, color, 4)
        last = y
    p.save("ppm")


def phase(alias):
    p = Plot(420, "04  /  ALIASING     Fs = 2 MS/s" if alias else "03  /  UAT     TWO SAMPLES PER BIT")
    for i, step in enumerate((216, -144) if alias else (54, -54)):
        x, y, r = 280 + 520*i, 202, 108
        color = INK if alias else UAT
        p.line(x-130, y, x+130, y)
        p.line(x, y-130, x, y+130)
        p.text(x+139, y+5, "I", DIM)
        p.text(x+9, y-121, "Q", DIM)
        p.parts.append(f'<circle cx="{x}" cy="{y}" r="{r}" fill="none" stroke="{GRID}" stroke-width="2"/>')
        a, b = x, y
        for n in range(5 if alias else 2):
            t = radians(n*step)
            u, v = x+r*cos(t), y-r*sin(t)
            p.line(a, b, u, v, color, 2)
            p.point(u, v, color)
            p.text(x+(r+19)*cos(t), y-(r+19)*sin(t)+6, n, INK, 17, "middle")
            a, b = u, v
        title = (["+1.2 MHz", "−0.8 MHz"] if alias else ["BIT 1   +312.5 kHz", "BIT 0   −312.5 kHz"])[i]
        p.text(x, 368, title, color, 21, "middle")
        p.text(x, 397, f"{step:+}° per sample", INK, 18, "middle")
    p.save("alias" if alias else "phase")


if __name__ == "__main__":
    spectrum()
    ppm()
    phase(False)
    phase(True)
