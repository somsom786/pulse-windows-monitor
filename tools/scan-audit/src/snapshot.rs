// Current scanner.rs ScanTree format: LZ4 frame, fixed-width little-endian bincode 1.
use super::{Export, Issue, Meta, Result};
use bincode::Options;
use serde::Deserialize;
use std::io::{BufReader, Read};

#[derive(Deserialize)]
struct Header {
    _id: String,
    root: String,
    _started: u64,
    _duration: u64,
    _files: u64,
    _dirs: u64,
    _logical: u64,
    allocated: u64,
    errors: u64,
    total: u64,
    free: u64,
    _saved: u64,
    _hardlinks: u64,
    cancelled: bool,
    _fs: String,
}

struct Name {
    parent: u32,
    offset: u32,
    len: u16,
}

fn path(mut id: usize, nodes: &[Name], names: &[u8]) -> Result<String> {
    let mut parts = Vec::new();
    loop {
        let n = &nodes[id];
        let start = n.offset as usize;
        let bytes = names
            .get(start..start + n.len as usize)
            .ok_or("invalid name offset")?;
        parts.push(std::str::from_utf8(bytes)?.trim_end_matches('\\'));
        if id == 0 {
            break;
        }
        if n.parent as usize >= id {
            return Err("invalid parent".into());
        }
        id = n.parent as usize;
    }
    parts.reverse();
    Ok(parts.join("\\"))
}

pub(super) fn read(input: impl Read, paths: bool) -> Result<Export> {
    let mut r = BufReader::new(lz4_flex::frame::FrameDecoder::new(input));
    let codec = bincode::DefaultOptions::new()
        .with_fixint_encoding()
        .with_limit(16 << 20);
    let h: Header = codec.deserialize_from(&mut r)?;
    let count: u64 = codec.deserialize_from(&mut r)?;
    if count == 0 || count > u32::MAX as u64 {
        return Err("invalid node count".into());
    }
    // Avoid loading the full tree. Only --paths needs the parent and name tables.
    let mut nodes = Vec::new();
    let mut links = Vec::new();
    let mut node = [0; 52];
    for id in 0..count as usize {
        r.read_exact(&mut node)?;
        if paths {
            nodes.push(Name {
                parent: u32::from_le_bytes(node[..4].try_into()?),
                offset: u32::from_le_bytes(node[12..16].try_into()?),
                len: u16::from_le_bytes(node[16..18].try_into()?),
            });
        }
        if node[18] & 2 != 0 {
            links.push(id)
        } // F_LINK
    }
    let size: u64 = codec.deserialize_from(&mut r)?;
    let mut table = (&mut r).take(size);
    let mut names = Vec::new();
    if paths {
        table.read_to_end(&mut names)?;
    } else {
        std::io::copy(&mut table, &mut std::io::sink())?;
    }
    if table.limit() != 0 {
        return Err("truncated name table".into());
    }
    let errors: Vec<Issue> = codec.deserialize_from(&mut r)?;
    if r.read(&mut [0])? != 0 {
        return Err("unexpected trailing data".into());
    }
    let mut skipped = Vec::new();
    for id in links {
        skipped.push(if paths {
            path(id, &nodes, &names)?
        } else {
            String::new()
        });
    }
    Ok(Export {
        meta: Meta {
            root: Some(h.root),
            volume_total: Some(h.total),
            volume_free: Some(h.free),
            total_alloc: Some(h.allocated),
            errors: Some(h.errors),
            cancelled: Some(h.cancelled),
            scope: None,
        },
        errors,
        skipped_links: Some(skipped),
        synthetic: false,
    })
}
