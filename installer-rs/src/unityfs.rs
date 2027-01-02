use std::collections::HashMap;

fn read_cstr(buf: &[u8], pos: &mut usize) -> Result<String, String> {
    let start = *pos;
    while *pos < buf.len() && buf[*pos] != 0 {
        *pos += 1;
    }
    if *pos >= buf.len() {
        return Err("Unexpected EOF reading cstr".into());
    }
    let s = String::from_utf8_lossy(&buf[start..*pos]).to_string();
    *pos += 1;
    Ok(s)
}

fn read_u32_be(buf: &[u8], pos: &mut usize) -> u32 {
    let v = u32::from_be_bytes(buf[*pos..*pos + 4].try_into().unwrap());
    *pos += 4;
    v
}

fn read_u64_be(buf: &[u8], pos: &mut usize) -> u64 {
    let v = u64::from_be_bytes(buf[*pos..*pos + 8].try_into().unwrap());
    *pos += 8;
    v
}

fn read_u16_be(buf: &[u8], pos: &mut usize) -> u16 {
    let v = u16::from_be_bytes(buf[*pos..*pos + 2].try_into().unwrap());
    *pos += 2;
    v
}

fn decompress_block(data: &[u8], uncomp_size: usize, flags: u16) -> Result<Vec<u8>, String> {
    match flags & 0x3F {
        0 => Ok(data.to_vec()),
        2 | 3 => lz4_flex::block::decompress(data, uncomp_size)
            .map_err(|e| format!("LZ4 decompress error: {e}")),
        other => Err(format!("Unsupported UnityFS compression type: {other}")),
    }
}

pub fn load_wem_pack(pack: &[u8]) -> (HashMap<String, Vec<u8>>, HashMap<u32, Vec<u8>>) {
    let mut stream = HashMap::new();
    let mut battle = HashMap::new();
    let mut pos = 0;
    let count = u32::from_le_bytes(pack[pos..pos + 4].try_into().unwrap()) as usize;
    pos += 4;
    for _ in 0..count {
        let nlen = u16::from_le_bytes(pack[pos..pos + 2].try_into().unwrap()) as usize;
        pos += 2;
        let name = String::from_utf8_lossy(&pack[pos..pos + nlen]).to_string();
        pos += nlen;
        let dlen = u32::from_le_bytes(pack[pos..pos + 4].try_into().unwrap()) as usize;
        pos += 4;
        let data = pack[pos..pos + dlen].to_vec();
        pos += dlen;
        if let Some(id_str) = name.strip_prefix("battle_") {
            if let Ok(wid) = id_str.parse::<u32>() {
                battle.insert(wid, data);
            }
        } else {
            stream.insert(name, data);
        }
    }
    (stream, battle)
}

/// Unpacks a UnityFS v8 bundle into (version_player, version_engine, cab_name, cab_bytes).
fn unpack_unityfs(bundle: &[u8]) -> Result<(String, String, String, Vec<u8>), String> {
    let mut pos = 0;
    let sig = read_cstr(bundle, &mut pos)?;
    if sig != "UnityFS" {
        return Err(format!("Not a UnityFS bundle: {sig}"));
    }
    let version = read_u32_be(bundle, &mut pos);
    let version_player = read_cstr(bundle, &mut pos)?;
    let version_engine = read_cstr(bundle, &mut pos)?;
    let _total_size = read_u64_be(bundle, &mut pos);
    let comp_blocks_info_sz = read_u32_be(bundle, &mut pos) as usize;
    let uncomp_blocks_info_sz = read_u32_be(bundle, &mut pos) as usize;
    let flags = read_u32_be(bundle, &mut pos);

    if version >= 7 {
        pos = (pos + 15) & !15;
    }

    let blocks_info_at_end = (flags & 0x80) != 0;
    let blocks_info_comp = if blocks_info_at_end {
        let start = bundle.len() - comp_blocks_info_sz;
        &bundle[start..]
    } else {
        let s = &bundle[pos..pos + comp_blocks_info_sz];
        pos += comp_blocks_info_sz;
        s
    };
    if (flags & 0x100) != 0 && !blocks_info_at_end {
        pos = (pos + 15) & !15;
    } else if !blocks_info_at_end && (flags & 0x200) != 0 {
        pos = (pos + 15) & !15;
    }

    let blocks_info = decompress_block(blocks_info_comp, uncomp_blocks_info_sz, (flags & 0x3F) as u16)?;
    let mut bpos = 16; // skip 16-byte uncompressedDataHash
    let block_count = read_u32_be(&blocks_info, &mut bpos) as usize;
    let mut blocks = Vec::with_capacity(block_count);
    for _ in 0..block_count {
        let uncomp_sz = read_u32_be(&blocks_info, &mut bpos) as usize;
        let comp_sz = read_u32_be(&blocks_info, &mut bpos) as usize;
        let bflags = read_u16_be(&blocks_info, &mut bpos);
        blocks.push((uncomp_sz, comp_sz, bflags));
    }

    let dir_count = read_u32_be(&blocks_info, &mut bpos) as usize;
    if dir_count == 0 {
        return Err("Empty UnityFS directory".into());
    }
    let dir_offset = read_u64_be(&blocks_info, &mut bpos) as usize;
    let dir_size = read_u64_be(&blocks_info, &mut bpos) as usize;
    let _dir_flags = read_u32_be(&blocks_info, &mut bpos);
    let cab_name = read_cstr(&blocks_info, &mut bpos)?;

    let mut stream_data = Vec::with_capacity(dir_offset + dir_size);
    for (uncomp_sz, comp_sz, bflags) in blocks {
        let dec = decompress_block(&bundle[pos..pos + comp_sz], uncomp_sz, bflags)?;
        pos += comp_sz;
        stream_data.extend_from_slice(&dec);
    }

    let cab_bytes = stream_data[dir_offset..dir_offset + dir_size].to_vec();
    Ok((version_player, version_engine, cab_name, cab_bytes))
}

