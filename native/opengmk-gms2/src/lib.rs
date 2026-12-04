//! Read-only GameMaker Studio FORM index. No execution or asset extraction.
use std::io::{self, Read, Seek, SeekFrom};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Chunk {
    pub tag: [u8; 4],
    pub offset: u64,
    pub len: u32,
}
#[derive(Debug, PartialEq, Eq)]
pub struct Form {
    pub bytecode: u8,
    pub chunks: Vec<Chunk>,
}
fn invalid(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}
fn u32le(r: &mut impl Read) -> io::Result<u32> {
    let mut b = [0; 4]; r.read_exact(&mut b)?; Ok(u32::from_le_bytes(b))
}
impl Form {
    pub fn read(r: &mut (impl Read + Seek)) -> io::Result<Self> {
        let file_len = r.seek(SeekFrom::End(0))?;
        r.seek(SeekFrom::Start(0))?;
        let mut magic = [0; 4]; r.read_exact(&mut magic)?;
        if &magic != b"FORM" { return Err(invalid("not a GameMaker Studio FORM")); }
        let end = 8 + u64::from(u32le(r)?);
        if end != file_len { return Err(invalid("FORM length does not match file size")); }
        let mut pos = 8;
        let mut chunks = Vec::new();
        let mut bytecode = None;
        while pos < end {
            if end - pos < 8 { return Err(invalid("truncated chunk header")); }
            if chunks.len() >= 4096 { return Err(invalid("too many chunks")); }
            r.seek(SeekFrom::Start(pos))?;
            let mut tag = [0; 4]; r.read_exact(&mut tag)?;
            if !tag.iter().all(|b| b.is_ascii_uppercase() || b.is_ascii_digit()) {
                return Err(invalid("invalid chunk identifier"));
            }
            let len = u32le(r)?;
            let offset = pos + 8;
            let next = offset + u64::from(len);
            if next > end { return Err(invalid("chunk exceeds FORM boundary")); }
            if &tag == b"GEN8" {
                if bytecode.is_some() || len < 4 { return Err(invalid("invalid or duplicate GEN8")); }
                let mut header = [0; 4]; r.read_exact(&mut header)?;
                bytecode = Some(header[1]);
            }
            chunks.push(Chunk { tag, offset, len });
            pos = next;
        }
        let bytecode = bytecode.ok_or_else(|| invalid("GEN8 missing"))?;
        Ok(Self { bytecode, chunks })
    }
    pub fn chunk(&self, tag: &[u8; 4]) -> Option<&Chunk> {
        self.chunks.iter().find(|c| &c.tag == tag)
    }
    /// Read a chunk's pointer-list count, without allocating or decoding entries.
    pub fn pointer_count(&self, r: &mut (impl Read + Seek), tag: &[u8; 4]) -> io::Result<Option<u32>> {
        let Some(c) = self.chunk(tag) else { return Ok(None); };
        if c.len == 0 { return Ok(Some(0)); }
        if c.len < 4 { return Err(invalid("pointer-list count truncated")); }
        r.seek(SeekFrom::Start(c.offset))?;
        let n = u32le(r)?;
        if u64::from(n) * 4 + 4 > u64::from(c.len) {
            return Err(invalid("pointer-list table exceeds chunk"));
        }
        Ok(Some(n))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;
    fn form(chunks: &[(&[u8;4], &[u8])]) -> Vec<u8> {
        let mut body = Vec::new();
        for (tag, payload) in chunks {
            body.extend_from_slice(*tag);
            body.extend_from_slice(&(payload.len() as u32).to_le_bytes());
            body.extend_from_slice(payload);
        }
        let mut data = b"FORM".to_vec();
        data.extend_from_slice(&(body.len() as u32).to_le_bytes());
        data.extend_from_slice(&body); data
    }
    #[test] fn reads_bytecode_17_and_code_count() {
        let mut r = Cursor::new(form(&[(b"GEN8", &[0,17,0,0]), (b"CODE", &[1,0,0,0,24,0,0,0])]));
        let f = Form::read(&mut r).unwrap();
        assert_eq!(f.bytecode,17);
        assert_eq!(f.pointer_count(&mut r,b"CODE").unwrap(),Some(1));
        assert_eq!(f.chunk(b"CODE").unwrap().offset,28);
    }
    #[test] fn rejects_missing_gen8() {
        assert!(Form::read(&mut Cursor::new(form(&[(b"CODE",&[])]))).is_err());
    }
    #[test] fn rejects_duplicate_gen8() {
        assert!(Form::read(&mut Cursor::new(form(&[(b"GEN8",&[0,17,0,0]),(b"GEN8",&[0,17,0,0])]))).is_err());
    }
    #[test] fn rejects_truncation() {
        let mut v=form(&[(b"GEN8",&[0,17,0,0])]); v.pop();
        assert!(Form::read(&mut Cursor::new(v)).is_err());
    }
    #[test] fn rejects_chunk_overrun() {
        let mut v=form(&[(b"GEN8",&[0,17,0,0])]); v[12..16].copy_from_slice(&100u32.to_le_bytes());
        assert!(Form::read(&mut Cursor::new(v)).is_err());
    }
    #[test] fn rejects_bad_pointer_count() {
        let mut r=Cursor::new(form(&[(b"GEN8",&[0,17,0,0]),(b"CODE",&[255,0,0,0])]));
        let f=Form::read(&mut r).unwrap();
        assert!(f.pointer_count(&mut r,b"CODE").is_err());
    }
    #[test] fn rejects_bad_magic() {
        let mut v=form(&[(b"GEN8",&[0,17,0,0])]); v[0]=b'X';
        assert!(Form::read(&mut Cursor::new(v)).is_err());
    }
}

pub mod bytecode;

pub mod control_flow;
pub mod aot;

pub mod resources;

pub mod textures;

pub mod symbols;

pub mod cfg;

pub mod aot_cfg;

pub mod ir;

pub mod native_c;

pub mod leaf_aot;

pub mod state_aot;

pub mod native_link;

pub mod native_builtins;

pub mod objects;

pub mod rooms;

pub mod sprites;

pub mod room_geometry;

pub mod room_layers;

pub mod tiles;
