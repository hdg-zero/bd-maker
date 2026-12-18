#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""Génère l'illustration de chaque case d'un scénario via OpenRouter.

Usage :
    python3 outils/generer_images.py scenario.json images/ [--plan plan.json]

`plan.json` (produit par `assembler_album plan`) donne le rapport d'aspect de chaque
case ; sans lui, les images sont carrées. Les cases déjà présentes dans le dossier
(`p<planche>c<case>.png|jpg|webp`) sont sautées : on peut relancer après une erreur.

Variables d'environnement :
    OPENROUTER_API_KEY  clé OpenRouter (sinon, aucun en-tête Authorization n'est envoyé,
                        ce qui ne fonctionne que derrière un proxy qui l'ajoute) ;
    BD_IMAGE_MODEL      modèle d'image (par défaut : le même que l'application).

Seule la bibliothèque standard est utilisée.
"""

from __future__ import annotations

import argparse
import base64
import json
import os
import sys
import time
import urllib.error
import urllib.request
from pathlib import Path
from typing import Any

MODEL = os.environ.get("BD_IMAGE_MODEL", "recraft/recraft-v4.1-flash-v2:free")
URL = "https://openrouter.ai/api/v1/chat/completions"
ATTEMPTS = 4
EXTENSIONS = (".png", ".jpg", ".webp")


def prompt_for(scenario: dict[str, Any], panel: dict[str, Any]) -> str:
    """Remplace les `{clé}` de personnages par leur description et ajoute le style."""
    text = panel.get("prompt") or panel["script"]
    for character in scenario["characters"]:
        text = text.replace("{" + character["key"] + "}", character["description"])
    return f"{text}. Style: {scenario['style']}."


def call(prompt: str, aspect: str) -> bytes:
    """Demande une image à OpenRouter et renvoie ses octets."""
    body = {
        "model": MODEL,
        "messages": [{"role": "user", "content": prompt}],
        "modalities": ["image"],
        "image_config": {"aspect_ratio": aspect},
    }
    headers = {"Content-Type": "application/json", "X-Title": "BD Maker"}
    if key := os.environ.get("OPENROUTER_API_KEY", "").strip():
        headers["Authorization"] = f"Bearer {key}"
    request = urllib.request.Request(URL, json.dumps(body).encode(), headers)
    with urllib.request.urlopen(request, timeout=300) as response:
        data = json.load(response)
    for image in data["choices"][0]["message"].get("images") or []:
        url = image.get("image_url", {}).get("url") or image.get("url")
        if url and url.startswith("data:"):
            return base64.b64decode(url.split(",", 1)[1])
        if url:
            with urllib.request.urlopen(url, timeout=120) as response:
                return response.read()
    raise RuntimeError("pas d'image dans la réponse : " + json.dumps(data)[:600])


def extension(raw: bytes) -> str:
    """Extension d'après la signature du fichier."""
    if raw.startswith(b"\x89PNG"):
        return ".png"
    if raw.startswith(b"\xff\xd8\xff"):
        return ".jpg"
    return ".webp"


def generate_panel(
    scenario: dict[str, Any], panel: dict[str, Any], aspect: str, stem: Path
) -> bool:
    """Génère une case avec plusieurs essais ; le dernier retombe sur le format carré."""
    for attempt in range(ATTEMPTS):
        ratio = aspect if attempt < ATTEMPTS - 1 else "1:1"
        try:
            raw = call(prompt_for(scenario, panel), ratio)
        except urllib.error.HTTPError as err:
            print(f"{stem.name} : HTTP {err.code} {err.read()[:300]!r}", flush=True)
        except (urllib.error.URLError, RuntimeError, KeyError, TimeoutError) as err:
            print(f"{stem.name} : {err}", flush=True)
        else:
            stem.with_suffix(extension(raw)).write_bytes(raw)
            print(f"{stem.name} : ok, {ratio} ({len(raw) // 1024} Ko)", flush=True)
            return True
        time.sleep(10 * (attempt + 1))
    return False


def main() -> int:
    """Point d'entrée : renvoie 1 si au moins une case a échoué."""
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("scenario", type=Path, help="scénario JSON")
    parser.add_argument("images", type=Path, help="dossier de sortie des images")
    parser.add_argument("--plan", type=Path, help="plan.json produit par `assembler_album plan`")
    args = parser.parse_args()

    scenario = json.loads(args.scenario.read_text(encoding="utf-8"))
    plan = json.loads(args.plan.read_text(encoding="utf-8")) if args.plan else {}
    args.images.mkdir(parents=True, exist_ok=True)

    failures = 0
    for pi, page in enumerate(scenario["pages"], 1):
        for ci, panel in enumerate(page["panels"], 1):
            stem = args.images / f"p{pi}c{ci}"
            if any(stem.with_suffix(ext).exists() for ext in EXTENSIONS):
                continue
            aspect = plan.get(stem.name, {}).get("aspect", "1:1")
            if not generate_panel(scenario, panel, aspect, stem):
                failures += 1
    if failures:
        print(f"{failures} case(s) en échec : relancer pour réessayer.", file=sys.stderr)
    return 1 if failures else 0


if __name__ == "__main__":
    sys.exit(main())