/// Packs a single CAB file back into a UnityFS v8 bundle using LZ4 block compression.
fn pack_unityfs(
    version_player: &str,
    version_engine: &str,
    cab_name: &str,
    cab_bytes: &[u8],
) -> Vec<u8> {
    const CHUNK: usize = 131072; // 128 KB
    let mut block_infos: Vec<(u32, u32, u16)> = Vec::new();
    let mut compressed_stream = Vec::new();

    for chunk in cab_bytes.chunks(CHUNK) {
        let comp = lz4_flex::block::compress(chunk);
        if comp.len() < chunk.len() {
            block_infos.push((chunk.len() as u32, comp.len() as u32, 0x0043));
            compressed_stream.extend_from_slice(&comp);
        } else {
            block_infos.push((chunk.len() as u32, chunk.len() as u32, 0x0040));
            compressed_stream.extend_from_slice(chunk);
        }
    }

    // Build blocks_info
    let mut bi = Vec::new();
    bi.extend_from_slice(&[0u8; 16]); // hash
    bi.extend_from_slice(&(block_infos.len() as u32).to_be_bytes());
    for (u, c, f) in &block_infos {
        bi.extend_from_slice(&u.to_be_bytes());
        bi.extend_from_slice(&c.to_be_bytes());
        bi.extend_from_slice(&f.to_be_bytes());
    }
    bi.extend_from_slice(&1u32.to_be_bytes()); // 1 dir entry
    bi.extend_from_slice(&0u64.to_be_bytes()); // offset 0
    bi.extend_from_slice(&(cab_bytes.len() as u64).to_be_bytes());
    bi.extend_from_slice(&4u32.to_be_bytes()); // flags=4 (serialized file)
    bi.extend_from_slice(cab_name.as_bytes());
    bi.push(0);

    let comp_bi = lz4_flex::block::compress(&bi);
    let flags: u32 = 0x243; // LZ4 + BlocksAndDirectoryCombined + BlocksInfoNeedPaddingAtStart

    let mut hdr = Vec::new();
    hdr.extend_from_slice(b"UnityFS\0");
    hdr.extend_from_slice(&8u32.to_be_bytes());
    hdr.extend_from_slice(version_player.as_bytes());
    hdr.push(0);
    hdr.extend_from_slice(version_engine.as_bytes());
    hdr.push(0);
    let size_pos = hdr.len();
    hdr.extend_from_slice(&0u64.to_be_bytes()); // placeholder total_size
    hdr.extend_from_slice(&(comp_bi.len() as u32).to_be_bytes());
    hdr.extend_from_slice(&(bi.len() as u32).to_be_bytes());
    hdr.extend_from_slice(&flags.to_be_bytes());
    while hdr.len() % 16 != 0 {
        hdr.push(0);
    }
    hdr.extend_from_slice(&comp_bi);
    while hdr.len() % 16 != 0 {
        hdr.push(0);
    }
    hdr.extend_from_slice(&compressed_stream);
    let total = hdr.len() as u64;
    hdr[size_pos..size_pos + 8].copy_from_slice(&total.to_be_bytes());
    hdr
}

