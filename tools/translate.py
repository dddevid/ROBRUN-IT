#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""Traduzione automatica in batch + correzione tramite glossario -> strings_it.json.

Caratteristiche:
  * Traduzione in batch: invia più righe separate da newline per ridurre le richieste
  * Protezione rich-text: tag <color=...> e segnaposto {0} vengono sostituiti con
    marcatori <TG0>/<PH0> prima della traduzione e ripristinati dopo
  * Ripresa automatica: salva ogni 100 righe per riprendere in caso di interruzione
  * Priorità al glossario: i termini in glossary.json usano la traduzione manuale
  * Salta automaticamente stringhe senza lettere (numeri, simboli, ecc.)

Uso:
    python translate.py -i strings/strings_en.json -o strings/strings_it.json
"""
from __future__ import annotations

import argparse
import http.cookiejar
import json
import os
import re
import sys
import time
import urllib.error
import urllib.parse
import urllib.request

UA = (
    "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 "
    "(KHTML, like Gecko) Chrome/122.0.0.0 Safari/537.36"
)

TAG_RE = re.compile(r"<[^<>]{1,60}>")
PH_RE = re.compile(r"\{[^{}]{0,40}\}")
LETTER_RE = re.compile(r"[A-Za-z]")


class GoogleFree:
    """Google Translate web endpoint (gratuito, nessuna API key richiesta)."""

    def __init__(self) -> None:
        self.opener = urllib.request.build_opener()

    def translate(self, text: str, tries: int = 4) -> str:
        params = urllib.parse.urlencode(
            {
                "client": "gtx",
                "sl": "en",
                "tl": "it",
                "dt": "t",
                "q": text,
            }
        )
        url = "https://translate.googleapis.com/translate_a/single?" + params
        last = ""
        for attempt in range(tries):
            req = urllib.request.Request(url, headers={"User-Agent": UA})
            try:
                with self.opener.open(req, timeout=30) as resp:
                    data = json.loads(resp.read().decode("utf-8"))
                return "".join(seg[0] for seg in data[0] if seg[0])
            except Exception as exc:
                last = str(exc)
                time.sleep(1.5 + attempt * 2.0)
        raise RuntimeError(last)


def protect(text: str):
    """Sostituisce tag, segnaposto e newline con marcatori sicuri."""
    tags: list[str] = []
    placeholders: list[str] = []

    def sub_tag(m):
        tags.append(m.group(0))
        return "<TG%d>" % (len(tags) - 1)

    s = TAG_RE.sub(sub_tag, text)
    s = s.replace("\r\n", "\n").replace("\r", "\n").replace("\n", "<NL>")

    def sub_ph(m):
        placeholders.append(m.group(0))
        return "<PH%d>" % (len(placeholders) - 1)

    return PH_RE.sub(sub_ph, s), tags, placeholders


def restore(text: str, tags, placeholders) -> str:
    for i, tag in enumerate(tags):
        text = re.sub(r"<\s*TG\s*%d\s*>" % i, lambda _m, t=tag: t, text, flags=re.I)
    text = re.sub(r"<\s*NL\s*>", "\n", text, flags=re.I)
    for i, ph in enumerate(placeholders):
        text = re.sub(r"<\s*PH\s*%d\s*>" % i, lambda _m, p=ph: p, text, flags=re.I)
    return text


def save_merge(path: str, done: dict) -> None:
    """Unisce i risultati con il file su disco per non perdere progressi."""
    merged: dict[str, str] = {}
    if os.path.isfile(path):
        try:
            with open(path, encoding="utf-8") as fp:
                for k, v in json.load(fp).items():
                    if v is not None:
                        merged[k] = v
        except Exception:
            pass
    for k, v in done.items():
        if v is not None or k not in merged:
            merged[k] = v
    os.makedirs(os.path.dirname(os.path.abspath(path)) or ".", exist_ok=True)
    with open(path, "w", encoding="utf-8") as fp:
        json.dump(merged, fp, ensure_ascii=False, indent=1)


def main() -> None:
    ap = argparse.ArgumentParser(description="Traduzione in batch dei testi di ROB RUN in italiano")
    ap.add_argument("-i", "--input", default="strings/strings_en.json")
    ap.add_argument("-o", "--output", default="strings/strings_it.json")
    ap.add_argument("--glossary", default="tools/glossary.json")
    ap.add_argument("--batch", type=int, default=20, help="Righe per richiesta")
    ap.add_argument("--sleep", type=float, default=0.35, help="Pausa tra i batch in secondi")
    args = ap.parse_args()

    with open(args.input, encoding="utf-8") as fp:
        rows = json.load(fp)
    glossary = {}
    if os.path.isfile(args.glossary):
        with open(args.glossary, encoding="utf-8") as fp:
            glossary = json.load(fp)
    print("Testi originali: %d, Glossario: %d" % (len(rows), len(glossary)))

    done: dict[str, str] = {}
    if os.path.isfile(args.output):
        try:
            with open(args.output, encoding="utf-8") as fp:
                done = {k: v for k, v in json.load(fp).items() if v is not None}
            print("Ripresa: già presenti %d righe" % len(done))
        except Exception:
            done = {}

    todo = []
    for row in rows:
        sid = str(row["id"])
        src = row.get("value") or ""
        if sid in done:
            continue
        if src in glossary:
            done[sid] = glossary[src]
            continue
        if not src.strip() or not LETTER_RE.search(src):
            done[sid] = src
            continue
        protected, tags, phs = protect(src)
        todo.append((sid, protected, tags, phs))
    print("Da tradurre: %d righe" % len(todo))

    engine = GoogleFree()
    batch_no = 0
    index = 0
    while index < len(todo):
        chunk = todo[index : index + args.batch]
        batch_no += 1
        payload = "\n".join(item[1] for item in chunk)
        try:
            out = engine.translate(payload)
            parts = out.replace("\r\n", "\n").split("\n")
            if len(parts) != len(chunk):
                raise RuntimeError("Numero righe non corrispondente %d != %d" % (len(parts), len(chunk)))
            for (sid, _p, tags, phs), line in zip(chunk, parts):
                done[sid] = restore(line.strip(), tags, phs)
        except Exception as exc:
            print("  Batch %d fallito (%s), passo a traduzione singola" % (batch_no, str(exc)[:80]))
            for sid, protected, tags, phs in chunk:
                try:
                    done[sid] = restore(engine.translate(protected).strip(), tags, phs)
                    time.sleep(0.2)
                except Exception:
                    done[sid] = None
        index += len(chunk)
        if index % 100 < args.batch or index >= len(todo):
            save_merge(args.output, done)
            print("  Progresso %d/%d" % (index, len(todo)))
        time.sleep(args.sleep)

    save_merge(args.output, done)
    good = sum(1 for v in done.values() if v is not None)
    print("Completato: %d righe valide -> %s" % (good, args.output))
    if good < len(rows):
        sys.exit(1)


if __name__ == "__main__":
    main()
