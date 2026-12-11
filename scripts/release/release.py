#!/usr/bin/env python3
"""Versão e publicação dos pacotes do XoomIt na pasta downloads/.

Uso (normalmente pelo make):
  python3 scripts/release/release.py version               mostra a versão atual
  python3 scripts/release/release.py version 0.2.0         troca a versão em todos os arquivos
  python3 scripts/release/release.py publish 0.2.0 [--no-push] [--no-linux]
  python3 scripts/release/release.py index                 regera os índices de downloads/

publish:
  1. troca a versão, se for outra (Cargo, Makefile, make.ps1, recursos do .exe, CHANGELOG);
  2. gera os pacotes que ESTE host consegue gerar:
       Windows -> XoomIt-windows-x86_64.zip
       macOS   -> XoomIt-macos-arm64.dmg
       Linux   -> XoomIt-linux-<arch>.tar.gz e xoomit_<arch>.deb
     e, fora do Linux com Docker disponível, os de Linux x86_64 e aarch64 (container);
  3. copia para downloads/ com nomes fixos (os links do README não mudam);
  4. atualiza downloads/manifest.json, downloads/README.md, downloads/SHA256SUMS.txt
     e a seção de downloads do README.md;
  5. commit, tag v<versão> e push (sem --no-push).

Rodar o publish da mesma versão em outro sistema acrescenta os pacotes daquele sistema.
"""
import datetime
import hashlib
import json
import os
import platform
import re
import shutil
import subprocess
import sys
import time

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", ".."))
DOWNLOADS = os.path.join(ROOT, "downloads")
DIST = os.path.join(ROOT, "dist")
MANIFEST = os.path.join(DOWNLOADS, "manifest.json")
SEMVER = re.compile(r"^\d+\.\d+\.\d+$")
README_START = "<!-- downloads:start -->"
README_END = "<!-- downloads:end -->"

# Arquivo publicado -> (sistema, descrição). A ordem é a das tabelas.
FILES = [
    ("XoomIt-windows-x86_64.zip", "Windows", "x86_64 (ZIP com instalador por usuário)"),
    ("XoomIt-macos-arm64.dmg", "macOS", "Apple Silicon (DMG)"),
    ("XoomIt-linux-x86_64.tar.gz", "Linux", "x86_64 (tar.gz, instala em ~/.local)"),
    ("xoomit_amd64.deb", "Linux", "x86_64 (Debian/Ubuntu .deb)"),
    ("XoomIt-linux-aarch64.tar.gz", "Linux", "ARM64 (tar.gz, instala em ~/.local)"),
    ("xoomit_arm64.deb", "Linux", "ARM64 (Debian/Ubuntu .deb)"),
]


def die(msg):
    print("erro: " + msg, file=sys.stderr)
    sys.exit(1)


def run(argv, env=None, check=True, capture=False):
    print("> " + " ".join(argv), flush=True)
    r = subprocess.run(argv, cwd=ROOT, env=env, text=True,
                       stdout=subprocess.PIPE if capture else None)
    if check and r.returncode != 0:
        die("comando falhou (%d): %s" % (r.returncode, " ".join(argv)))
    return r


def git(*args):
    r = subprocess.run(["git"] + list(args), cwd=ROOT, text=True,
                       stdout=subprocess.PIPE, stderr=subprocess.PIPE)
    return r.returncode, r.stdout.strip()


def has(cmd):
    return shutil.which(cmd) is not None


# ------------------------------------------------------------------ versão
def read(path):
    with open(os.path.join(ROOT, path), "r", encoding="utf-8", newline="") as f:
        return f.read()


def write(path, text):
    with open(os.path.join(ROOT, path), "w", encoding="utf-8", newline="") as f:
        f.write(text)


def current_version():
    m = re.search(r'\[workspace\.package\][^\[]*?\nversion = "([^"]+)"', read("Cargo.toml"))
    if not m:
        die("versão não encontrada em Cargo.toml ([workspace.package])")
    return m.group(1)


def sub(path, pattern, repl, count=1, flags=0):
    text = read(path)
    new, n = re.subn(pattern, repl, text, count=count, flags=flags)
    if n == 0:
        die("padrão não encontrado em %s: %s" % (path, pattern))
    if new != text:
        write(path, new)


VERSION_FILES = [
    "Cargo.toml", "Cargo.lock", "Makefile", "make.ps1", "CHANGELOG.md",
    "apps/xoomit/resources/xoomit.rc", "apps/xoomit/resources/xoomit.manifest",
    "scripts/release/package-windows.ps1", "scripts/release/package-macos.sh",
    "scripts/release/package-linux.sh", "scripts/release/install-macos.sh",
    "scripts/release/install-linux.sh",
]


