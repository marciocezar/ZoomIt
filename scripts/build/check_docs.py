"""Verifica a documentação Markdown do RustZoom.

- Todo link relativo `[texto](caminho)` precisa apontar para um arquivo existente.
- Todo diagrama `diagrams/drawio/*.drawio` precisa ter o PNG exportado.
Sai com código 1 se encontrar problemas. Sem dependências externas.
"""

import pathlib
import re
import sys
import urllib.parse

ROOT = pathlib.Path(__file__).resolve().parents[2]
LINK = re.compile(r"(?<!!)\[[^\]]*\]\(([^)\s]+)(?:\s+\"[^\"]*\")?\)|!\[[^\]]*\]\(([^)\s]+)\)")
SKIP_DIRS = {"target", "dist", ".git", "node_modules"}


def markdown_files():
    for p in ROOT.rglob("*.md"):
        if not SKIP_DIRS.intersection(p.relative_to(ROOT).parts):
            yield p


def main() -> int:
    problems = []
    count = 0
    for md in markdown_files():
        text = md.read_text(encoding="utf-8")
        # Ignora blocos de código.
        text = re.sub(r"```.*?```", "", text, flags=re.S)
        for m in LINK.finditer(text):
            target = m.group(1) or m.group(2)
            if re.match(r"^[a-z][a-z0-9+.-]*:", target) or target.startswith("#"):
                continue  # URL externa ou âncora local
            path = urllib.parse.unquote(target.split("#", 1)[0])
            if not path:
                continue
            count += 1
            if not (md.parent / path).exists():
                problems.append(f"{md.relative_to(ROOT)}: link quebrado -> {target}")

    drawio = ROOT / "diagrams" / "drawio"
    for d in sorted(drawio.glob("*.drawio")):
        png = ROOT / "diagrams" / "png" / (d.stem + ".png")
        if not png.exists():
            problems.append(f"{d.relative_to(ROOT)}: PNG ausente ({png.relative_to(ROOT)})")

    for p in problems:
        print(p)
    print(f"{count} links relativos verificados; {len(problems)} problema(s).")
    return 1 if problems else 0


if __name__ == "__main__":
    sys.exit(main())
