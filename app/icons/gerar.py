"""Gera lince.ico e lince.png a partir de docs/marca. Uso: python gerar.py CAMINHO_DO_CHROME"""
import pathlib, struct, subprocess, sys, tempfile
aqui = pathlib.Path(__file__).resolve().parent
marca = aqui.parent.parent / "docs" / "marca"

def png(svg, lado):
    with tempfile.TemporaryDirectory() as t:
        t = pathlib.Path(t)
        (t / "p.html").write_text(f'<body style="margin:0"><img src="{(marca / svg).as_uri()}" width={lado} height={lado} style="display:block">')
        subprocess.run([sys.argv[1], "--headless", "--disable-gpu", "--force-device-scale-factor=1", "--default-background-color=00000000", f"--user-data-dir={t/'u'}",
                        f"--window-size={lado},{lado}", f"--screenshot={t/'s.png'}", (t / "p.html").as_uri()], check=True, capture_output=True)
        return (t / "s.png").read_bytes()

# Até 32 px, o desenho simples: listras e boca virariam borrão.
tamanhos = [16, 20, 24, 32, 48, 64, 256]
imagens = [png("lince-pequeno.svg" if n <= 32 else "lince.svg", n) for n in tamanhos]
topo, dados, onde = struct.pack("<HHH", 0, 1, len(imagens)), b"", 6 + 16 * len(imagens)
for n, i in zip(tamanhos, imagens):
    topo += struct.pack("<BBBBHHII", n % 256, n % 256, 0, 0, 1, 32, len(i), onde + len(dados))
    dados += i
(aqui / "lince.ico").write_bytes(topo + dados)
(aqui / "lince.png").write_bytes(imagens[-1])
