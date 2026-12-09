use std::collections::HashMap;
use std::io::Read;

use flate2::read::DeflateDecoder;

/// Entries of a zip (jar, resource pack) whose names pass `keep`, inflated. Handles zip64 directories.
pub fn read(zip: &[u8], keep: impl Fn(&str) -> bool) -> Result<HashMap<String, Vec<u8>>, String> {
    let u16_at = |at: usize| zip.get(at..at + 2).map(|b| u16::from_le_bytes([b[0], b[1]]) as usize);
    let u32_at = |at: usize| zip.get(at..at + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize);
    let u64_at = |at: usize| zip.get(at..at + 8).map(|b| u64::from_le_bytes(b.try_into().unwrap()) as usize);
    let bad = || "not a zip file".to_string();

    let mut end = zip.len().checked_sub(22).ok_or_else(bad)?;
    while u32_at(end) != Some(0x0605_4b50) {
        end = end.checked_sub(1).ok_or_else(bad)?;
    }
    let mut count = u16_at(end + 10).ok_or_else(bad)?;
    let mut offset = u32_at(end + 16).ok_or_else(bad)?;
    if (count == 0xffff || offset == 0xffff_ffff) && end >= 20 && u32_at(end - 20) == Some(0x0706_4b50) {
        let record = u64_at(end - 12).ok_or_else(bad)?;
        count = u64_at(record + 32).ok_or_else(bad)?;
        offset = u64_at(record + 48).ok_or_else(bad)?;
    }

    let mut files = HashMap::new();
    for _ in 0..count {
        if u32_at(offset) != Some(0x0201_4b50) {
            return Err("broken zip directory".into());
        }
        let method = u16_at(offset + 10).ok_or_else(bad)?;
        let size = u32_at(offset + 20).ok_or_else(bad)?;
        let name_len = u16_at(offset + 28).ok_or_else(bad)?;
        let extra_len = u16_at(offset + 30).ok_or_else(bad)?;
        let comment_len = u16_at(offset + 32).ok_or_else(bad)?;
        let local = u32_at(offset + 42).ok_or_else(bad)?;
        let name = String::from_utf8_lossy(zip.get(offset + 46..offset + 46 + name_len).ok_or_else(bad)?).into_owned();
        offset += 46 + name_len + extra_len + comment_len;
        if name.ends_with('/') || !keep(&name) {
            continue;
        }
        let start = local + 30 + u16_at(local + 26).ok_or_else(bad)? + u16_at(local + 28).ok_or_else(bad)?;
        let data = zip.get(start..start + size).ok_or_else(bad)?;
        let data = match method {
            0 => data.to_vec(),
            8 => {
                let mut out = Vec::new();
                DeflateDecoder::new(data).read_to_end(&mut out).map_err(|e| format!("{name}: {e}"))?;
                out
            }
            other => {
                return Err(format!("{name}: compression method {other} is not supported"));
            }
        };
        files.insert(name, data);
    }
    Ok(files)
}