/// Parses SerializedFile v22 object table and replaces MonoBehaviour payloads via callback.
fn patch_serialized_file<F>(cab: &[u8], mut patch_obj: F) -> Result<Vec<u8>, String>
where
    F: FnMut(&[u8]) -> Option<Vec<u8>>,
{
    let ver = u32::from_be_bytes(cab[8..12].try_into().unwrap());
    if ver < 22 {
        return Err(format!("Unsupported SerializedFile version: {ver}"));
    }
    let data_offset = u64::from_be_bytes(cab[32..40].try_into().unwrap()) as usize;

    // Locate metadata header after 48-byte SF v22 header
    let mut pos = 48;
    let _unity_ver = read_cstr(cab, &mut pos)?;
    pos += 4; // targetPlatform (i32)
    let enable_tt = cab[pos] != 0;
    pos += 1;
    if enable_tt {
        return Err("Unexpected TypeTree in audio bundle".into());
    }
    let type_count = u32::from_le_bytes(cab[pos..pos + 4].try_into().unwrap()) as usize;
    pos += 4;
    for _ in 0..type_count {
        let class_id = i32::from_le_bytes(cab[pos..pos + 4].try_into().unwrap());
        pos += 4;
        pos += 1; // is_stripped
        pos += 2; // script_type_index
        if class_id == 114 {
            pos += 16; // script_id hash
        }
        pos += 16; // old_type_hash
    }
    let obj_count = u32::from_le_bytes(cab[pos..pos + 4].try_into().unwrap()) as usize;
    pos += 4;
    pos = (pos + 3) & !3;

    let obj_table_start = pos;
    let mut objs: Vec<(i64, usize, usize, i32)> = Vec::with_capacity(obj_count);
    for _ in 0..obj_count {
        let path_id = i64::from_le_bytes(cab[pos..pos + 8].try_into().unwrap());
        let byte_start = u64::from_le_bytes(cab[pos + 8..pos + 16].try_into().unwrap()) as usize;
        let byte_size = u32::from_le_bytes(cab[pos + 16..pos + 20].try_into().unwrap()) as usize;
        let type_id = i32::from_le_bytes(cab[pos + 20..pos + 24].try_into().unwrap());
        pos += 24;
        objs.push((path_id, byte_start, byte_size, type_id));
    }

    let mut out = cab[..data_offset].to_vec();
    let mut new_table = Vec::with_capacity(obj_count * 24);

    for (path_id, old_start, old_size, type_id) in objs {
        while out.len() % 8 != 0 {
            out.push(0);
        }
        let abs_start = data_offset + old_start;
        let orig_slice = &cab[abs_start..abs_start + old_size];
        let payload = patch_obj(orig_slice).unwrap_or_else(|| orig_slice.to_vec());

        let new_rel_start = (out.len() - data_offset) as u64;
        let new_size = payload.len() as u32;
        out.extend_from_slice(&payload);

        new_table.extend_from_slice(&path_id.to_le_bytes());
        new_table.extend_from_slice(&new_rel_start.to_le_bytes());
        new_table.extend_from_slice(&new_size.to_le_bytes());
        new_table.extend_from_slice(&type_id.to_le_bytes());
    }

    out[obj_table_start..obj_table_start + new_table.len()].copy_from_slice(&new_table);
    let total_sz = out.len() as u64;
    out[24..32].copy_from_slice(&total_sz.to_be_bytes());
    Ok(out)
}

fn find_subslice(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack.windows(needle.len()).position(|w| w == needle)
}

pub fn patch_stream_bundle(
    orig_bundle: &[u8],
    stream_wems: &HashMap<String, Vec<u8>>,
) -> Result<(Vec<u8>, usize), String> {
    let (vp, ve, cab_name, cab) = unpack_unityfs(orig_bundle)?;
    let mut patched = 0usize;

    let new_cab = patch_serialized_file(&cab, |raw| {
        if raw.len() < 36 {
            return None;
        }
        let name_len = u32::from_le_bytes(raw[28..32].try_into().ok()?) as usize;
        if 32 + name_len > raw.len() {
            return None;
        }
        let name = std::str::from_utf8(&raw[32..32 + name_len]).ok()?;
        let new_wem = stream_wems.get(name)?;
        let riff_idx = find_subslice(raw, b"RIFF")?;
        if riff_idx < 4 {
            return None;
        }
        let old_len = u32::from_le_bytes(raw[riff_idx - 4..riff_idx].try_into().ok()?) as usize;
        let old_end_padded = (riff_idx + old_len + 3) & !3;
        let tail = &raw[old_end_padded..];

        let mut out = Vec::with_capacity(riff_idx + new_wem.len() + 8 + tail.len());
        out.extend_from_slice(&raw[..riff_idx - 4]);
        out.extend_from_slice(&(new_wem.len() as u32).to_le_bytes());
        out.extend_from_slice(new_wem);
        while out.len() % 4 != 0 {
            out.push(0);
        }
        out.extend_from_slice(tail);
        patched += 1;
        Some(out)
    })?;

    Ok((pack_unityfs(&vp, &ve, &cab_name, &new_cab), patched))
}