def set_version(new):
    if not SEMVER.match(new):
        die("versão inválida '%s' (use MAIOR.MENOR.CORREÇÃO, ex.: 0.2.0)" % new)
    old = current_version()
    if old == new:
        print("versão já é %s" % new)
        return False
    a, b, c = new.split(".")
    ov = re.escape(old)
    sub("Cargo.toml", r'(\[workspace\.package\][^\[]*?\nversion = ")[^"]+"', r'\g<1>%s"' % new)
    sub("Cargo.lock", r'(name = "xoomit(?:-core|-render)?"\r?\nversion = ")[^"]+"', r'\g<1>%s"' % new, count=0)
    sub("Makefile", r"(?m)^VERSION := \S+", "VERSION := " + new)
    sub("make.ps1", r"(?m)^\$Version = '[^']+'", "$Version = '%s'" % new)
    rc = "apps/xoomit/resources/xoomit.rc"
    sub(rc, r"(?m)^(FILEVERSION|PRODUCTVERSION) \d+,\d+,\d+,\d+", r"\g<1> %s,%s,%s,0" % (a, b, c), count=0)
    sub(rc, r'(VALUE "(?:File|Product)Version", ")[^"]+"', r'\g<1>%s"' % new, count=0)
    sub("apps/xoomit/resources/xoomit.manifest", r'(assemblyIdentity[^>]*version=")[^"]+"', r'\g<1>%s.0"' % new)
    sub("scripts/release/package-windows.ps1", r"(\$Version = ')%s'" % ov, r"\g<1>%s'" % new)
    sub("scripts/release/package-macos.sh", r"(VERSION=\$\{1:-)%s\}" % ov, r"\g<1>%s}" % new)
    sub("scripts/release/package-linux.sh", r"(VERSION=\$\{1:-)%s\}" % ov, r"\g<1>%s}" % new)
    sub("scripts/release/install-macos.sh", r"(?m)^VERSION=%s$" % ov, "VERSION=" + new)
    sub("scripts/release/install-linux.sh", r"(?m)^VERSION=%s$" % ov, "VERSION=" + new)
    # CHANGELOG: o que está em [Não lançado] passa a ser desta versão.
    cl = read("CHANGELOG.md")
    if "## [%s]" % new not in cl and "## [Não lançado]" in cl:
        today = datetime.date.today().isoformat()
        write("CHANGELOG.md", cl.replace("## [Não lançado]",
                                         "## [Não lançado]\n\n## [%s] — %s" % (new, today), 1))
    print("versão: %s -> %s" % (old, new))
    return True


# ----------------------------------------------------------------- pacotes
def mac_identity():
    if os.environ.get("SIGN_IDENTITY"):
        return os.environ["SIGN_IDENTITY"]
    r = subprocess.run(["security", "find-identity", "-v", "-p", "codesigning"],
                       text=True, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL)
    # Só "Developer ID Application" + notarização passa no Gatekeeper de outros
    # Macs; "Apple Development" é para uso local e o DMG baixado é bloqueado
    # ("a Apple não pôde verificar se está livre de malware").
    for kind in ('"Developer ID Application:', '"Apple Development:'):
        for line in r.stdout.splitlines():
            if kind in line:
                return line.split()[1]
    return "-"


def warn_gatekeeper(identity):
    lines = subprocess.run(["security", "find-identity", "-v", "-p", "codesigning"],
                           text=True, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL).stdout
    devid = any(identity in l and '"Developer ID Application:' in l for l in lines.splitlines())
    if devid and os.environ.get("NOTARY_PROFILE"):
        return
    print("! AVISO: o DMG não será notarizado (requer certificado Developer ID e NOTARY_PROFILE).\n"
          "  Em outros Macs o Gatekeeper vai bloquear com a mensagem de \"malware\";\n"
          "  o usuário terá de usar Ajustes > Privacidade e Segurança > \"Abrir mesmo assim\".",
          flush=True)


def docker_ready():
    if not has("docker"):
        return False
    ok = lambda: subprocess.run(["docker", "info"], stdout=subprocess.DEVNULL,
                                stderr=subprocess.DEVNULL).returncode == 0
    if ok():
        return True
    if platform.system() == "Darwin" and os.path.isdir("/Applications/Docker.app"):
        print("> abrindo o Docker Desktop (até 2 min)...", flush=True)
        subprocess.run(["open", "-ga", "Docker"])
        for _ in range(60):
            time.sleep(2)
            if ok():
                return True
    return False


