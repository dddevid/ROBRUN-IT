#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""Estrae la tabella dei testi originali dal pacchetto lingua Unity Addressables di ROB RUN.

Supporta sia i bundle con TypeTree completo sia quelli con TypeTree strippato
(es. Unity 6000.3.29f1) leggendo direttamente il formato binario di StaticStrings_en-US.
"""
from __future__ import annotations

import argparse
import json
import os
import struct
import sys

import UnityPy

BUNDLE_REL = os.path.join(
    "ROB RUN_Data", "StreamingAssets", "aa", "StandaloneWindows64"
)
BUNDLE_NAME = (
    "localization-string-tables-english(unitedstates)(en-us)_assets_all.bundle"
)
TABLE_NAME = "StaticStrings_en-US"


def resolve_bundle(game_dir: str | None, bundle: str | None) -> str:
    if bundle:
        if not os.path.isfile(bundle):
            sys.exit("[Errore] Il bundle specificato non esiste: %s" % bundle)
        return bundle
    if not game_dir:
        sys.exit("[Errore] Specificare --game oppure --bundle")
    path = os.path.join(game_dir, BUNDLE_REL, BUNDLE_NAME)
    bak = path + ".original_bak"
    if os.path.isfile(bak):
        return bak
    if not os.path.isfile(path):
        sys.exit("[Errore] Pacchetto lingua non trovato: %s" % path)
    return path


def parse_raw_table(raw: bytes) -> list[dict]:
    """Parser binario diretto per StringTable MonoBehaviour (funziona anche senza TypeTree)."""
    name_bytes = TABLE_NAME.encode("utf-8")
    idx = raw.find(name_bytes)
    if idx < 0:
        raise ValueError("Nome tabella non trovato nei dati binari")
    pos = idx + len(name_bytes)
    pos = (pos + 3) & ~3
    loc_len = struct.unpack_from("<I", raw, pos)[0]
    pos += 4 + loc_len
    pos = (pos + 3) & ~3
    # Salta m_SharedData (PPtr + 2 uint32/int32 = 24 byte? Verifichiamo allineamento)
    # Struttura dopo m_LocaleId: m_TableData inizia dopo 24 byte (12+12 o 16+8)
    # Cerchiamo in modo deterministico: +24 byte dall'end di m_LocaleId
    pos += 24
    count = struct.unpack_from("<I", raw, pos)[0]
    pos += 4
    rows = []
    for _ in range(count):
        mid = struct.unpack_from("<q", raw, pos)[0]
        pos += 8
        slen = struct.unpack_from("<I", raw, pos)[0]
        pos += 4
        val = raw[pos : pos + slen].decode("utf-8")
        pos += slen
        pos = (pos + 3) & ~3
        mcount = struct.unpack_from("<I", raw, pos)[0]
        pos += 4 + mcount * 8
        rows.append({"id": mid, "key": "", "value": val})
    return rows


def extract(bundle_path: str) -> list[dict]:
    env = UnityPy.load(bundle_path)
    for obj in env.objects:
        if obj.type.name != "MonoBehaviour":
            continue
        meta = obj.read_typetree(check_read=False)
        if meta.get("m_Name") != TABLE_NAME:
            continue
        try:
            tree = obj.read_typetree()
            if "m_TableData" in tree:
                return [
                    {
                        "id": entry["m_Id"],
                        "key": entry.get("m_Key", ""),
                        "value": entry.get("m_Localized", ""),
                    }
                    for entry in tree["m_TableData"]
                ]
        except Exception:
            pass
        return parse_raw_table(obj.get_raw_data())
    sys.exit("[Errore] Tabella testi %s non trovata nel bundle" % TABLE_NAME)


def main() -> None:
    ap = argparse.ArgumentParser(description="Estrae i testi dal pacchetto lingua di ROB RUN")
    ap.add_argument("--game", help="Cartella radice del gioco")
    ap.add_argument("--bundle", help="Percorso diretto al file .bundle")
    ap.add_argument("-o", "--output", default="strings/strings_en.json", help="Percorso JSON di output")
    args = ap.parse_args()

    bundle = resolve_bundle(args.game, args.bundle)
    print("[1/2] Lettura: %s" % bundle)
    rows = extract(bundle)

    os.makedirs(os.path.dirname(os.path.abspath(args.output)) or ".", exist_ok=True)
    with open(args.output, "w", encoding="utf-8") as fp:
        json.dump(rows, fp, ensure_ascii=False, indent=1)

    nonempty = sum(1 for r in rows if (r["value"] or "").strip())
    print("[2/2] Esportate %d righe (%d non vuote) -> %s" % (len(rows), nonempty, args.output))


if __name__ == "__main__":
    main()
