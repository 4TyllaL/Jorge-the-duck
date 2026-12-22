"""Gera as imagens do README (docs/*.svg) a partir dos desenhos do app."""
import pathlib
import re
from xml.sax.saxutils import escape

from make_icon import PALETTE

ROOT = pathlib.Path(__file__).resolve().parent.parent
SRC = (ROOT / "src" / "sprite.rs").read_text(encoding="utf-8")
COLORS = {**PALETTE, "M": (118, 38, 24)}
BG, CARD, LINE = "#16181d", "#1d2027", "#343843"
INK, SOFT, MUTED, YELLOW = "#f6f1e4", "#c9ccd4", "#8a8f9b", "#ffd43b"
W = 1200

STYLE = """<style>
.serif{font-family:Georgia,'Times New Roman',serif}
.sans{font-family:'Segoe UI',-apple-system,Helvetica,Arial,sans-serif}
.a{animation:a 5s steps(1) infinite}.b{opacity:0;animation:b 5s steps(1) infinite}
@keyframes a{0%{opacity:1}80%{opacity:0}92%{opacity:1}}
@keyframes b{0%{opacity:0}80%{opacity:1}92%{opacity:0}}
@media (prefers-reduced-motion:reduce){.a,.b{animation:none}}
</style>"""


def rows_of(frame):
    block = SRC.split(f"pub const {frame}")[1].split("];")[0]
    rows = re.findall(r'"([.A-Za-z]{36})"', block)
    assert len(rows) == 32, frame
    return rows


def duck(frame, cx, floor, scale, cls=""):
    """Pato centrado em cx, com a última linha desenhada apoiada em floor."""
    rows = rows_of(frame)
    base = max(j for j, r in enumerate(rows) if set(r) - {".", "G"})
    x, y = cx - 18 * scale, floor - (base + 1) * scale
    paths = {}
    for j, row in enumerate(rows):
        for m in re.finditer(r"([A-FH-Za-z])\1*", row):  # G é a sombra
            n = len(m[0]) * scale
            paths.setdefault(m[1], []).append(f"M{x + m.start() * scale} {y + j * scale}h{n}v{scale}h-{n}z")
    body = "".join(f'<path fill="#%02x%02x%02x" d="{"".join(d)}"/>' % COLORS[c] for c, d in paths.items())
    return f'<g class="{cls}" shape-rendering="crispEdges">{body}</g>'


def text(x, y, content, size, fill=SOFT, cls="sans", extra=""):
    return f'<text class="{cls}" x="{x}" y="{y}" font-size="{size}" fill="{fill}" {extra}>{escape(content)}</text>'


def heading(kicker, title):
    return (text(64, 82, kicker, 18, YELLOW, extra='letter-spacing="4"')
            + text(64, 134, title, 44, INK, "serif"))


def save(name, height, label, body):
    svg = (f'<svg xmlns="http://www.w3.org/2000/svg" width="{W}" height="{height}" viewBox="0 0 {W} {height}" '
           f'role="img" aria-label="{escape(label)}">\n{STYLE}\n'
           f'<rect width="{W}" height="{height}" rx="20" fill="{BG}"/>\n{body}\n</svg>\n')
    (ROOT / "docs" / f"{name}.svg").write_text(svg, encoding="utf-8", newline="\n")


def banner():
    floor = 344
    body = [
        text(80, 170, "Jorge the Duck", 72, INK, "serif"),
        f'<rect x="82" y="196" width="56" height="4" fill="{YELLOW}"/>',
        text(80, 246, "Um pato de borracha que mora no seu Windows", 25),
        text(80, 282, "e ouve o bug até você achar a resposta.", 25),
        f'<rect y="{floor}" width="{W}" height="1" fill="{LINE}"/>',
        text(80, 389, "NT STUDIO", 16, MUTED, extra='letter-spacing="3"'),
        text(1120, 389, "Bro, it’s just a duck.", 18, MUTED, "serif", 'font-style="italic" text-anchor="end"'),
        f'<rect x="724" y="42" width="396" height="54" rx="12" fill="{INK}"/><path d="M946 95h24l-12 13z" fill="{INK}"/>',
        text(922, 76, "Explica essa linha pra mim, devagar.", 20, BG, extra='text-anchor="middle"'),
        duck("IDLE_FRAME", 958, floor, 8, "a"),
        duck("SQUEEZE1_FRAME", 958, floor, 8, "b"),
    ]
    save("banner", 420, "Jorge the Duck, um pato de borracha na barra de tarefas, dizendo: "
         "Explica essa linha pra mim, devagar.", "\n".join(body))