def build_packages(version, with_linux):
    """Gera os pacotes deste host; devolve [(arquivo em dist, nome publicado)]."""
    host = platform.system()
    out = []
    if host == "Windows":
        run(["powershell.exe", "-NoProfile", "-ExecutionPolicy", "Bypass", "-File",
             "scripts/release/package-windows.ps1", "-Version", version])
        out.append(("XoomIt-%s-windows-x86_64.zip" % version, "XoomIt-windows-x86_64.zip"))
    elif host == "Darwin":
        ident = mac_identity()
        warn_gatekeeper(ident)
        env = dict(os.environ, SIGN_IDENTITY=ident)
        run(["sh", "scripts/release/package-macos.sh", version], env=env)
        out.append(("XoomIt-%s-macos-arm64.dmg" % version, "XoomIt-macos-arm64.dmg"))
    elif host == "Linux":
        run(["sh", "scripts/release/package-linux.sh", version])
        arch = platform.machine()
        deb = {"x86_64": "amd64", "aarch64": "arm64"}.get(arch, arch)
        out.append(("XoomIt-%s-linux-%s.tar.gz" % (version, arch), "XoomIt-linux-%s.tar.gz" % arch))
        if os.path.exists(os.path.join(DIST, "xoomit_%s_%s.deb" % (version, deb))):
            out.append(("xoomit_%s_%s.deb" % (version, deb), "xoomit_%s.deb" % deb))
    else:
        die("sistema não suportado: " + host)

    if host != "Linux" and with_linux:
        if docker_ready() and has("sh"):
            for plat, arch, deb in (("linux/amd64", "x86_64", "amd64"), ("linux/arm64", "aarch64", "arm64")):
                run(["sh", "scripts/release/package-linux-docker.sh", version, plat])
                out.append(("XoomIt-%s-linux-%s.tar.gz" % (version, arch), "XoomIt-linux-%s.tar.gz" % arch))
                out.append(("xoomit_%s_%s.deb" % (version, deb), "xoomit_%s.deb" % deb))
        else:
            print("aviso: Docker indisponível; pacotes Linux não gerados (use --no-linux para silenciar)")
    return out


# ----------------------------------------------------------------- índices
def sha256(path):
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def load_manifest():
    if os.path.exists(MANIFEST):
        with open(MANIFEST, encoding="utf-8") as f:
            return json.load(f)
    return {}


def repo_raw_base():
    _, url = git("remote", "get-url", "origin")
    m = re.search(r"github\.com[:/]([^/]+)/([^/.]+?)(?:\.git)?$", url)
    _, branch = git("rev-parse", "--abbrev-ref", "HEAD")
    if not m:
        return None
    return "https://github.com/%s/%s/raw/%s/downloads/" % (m.group(1), m.group(2), branch or "main")


