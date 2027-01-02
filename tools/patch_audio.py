#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""Applica le voiceline italiane (.wem) ai bundle Wwise di ROB RUN e aggiorna catalog.bin."""
from __future__ import annotations

import argparse
import os
import shutil
import struct
import sys

import UnityPy

REL_AA = os.path.join("ROB RUN_Data", "StreamingAssets", "aa")
REL_WIN = os.path.join(REL_AA, "StandaloneWindows64")

STREAM_BUNDLE = "wwisedata_windows_assets_all.bundle"
BATTLE_BUNDLE = "wwisedata_windows_battle_assets_all.bundle"


def ensure_backup(path: str) -> str:
    bak = path + ".original_bak"
    if not os.path.isfile(bak):
        shutil.copy2(path, bak)
        print("Backup creato:", os.path.basename(bak))
    return bak


def load_wems(wem_dir: str) -> tuple[dict[str, bytes], dict[int, bytes]]:
    stream_wems: dict[str, bytes] = {}
    battle_wems: dict[int, bytes] = {}
    for f in os.listdir(wem_dir):
        if not f.endswith(".wem"):
            continue
        data = open(os.path.join(wem_dir, f), "rb").read()
        if f.startswith("battle_"):
            wid = int(f[len("battle_") : -4])
            battle_wems[wid] = data
        else:
            stream_wems[f[:-4]] = data
    return stream_wems, battle_wems


def patch_stream_bundle(bak_path: str, out_dir: str, stream_wems: dict[str, bytes]) -> str:
    env = UnityPy.load(bak_path)
    patched = 0
    for obj in env.objects:
        if obj.type.name != "MonoBehaviour":
            continue
        name = obj.read_typetree(check_read=False).get("m_Name", "")
        if name not in stream_wems:
            continue
        raw = obj.get_raw_data()
        riff_idx = raw.find(b"RIFF")
        if riff_idx < 4:
            continue
        old_len = struct.unpack_from("<I", raw, riff_idx - 4)[0]
        old_end_padded = (riff_idx + old_len + 3) & ~3
        tail = raw[old_end_padded:]

        new_wem = stream_wems[name]
        out = bytearray(raw[: riff_idx - 4])
        out.extend(struct.pack("<I", len(new_wem)))
        out.extend(new_wem)
        pad = (-len(new_wem)) & 3
        if pad:
            out.extend(b"\x00" * pad)
        out.extend(tail)
        obj.set_raw_data(bytes(out))
        patched += 1

    print(f"[Streamed] Patchati {patched}/{len(stream_wems)} .wem")
    os.makedirs(out_dir, exist_ok=True)
    env.save(out_path=out_dir)
    produced = [f for f in os.listdir(out_dir) if ".bundle" in f]
    src = os.path.join(out_dir, produced[0])
    dst = os.path.join(out_dir, STREAM_BUNDLE)
    if src != dst:
        if os.path.isfile(dst):
            os.remove(dst)
        os.rename(src, dst)
    return dst