def interactions():
    cards = [
        ("IDLE_FRAME", "Clique", ["Ele responde com uma", "pergunta ou um palpite."]),
        ("SQUEEZE2_FRAME", "Aperte", ["Amassa aos poucos e volta", "balançando quando você solta."]),
        ("LAND_FRAME", "Arremesse", ["Voa, quica nas bordas e", "para na barra de tarefas."]),
    ]
    body = [heading("NA SUA MESA", "Feito para ser mexido")]
    for i, (frame, title, lines) in enumerate(cards):
        x = 64 + i * 364
        cx = x + 172
        body.append(f'<rect x="{x}" y="176" width="344" height="340" rx="14" fill="{CARD}"/>')
        body.append(f'<rect x="{x + 56}" y="370" width="232" height="1" fill="{LINE}"/>')
        if title == "Arremesse":  # no ar, inclinado, com rastro
            body.append(f'<g transform="rotate(14 {cx + 14} 290)">{duck(frame, cx + 14, 350, 5)}</g>')
            body += [f'<rect x="{cx - 130 + dx}" y="{y}" width="{n}" height="5" fill="{MUTED}"/>'
                     for dx, y, n in ((20, 270, 30), (0, 300, 45), (25, 330, 25))]
        else:
            body.append(duck(frame, cx, 370, 5))
        body.append(text(cx, 424, title, 32, INK, "serif", 'text-anchor="middle"'))
        body += [text(cx, 462 + j * 30, line, 21, extra='text-anchor="middle"') for j, line in enumerate(lines)]
    save("interacoes", 564, "Feito para ser mexido. Clique: ele responde. Aperte: amassa e volta balançando. "
         "Arremesse: voa, quica nas bordas e para na barra de tarefas.", "\n".join(body))


def debug():
    questions = [
        "O que você esperava que acontecesse?",
        "E o que aconteceu de verdade?",
        "Você consegue reproduzir o problema?",
        "Qual foi a última coisa que você mudou antes disso começar?",
        "Você já conseguiu descobrir onde o problema começa?",
    ]
    body = [heading("MODO DEBUG", "Cinco perguntas. Nenhuma resposta gravada.")]
    for i, question in enumerate(questions):
        y = 204 + i * 68
        body.append(f'<rect x="64" y="{y - 26}" width="1072" height="1" fill="{LINE}"/>')
        body.append(text(64, y + 20, f"{i + 1:02}", 30, YELLOW, "serif"))
        body.append(text(144, y + 18, question, 27, INK))
    save("debug", 560, "Modo Debug. Cinco perguntas, nenhuma resposta gravada: " + " ".join(questions), "\n".join(body))


def behaviors():
    columns = [
        ("Estátua", ["Fica exatamente onde", "você deixou."]),
        ("Passeador", ["Dá uma volta, olha em", "volta e retorna."]),
        ("Explorador", ["Está em todo lugar,", "sem ninguém pedir."]),
    ]
    body = [heading("TEMPERAMENTO", "Você decide quanto ele se mexe")]
    for i, (title, lines) in enumerate(columns):
        x = 64 + i * 364
        body.append(f'<rect x="{x}" y="180" width="40" height="3" fill="{YELLOW}"/>')
        body.append(text(x, 230, title, 32, INK, "serif"))
        body += [text(x, 270 + j * 30, line, 21) for j, line in enumerate(lines)]
    body.append(f'<rect x="64" y="340" width="1072" height="1" fill="{LINE}"/>')
    body.append(text(64, 388, "Modo Trash, desligado por padrão: para quem prefere ser julgado.", 22, MUTED,
                     "serif", 'font-style="italic"'))
    save("temperamento", 424, "Você decide quanto ele se mexe. Estátua: fica onde você deixou. Passeador: dá uma "
         "volta e retorna. Explorador: está em todo lugar. Modo Trash desligado por padrão.", "\n".join(body))


if __name__ == "__main__":
    banner()
    interactions()
    debug()
    behaviors()