def human(n):
    return "%.1f MB" % (n / 1e6) if n >= 1e6 else "%d KB" % (n // 1000)


def write_indexes():
    man = load_manifest()
    base = repo_raw_base()
    rows, sums = [], []
    for name, osname, desc in FILES:
        e = man.get(name)
        if not e or not os.path.exists(os.path.join(DOWNLOADS, name)):
            continue
        rows.append((name, osname, desc, e))
        sums.append("%s  %s" % (e["sha256"], name))
    with open(os.path.join(DOWNLOADS, "SHA256SUMS.txt"), "w", encoding="utf-8", newline="\n") as f:
        f.write("\n".join(sums) + ("\n" if sums else ""))

    def table(link):
        t = ["| Sistema | Pacote | Versão | Tamanho | Gerado em |", "|---|---|---|---|---|"]
        for name, osname, desc, e in rows:
            t.append("| %s | [%s](%s) · %s | %s | %s | %s |" % (
                osname, name, link(name), desc, e["version"], human(e["size"]), e["date"]))
        have = {r[0] for r in rows}
        for name, osname, desc in FILES:
            if name not in have:
                t.append("| %s | %s · %s | pendente: rode `make publish` num %s | — | — |" % (
                    osname, name, desc, osname))
        return "\n".join(t)

    versions = sorted({e["version"] for _, _, _, e in rows})
    mixed = "" if len(versions) <= 1 else (
        "\n> Versões diferentes entre sistemas: rode `make publish VERSION=%s` no sistema que ficou para trás.\n"
        % versions[-1])

    page = """# Downloads do XoomIt

Gerado por `make publish VERSION=<versão>` (`scripts/release/release.py`). Não edite à mão.
Cada sistema gera os próprios pacotes; o Mac gera também os de Linux (via Docker).
{mixed}
{table}

Conferir a integridade: `shasum -a 256 -c SHA256SUMS.txt` (macOS/Linux) ou
`Get-FileHash <arquivo> -Algorithm SHA256` (Windows) e compare com [SHA256SUMS.txt](SHA256SUMS.txt).
Versões anteriores: tags `v<versão>` do git.

## Instalar

**Windows:** extraia o ZIP e rode `powershell -ExecutionPolicy Bypass -File install.ps1` (por usuário,
sem administrador; `-Autostart` inicia com o Windows). Ou execute `xoomit.exe` direto.

**macOS (Apple Silicon):** abra o DMG e arraste o XoomIt para Aplicativos. O pacote não é notarizado:
na primeira abertura, use Ajustes › Privacidade e Segurança › "Abrir mesmo assim", ou rode
`xattr -dr com.apple.quarantine /Applications/XoomIt.app`. Depois conceda a Gravação de Tela.

**Linux:** `tar xzf XoomIt-linux-<arch>.tar.gz && sh XoomIt-*/install.sh` (instala em `~/.local`,
sem sudo; `--autostart` inicia com a sessão). Debian/Ubuntu: `sudo apt install ./xoomit_<arch>.deb`.
Compilado em Debian 12 (glibc 2.36): roda em Debian 12+, Ubuntu 22.10+ e equivalentes.

Detalhes: [Instalação](../docs/development/Installation.md).
""".format(mixed=mixed, table=table(lambda n: n) if rows else "_Nenhum pacote publicado ainda._")
    with open(os.path.join(DOWNLOADS, "README.md"), "w", encoding="utf-8", newline="\n") as f:
        f.write(page)

    # Seção do README principal, entre os marcadores.
    link = (lambda n: base + n) if base else (lambda n: "downloads/" + n)
    section = "%s\n%s\n\nTodos os pacotes, checksums e instruções: [downloads/](downloads/README.md).%s\n%s" % (
        README_START, table(link) if rows else "_Nenhum pacote publicado ainda._", mixed.rstrip(), README_END)
    readme = read("README.md")
    pat = re.compile(re.escape(README_START) + r".*?" + re.escape(README_END), re.S)
    if not pat.search(readme):
        die("marcadores %s/%s não encontrados no README.md" % (README_START, README_END))
    write("README.md", pat.sub(lambda _: section, readme))
    print("índices atualizados: downloads/README.md, downloads/SHA256SUMS.txt, README.md")


# ------------------------------------------------------------------ publish
def publish(version, push, with_linux):
    if not SEMVER.match(version):
        die("versão inválida '%s'" % version)
    if push:
        git("fetch", "--quiet", "origin")
        code, behind = git("rev-list", "--count", "HEAD..@{u}")
        if code == 0 and behind not in ("", "0"):
            die("o branch está %s commit(s) atrás do remoto: rode 'git pull' antes" % behind)
    set_version(version)
    built = build_packages(version, with_linux)
    os.makedirs(DOWNLOADS, exist_ok=True)
    man = load_manifest()
    today = datetime.date.today().isoformat()
    for src, dst in built:
        p = os.path.join(DIST, src)
        if not os.path.exists(p):
            die("pacote esperado não foi gerado: dist/" + src)
        shutil.copyfile(p, os.path.join(DOWNLOADS, dst))
        man[dst] = {"version": version, "sha256": sha256(p), "size": os.path.getsize(p), "date": today}
        print("publicado: downloads/%s (%s)" % (dst, human(man[dst]["size"])))
    with open(MANIFEST, "w", encoding="utf-8", newline="\n") as f:
        json.dump(man, f, indent=2, sort_keys=True)
        f.write("\n")
    write_indexes()

    paths = ["downloads", "README.md"] + VERSION_FILES
    run(["git", "add", "--"] + paths)
    code, _ = git("diff", "--cached", "--quiet", "--")
    if code == 0:
        print("nada mudou para commitar")
        return
    label = ", ".join(sorted({osname for name, osname, _ in FILES if name in [d for _, d in built]}))
    run(["git", "commit", "-m", "Release v%s: pacotes %s\n\nGerado por make publish VERSION=%s." % (
        version, label or "-", version), "--"] + paths)
    tag = "v" + version
    if git("rev-parse", "-q", "--verify", "refs/tags/" + tag)[0] != 0:
        run(["git", "tag", "-a", tag, "-m", "XoomIt " + version])
    if push:
        run(["git", "push", "origin", "HEAD"])
        run(["git", "push", "origin", tag], check=False)
        print("\nPublicado. Baixe pelos links do README (seção Download).")
    else:
        print("\nCommit e tag %s criados; envie com: git push origin HEAD %s" % (tag, tag))


def main(argv):
    if not argv or argv[0] in ("-h", "--help"):
        print(__doc__)
        return
    cmd, rest = argv[0], argv[1:]
    flags = {a for a in rest if a.startswith("--")}
    args = [a for a in rest if not a.startswith("--")]
    if cmd == "version":
        if args:
            set_version(args[0])
        else:
            print(current_version())
    elif cmd == "publish":
        publish(args[0] if args else current_version(), "--no-push" not in flags, "--no-linux" not in flags)
    elif cmd == "index":
        write_indexes()
    else:
        die("comando desconhecido: %s (version | publish | index)" % cmd)


if __name__ == "__main__":
    main(sys.argv[1:])