def patch_battle_bundle(bak_path: str, out_dir: str, battle_wems: dict[int, bytes]) -> str:
    env = UnityPy.load(bak_path)
    patched = 0
    for obj in env.objects:
        if obj.type.name != "MonoBehaviour":
            continue
        raw = obj.get_raw_data()
        bkhd = raw.find(b"BKHD")
        if bkhd < 4:
            continue

        old_bnk_len = struct.unpack_from("<I", raw, bkhd - 4)[0]
        old_bnk_end_padded = (bkhd + old_bnk_len + 3) & ~3
        tail = raw[old_bnk_end_padded:]
        bnk = raw[bkhd : bkhd + old_bnk_len]

        # Parse chunks
        pos = 0
        chunks = {}
        order = []
        while pos + 8 <= len(bnk):
            tag = bnk[pos : pos + 4].decode("ascii")
            clen = struct.unpack_from("<I", bnk, pos + 4)[0]
            chunks[tag] = bnk[pos + 8 : pos + 8 + clen]
            order.append(tag)
            pos += 8 + clen

        didx = chunks["DIDX"]
        data_old = chunks["DATA"]
        new_didx = bytearray()
        new_data = bytearray()
        size_updates: list[tuple[int, int, int]] = []

        for i in range(0, len(didx), 12):
            wid, offset, old_sz = struct.unpack_from("<III", didx, i)
            if wid in battle_wems:
                wem = battle_wems[wid]
                patched += 1
                if len(wem) != old_sz:
                    size_updates.append((wid, old_sz, len(wem)))
            else:
                wem = data_old[offset : offset + old_sz]

            # 16-byte align inside DATA
            align = (-len(new_data)) & 15
            if align:
                new_data.extend(b"\x00" * align)
            new_off = len(new_data)
            new_data.extend(wem)
            new_didx.extend(struct.pack("<III", wid, new_off, len(wem)))

        chunks["DIDX"] = bytes(new_didx)
        chunks["DATA"] = bytes(new_data)

        # Update matching (wid, old_sz) media size in HIRC if present
        if "HIRC" in chunks and size_updates:
            hirc = bytearray(chunks["HIRC"])
            for wid, old_sz, new_sz in size_updates:
                pat = struct.pack("<II", wid, old_sz)
                rep = struct.pack("<II", wid, new_sz)
                idx = 0
                while True:
                    idx = hirc.find(pat, idx)
                    if idx < 0:
                        break
                    hirc[idx : idx + 8] = rep
                    idx += 8
            chunks["HIRC"] = bytes(hirc)

        new_bnk = bytearray()
        for tag in order:
            c = chunks[tag]
            new_bnk.extend(tag.encode("ascii"))
            new_bnk.extend(struct.pack("<I", len(c)))
            new_bnk.extend(c)

        out = bytearray(raw[: bkhd - 4])
        out.extend(struct.pack("<I", len(new_bnk)))
        out.extend(new_bnk)
        pad = (-len(new_bnk)) & 3
        if pad:
            out.extend(b"\x00" * pad)
        out.extend(tail)
        obj.set_raw_data(bytes(out))
        break

    print(f"[Battle] Patchati {patched}/{len(battle_wems)} .wem")
    os.makedirs(out_dir, exist_ok=True)
    env.save(out_path=out_dir)
    produced = [f for f in os.listdir(out_dir) if ".bundle" in f]
    src = os.path.join(out_dir, produced[0])
    dst = os.path.join(out_dir, BATTLE_BUNDLE)
    if src != dst:
        if os.path.isfile(dst):
            os.remove(dst)
        os.rename(src, dst)
    return dst


def patch_catalog(aa_dir: str, patches: list[tuple[bytes, int]]) -> None:
    cat_path = os.path.join(aa_dir, "catalog.bin")
    bak_path = ensure_backup(cat_path)
    # Start from current catalog.bin so existing text patch CRC is preserved
    data = bytearray(open(cat_path, "rb").read())
    orig_data = open(bak_path, "rb").read()
    for old_crc_size, new_size in patches:
        idx = orig_data.find(old_crc_size)
        if idx >= 0:
            data[idx : idx + 4] = b"\x00\x00\x00\x00"
            data[idx + 4 : idx + 8] = struct.pack("<I", new_size)
            print(f"catalog.bin aggiornato all'offset {idx} (size={new_size})")
    open(cat_path, "wb").write(data)


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument("--game", required=True, help="Cartella radice di Rob Run")
    ap.add_argument("--wems", required=True, help="Cartella con i file .wem italiani")
    args = ap.parse_args()

    win_dir = os.path.join(args.game, REL_WIN)
    aa_dir = os.path.join(args.game, REL_AA)
    stream_path = os.path.join(win_dir, STREAM_BUNDLE)
    battle_path = os.path.join(win_dir, BATTLE_BUNDLE)

    stream_bak = ensure_backup(stream_path)
    battle_bak = ensure_backup(battle_path)
    stream_wems, battle_wems = load_wems(args.wems)

    tmp_out = os.path.join(os.path.dirname(args.wems), "_bundle_tmp")
    new_stream = patch_stream_bundle(stream_bak, os.path.join(tmp_out, "s"), stream_wems)
    new_battle = patch_battle_bundle(battle_bak, os.path.join(tmp_out, "b"), battle_wems)

    shutil.copy2(new_stream, stream_path)
    shutil.copy2(new_battle, battle_path)
    shutil.rmtree(tmp_out, ignore_errors=True)

    patch_catalog(
        aa_dir,
        [
            (bytes.fromhex("46740a4e") + struct.pack("<I", os.path.getsize(stream_bak)), os.path.getsize(stream_path)),
            (bytes.fromhex("123ee61c") + struct.pack("<I", os.path.getsize(battle_bak)), os.path.getsize(battle_path)),
        ],
    )
    print("Installazione voiceline completata!")


if __name__ == "__main__":
    main()