pub fn patch_battle_bundle(
    orig_bundle: &[u8],
    battle_wems: &HashMap<u32, Vec<u8>>,
) -> Result<(Vec<u8>, usize), String> {
    let (vp, ve, cab_name, cab) = unpack_unityfs(orig_bundle)?;
    let mut patched = 0usize;

    let new_cab = patch_serialized_file(&cab, |raw| {
        let bkhd = find_subslice(raw, b"BKHD")?;
        if bkhd < 4 {
            return None;
        }
        let old_bnk_len = u32::from_le_bytes(raw[bkhd - 4..bkhd].try_into().ok()?) as usize;
        let old_bnk_end_padded = (bkhd + old_bnk_len + 3) & !3;
        let tail = &raw[old_bnk_end_padded..];
        let bnk = &raw[bkhd..bkhd + old_bnk_len];

        let mut pos = 0usize;
        let mut order: Vec<[u8; 4]> = Vec::new();
        let mut chunks: HashMap<[u8; 4], Vec<u8>> = HashMap::new();
        while pos + 8 <= bnk.len() {
            let tag: [u8; 4] = bnk[pos..pos + 4].try_into().ok()?;
            let clen = u32::from_le_bytes(bnk[pos + 4..pos + 8].try_into().ok()?) as usize;
            order.push(tag);
            chunks.insert(tag, bnk[pos + 8..pos + 8 + clen].to_vec());
            pos += 8 + clen;
        }

        let didx = chunks.get(b"DIDX")?.clone();
        let data_old = chunks.get(b"DATA")?.clone();
        let mut new_didx = Vec::with_capacity(didx.len());
        let mut new_data = Vec::new();
        let mut size_updates: Vec<(u32, u32, u32)> = Vec::new();

        for entry in didx.chunks_exact(12) {
            let wid = u32::from_le_bytes(entry[0..4].try_into().unwrap());
            let off = u32::from_le_bytes(entry[4..8].try_into().unwrap()) as usize;
            let old_sz = u32::from_le_bytes(entry[8..12].try_into().unwrap());
            let wem: &[u8] = if let Some(rep) = battle_wems.get(&wid) {
                patched += 1;
                if rep.len() as u32 != old_sz {
                    size_updates.push((wid, old_sz, rep.len() as u32));
                }
                rep.as_slice()
            } else {
                &data_old[off..off + old_sz as usize]
            };

            while new_data.len() % 16 != 0 {
                new_data.push(0);
            }
            let new_off = new_data.len() as u32;
            new_data.extend_from_slice(wem);
            new_didx.extend_from_slice(&wid.to_le_bytes());
            new_didx.extend_from_slice(&new_off.to_le_bytes());
            new_didx.extend_from_slice(&(wem.len() as u32).to_le_bytes());
        }

        chunks.insert(*b"DIDX", new_didx);
        chunks.insert(*b"DATA", new_data);

        if let Some(hirc) = chunks.get_mut(b"HIRC") {
            for (wid, old_sz, new_sz) in size_updates {
                let mut pat = [0u8; 8];
                pat[..4].copy_from_slice(&wid.to_le_bytes());
                pat[4..].copy_from_slice(&old_sz.to_le_bytes());
                let mut rep = [0u8; 8];
                rep[..4].copy_from_slice(&wid.to_le_bytes());
                rep[4..].copy_from_slice(&new_sz.to_le_bytes());
                let mut i = 0;
                while i + 8 <= hirc.len() {
                    if hirc[i..i + 8] == pat {
                        hirc[i..i + 8].copy_from_slice(&rep);
                        i += 8;
                    } else {
                        i += 1;
                    }
                }
            }
        }

        let mut new_bnk = Vec::new();
        for tag in order {
            let c = &chunks[&tag];
            new_bnk.extend_from_slice(&tag);
            new_bnk.extend_from_slice(&(c.len() as u32).to_le_bytes());
            new_bnk.extend_from_slice(c);
        }

        let mut out = Vec::with_capacity(bkhd + new_bnk.len() + 8 + tail.len());
        out.extend_from_slice(&raw[..bkhd - 4]);
        out.extend_from_slice(&(new_bnk.len() as u32).to_le_bytes());
        out.extend_from_slice(&new_bnk);
        while out.len() % 4 != 0 {
            out.push(0);
        }
        out.extend_from_slice(tail);
        Some(out)
    })?;

    Ok((pack_unityfs(&vp, &ve, &cab_name, &new_cab), patched))
}
