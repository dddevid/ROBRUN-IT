#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""Scrive le traduzioni italiane nel pacchetto Unity Addressables di ROB RUN.

Supporta sia bundle con TypeTree completo sia bundle con TypeTree strippato
(Unity 6000.3.29f1) riscrivendo direttamente il blocco m_TableData binario
e preservando intatti intestazione e ManagedReferencesRegistry finali.
"""
from __future__ import annotations

import argparse
import json
import os
import shutil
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


def load_json(path: str, default=None):
    if not os.path.isfile(path):
        return default
    with open(path, encoding="utf-8") as fp:
        return json.load(fp)


def resolve_source(game_dir: str | None, bundle: str | None) -> str:
    if bundle:
        return bundle
    assert game_dir is not None
    target = os.path.join(game_dir, BUNDLE_REL, BUNDLE_NAME)
    backup = target + ".original_bak"
    if os.path.isfile(backup):
        return backup
    return target


def patch_raw_table(raw: bytes, it_map: dict, glossary: dict, en_map: dict) -> tuple[bytes, int, int]:
    name_bytes = TABLE_NAME.encode("utf-8")
    idx = raw.find(name_bytes)
    if idx < 0:
        raise ValueError("Nome tabella non trovato nei dati binari")
    pos = idx + len(name_bytes)
    pos = (pos + 3) & ~3
    loc_len = struct.unpack_from("<I", raw, pos)[0]
    pos += 4 + loc_len
    pos = (pos + 3) & ~3
    pos += 24  # m_SharedData

    count_pos = pos
    count = struct.unpack_from("<I", raw, pos)[0]
    pos += 4

    out = bytearray(raw[: count_pos + 4])
    changed = 0
    for _ in range(count):
        mid = struct.unpack_from("<q", raw, pos)[0]
        pos += 8
        slen = struct.unpack_from("<I", raw, pos)[0]
        pos += 4
        old = raw[pos : pos + slen].decode("utf-8")
        pos += slen
        pos = (pos + 3) & ~3
        mcount = struct.unpack_from("<I", raw, pos)[0]
        meta_bytes = raw[pos : pos + 4 + mcount * 8]
        pos += 4 + mcount * 8

        sid = str(mid)
        orig_en = en_map.get(sid, old)
        new = glossary.get(orig_en) or it_map.get(sid) or orig_en
        if new is None:
            new = old
        if new != old:
            changed += 1

        new_bytes = new.encode("utf-8")
        out.extend(struct.pack("<q", mid))
        out.extend(struct.pack("<I", len(new_bytes)))
        out.extend(new_bytes)
        pad = (-len(new_bytes)) & 3
        if pad:
            out.extend(b"\x00" * pad)
        out.extend(meta_bytes)

    # Copia intatto tutto il resto (ManagedReferencesRegistry finale)
    out.extend(raw[pos:])
    return bytes(out), changed, count


def main() -> None:
    ap = argparse.ArgumentParser(description="Genera il pacchetto lingua italiano per ROB RUN")
    ap.add_argument("--game", help="Cartella radice del gioco")
    ap.add_argument("--bundle", help="Percorso diretto al file .bundle sorgente")
    ap.add_argument("--en", default="strings/strings_en.json", help="JSON originale inglese")
    ap.add_argument("--it", dest="it_path", default="strings/strings_it.json", help="JSON tradotto in italiano")
    ap.add_argument("--glossary", default="tools/glossary.json", help="Glossario JSON")
    ap.add_argument("--out", default="dist", help="Cartella di output")
    args = ap.parse_args()

    if not args.game and not args.bundle:
        sys.exit("[Errore] Specificare --game oppure --bundle")

    src = resolve_source(args.game, args.bundle)
    if not os.path.isfile(src):
        sys.exit("[Errore] Bundle sorgente non trovato: %s" % src)
    print("[1/4] Sorgente: %s" % src)

    it_map = load_json(args.it_path, {})
    if not it_map:
        sys.exit("[Errore] File traduzioni mancante o vuoto: %s" % args.it_path)
    glossary = load_json(args.glossary, {})
    en_rows = load_json(args.en, [])
    en_map = {str(r["id"]): (r.get("value") or "") for r in en_rows}
    print("[2/4] Traduzioni: %d, Glossario: %d, Originali EN: %d" % (len(it_map), len(glossary), len(en_map)))

    env = UnityPy.load(src)
    patched = False
    for obj in env.objects:
        if obj.type.name != "MonoBehaviour":
            continue
        meta = obj.read_typetree(check_read=False)
        if meta.get("m_Name") != TABLE_NAME:
            continue

        used_typetree = False
        try:
            tree = obj.read_typetree()
            if "m_TableData" in tree:
                changed = 0
                for entry in tree["m_TableData"]:
                    sid = str(entry["m_Id"])
                    old = entry.get("m_Localized")
                    if not isinstance(old, str):
                        continue
                    orig_en = en_map.get(sid, old)
                    new = glossary.get(orig_en) or it_map.get(sid) or orig_en
                    if new is not None and new != old:
                        entry["m_Localized"] = new
                        changed += 1
                obj.save_typetree(tree)
                print("[3/4] Scritte %d righe via TypeTree (su %d totali)" % (changed, len(tree["m_TableData"])))
                used_typetree = True
        except Exception:
            used_typetree = False

        if not used_typetree:
            new_raw, changed, total = patch_raw_table(obj.get_raw_data(), it_map, glossary, en_map)
            obj.set_raw_data(new_raw)
            print("[3/4] Scritte %d righe via binario diretto (su %d totali)" % (changed, total))

        patched = True
        break

    if not patched:
        sys.exit("[Errore] Tabella testi %s non trovata nel bundle" % TABLE_NAME)

    outdir = os.path.join(args.out, "bundle")
    if os.path.isdir(outdir):
        shutil.rmtree(outdir)
    os.makedirs(outdir, exist_ok=True)
    env.save(out_path=outdir)

    produced = [f for f in os.listdir(outdir) if ".bundle" in f]
    if not produced:
        sys.exit("[Errore] Ricompattazione fallita: nessun file .bundle generato")
    src_out = os.path.join(outdir, produced[0])
    path = os.path.join(outdir, BUNDLE_NAME)
    if src_out != path:
        if os.path.isfile(path):
            os.remove(path)
        os.rename(src_out, path)
    print("[4/4] Generato: %s (%.0f KB)" % (path, os.path.getsize(path) / 1024))
    print("Completato.")


if __name__ == "__main__":
    main()
