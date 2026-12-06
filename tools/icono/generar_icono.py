#!/usr/bin/env python3
"""Genera el icono de SharkDown (assets/icons/sharkdown.svg, .png y .ico).

Sigue el sistema de los iconos de la familia Shark: cuadro redondeado azul abisal con
borde de color y el dibujo en trazos redondeados con los colores de la marca Marea
Nocturna. El borde es Aleta, como el de SharkCut. El dibujo es un pez en Bioluz, con el
ojo en Lavanda, nadando sobre una flecha hacia abajo en Espuma: descargar.

Uso: python3 tools/icono/generar_icono.py   (necesita Pillow)
"""

import pathlib

from PIL import Image, ImageDraw

RAIZ = pathlib.Path(__file__).resolve().parents[2]
DESTINO = RAIZ / "assets" / "icons"

ABISAL, ALETA, BIOLUZ, ESPUMA, LAVANDA = "#0A1030", "#3A7BD5", "#6FE3F0", "#C9E6F2", "#BDB0E6"
ESCALA = 7.3  # rejilla de 24 × 24 centrada en el cuadro de 256 px
ORIGEN = 128 - 12 * ESCALA
GROSOR = 2.1

# El pez se dibuja de perfil (nariz en x = 3) y se coloca reducido sobre la flecha.
PEZ_ESCALA, PEZ_CENTRO, PEZ_DESTINO = 0.92, (11.25, 8.0), (12.0, 7.6)


def pez(p):
    """Lleva un punto del pez de perfil a su sitio en la rejilla."""
    return (PEZ_DESTINO[0] + (p[0] - PEZ_CENTRO[0]) * PEZ_ESCALA,
            PEZ_DESTINO[1] + (p[1] - PEZ_CENTRO[1]) * PEZ_ESCALA)


# Curvas de Bézier del cuerpo (arriba y abajo) y vértices de la cola, ya colocados.
CUERPO = [
    [pez(p) for p in ((3, 8), (6, 3.4), (12, 3.4), (15.2, 8))],
    [pez(p) for p in ((15.2, 8), (12, 12.6), (6, 12.6), (3, 8))],
]
COLA = [pez(p) for p in ((15.2, 8), (19.5, 4.6), (19.5, 11.4), (15.2, 8))]
OJO, OJO_RADIO = pez((7.0, 7.3)), 1.0
FLECHA_ASTA = [(12, 13.8), (12, 20.6)]
FLECHA_PUNTA = [(8.6, 17.4), (12, 20.8), (15.4, 17.4)]


def bezier(p0, p1, p2, p3, pasos):
    puntos = []
    for i in range(pasos + 1):
        t = i / pasos
        u = 1 - t
        puntos.append(tuple(u**3 * a + 3 * u * u * t * b + 3 * u * t * t * c + t**3 * d
                            for a, b, c, d in zip(p0, p1, p2, p3)))
    return puntos


def poligonal(vertices, pasos=200):
    puntos = []
    for a, b in zip(vertices, vertices[1:]):
        puntos += [(a[0] + (b[0] - a[0]) * i / pasos, a[1] + (b[1] - a[1]) * i / pasos) for i in range(pasos + 1)]
    return puntos


def dibujar(tam):
    """El icono a `tam` píxeles, dibujado a 4× y reducido."""
    k = 4
    lado = tam * k
    f = lado / 256
    imagen = Image.new("RGBA", (lado, lado), (0, 0, 0, 0))
    lienzo = ImageDraw.Draw(imagen)
    lienzo.rounded_rectangle([8 * f, 8 * f, 248 * f, 248 * f], radius=56 * f, fill=ABISAL,
                             outline=ALETA, width=max(1, round(10 * f)))

    def punto(x, y):
        return ((ORIGEN + x * ESCALA) * f, (ORIGEN + y * ESCALA) * f)

    # Los trazos se estampan con círculos muy juntos: así las curvas quedan lisas.
    radio = GROSOR * ESCALA * f / 2
    trazos = [
        ([p for curva in CUERPO for p in bezier(*curva, pasos=400)] + poligonal(COLA), BIOLUZ),
        (poligonal(FLECHA_ASTA) + poligonal(FLECHA_PUNTA), ESPUMA),
    ]
    for puntos, color in trazos:
        for x, y in (punto(*p) for p in puntos):
            lienzo.ellipse([x - radio, y - radio, x + radio, y + radio], fill=color)
    # A 16 px el ojo se empasta con el cuerpo: solo va a partir de 24 px.
    if tam >= 24:
        x, y = punto(*OJO)
        r = OJO_RADIO * ESCALA * f
        lienzo.ellipse([x - r, y - r, x + r, y + r], fill=LAVANDA)
    return imagen.resize((tam, tam), Image.LANCZOS)


def svg():
    def n(v):
        return f"{v:.3f}".rstrip("0").rstrip(".")

    def pt(p):
        return f"{n(p[0])} {n(p[1])}"

    arriba, abajo = CUERPO
    cuerpo = f"M{pt(arriba[0])}C{pt(arriba[1])} {pt(arriba[2])} {pt(arriba[3])}C{pt(abajo[1])} {pt(abajo[2])} {pt(abajo[3])}Z"
    cola = "M" + "L".join(pt(p) for p in COLA)
    flecha = f"M{pt(FLECHA_ASTA[0])}L{pt(FLECHA_ASTA[1])}M" + "L".join(pt(p) for p in FLECHA_PUNTA)
    trazo = f'fill="none" stroke-width="{GROSOR}" stroke-linecap="round" stroke-linejoin="round"'
    return f"""<svg xmlns="http://www.w3.org/2000/svg" width="256" height="256" viewBox="0 0 256 256">
  <rect x="8" y="8" width="240" height="240" rx="56" fill="{ABISAL}" stroke="{ALETA}" stroke-width="10"/>
  <g transform="translate({n(ORIGEN)} {n(ORIGEN)}) scale({ESCALA})">
    <path d="{cuerpo}{cola}" stroke="{BIOLUZ}" {trazo}/>
    <path d="{flecha}" stroke="{ESPUMA}" {trazo}/>
    <circle cx="{n(OJO[0])}" cy="{n(OJO[1])}" r="{OJO_RADIO}" fill="{LAVANDA}"/>
  </g>
</svg>
"""


def main():
    DESTINO.mkdir(parents=True, exist_ok=True)
    (DESTINO / "sharkdown.svg").write_text(svg(), encoding="utf-8")
    dibujar(256).save(DESTINO / "sharkdown.png")
    tamanos = [16, 24, 32, 48, 64, 128, 256]
    capas = [dibujar(t) for t in tamanos]
    capas[-1].save(DESTINO / "sharkdown.ico", format="ICO", sizes=[(t, t) for t in tamanos],
                   append_images=capas[:-1])


if __name__ == "__main__":
    main()
