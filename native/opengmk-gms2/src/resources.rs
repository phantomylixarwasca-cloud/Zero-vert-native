//! Read-only modern resource metadata. Does not decode image pixels or upload GPU textures.
use crate::{Form,invalid,u32le};
use std::io::{self,Read,Seek,SeekFrom};
use std::collections::BTreeSet;
pub(crate) fn record_offsets(form:&Form,r:&mut(impl Read+Seek),tag:&[u8;4],min_len:u64)->io::Result<Vec<u64>>{
    let c=form.chunk(tag).ok_or_else(||invalid("resource chunk missing"))?;
    let count=form.pointer_count(r,tag)?.unwrap_or(0);
    if count>1_000_000{return Err(invalid("resource count limit"));}
    let first=c.offset+4+u64::from(count)*4;
    let end=c.offset+u64::from(c.len);
    let mut offsets=Vec::with_capacity(count as usize);
    for i in 0..count{
        r.seek(SeekFrom::Start(c.offset+4+u64::from(i)*4))?;
        let p=u64::from(u32le(r)?);
        if p<first||p+min_len>end{return Err(invalid(&format!("{} record {i} outside chunk",String::from_utf8_lossy(tag))));}
        offsets.push(p);
    }
    Ok(offsets)
}
/// Validate the static sprite pointer table before exposing its index range.
pub fn sprite_count(form:&Form,r:&mut(impl Read+Seek))->io::Result<usize>{
    Ok(record_offsets(form,r,b"SPRT",4)?.len())
}
/// Map each sprite's validated name pointer to its original STRG literal ID.
pub fn sprite_name_ids(form:&Form,r:&mut(impl Read+Seek))->io::Result<Vec<u32>>{
    let strings=record_offsets(form,r,b"STRG",4)?;
    let names:std::collections::BTreeMap<_,_>=strings.iter().enumerate().map(|(i,p)|(p+4,i as u32)).collect();
    let mut out=Vec::new();
    for p in record_offsets(form,r,b"SPRT",4)?{
        r.seek(SeekFrom::Start(p))?;
        let name=u64::from(u32le(r)?);
        out.push(*names.get(&name).ok_or_else(||invalid("sprite name outside STRG"))?);
    }
    Ok(out)
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Rect {pub x:u16,pub y:u16,pub width:u16,pub height:u16}
#[derive(Clone,Debug,PartialEq,Eq)]
pub struct AtlasItem {
    pub address:u64,
    pub source:Rect,
    pub target:Rect,
    pub bounding_width:u16,pub bounding_height:u16,
    pub texture_page:Option<u16>,
}
pub fn atlas(form:&Form,r:&mut(impl Read+Seek))->io::Result<Vec<AtlasItem>>{
    let page_count=form.pointer_count(r,b"TXTR")?.ok_or_else(||invalid("TXTR missing"))?;
    let offsets=record_offsets(form,r,b"TPAG",22)?;
    let mut out=Vec::with_capacity(offsets.len());
    for address in offsets{
        r.seek(SeekFrom::Start(address))?;
        let mut b=[0u8;22];r.read_exact(&mut b)?;
        let v=|i:usize|u16::from_le_bytes([b[2*i],b[2*i+1]]);
        let page=v(10) as i16;
        let texture_page=match page{-1=>None,n if n>=0&&(n as u32)<page_count=>Some(n as u16),_=>return Err(invalid("TPAG texture page id out of range"))};
        out.push(AtlasItem{address,source:Rect{x:v(0),y:v(1),width:v(2),height:v(3)},target:Rect{x:v(4),y:v(5),width:v(6),height:v(7)},bounding_width:v(8),bounding_height:v(9),texture_page});
    }
    Ok(out)
}
#[derive(Debug,Default)]
pub struct ResourceAudit{pub atlas_items:usize,pub texture_pages:usize,pub mapped_pages:usize,pub missing_page:usize,pub empty_rectangles:usize,pub string_records:usize,pub named_records:usize,pub unresolved_names:usize}
pub fn audit(form:&Form,r:&mut(impl Read+Seek))->io::Result<ResourceAudit>{
    let items=atlas(form,r)?;
    let pages=record_offsets(form,r,b"TXTR",4)?;
    let strings=record_offsets(form,r,b"STRG",4)?;
    let str_chunk=form.chunk(b"STRG").unwrap();
    let end=str_chunk.offset+u64::from(str_chunk.len);
    let mut names=BTreeSet::new();
    for p in &strings{
        r.seek(SeekFrom::Start(*p))?;
        let len=u64::from(u32le(r)?);
        if p+4+len+1>end{return Err(invalid("STRG length outside chunk"));}
        r.seek(SeekFrom::Start(p+4+len))?;
        let mut nul=[0];r.read_exact(&mut nul)?;
        if nul[0]!=0{return Err(invalid("STRG missing terminator"));}
        names.insert(p+4);
    }
    let mut a=ResourceAudit{atlas_items:items.len(),texture_pages:pages.len(),string_records:strings.len(),..Default::default()};
    let mut used=BTreeSet::new();
    for item in items{
        if let Some(p)=item.texture_page{used.insert(p);}else{a.missing_page+=1;}
        if item.source.width==0||item.source.height==0{a.empty_rectangles+=1;}
    }
    a.mapped_pages=used.len();
    for tag in [b"SPRT",b"OBJT",b"ROOM",b"SHDR",b"CODE"]{
        for p in record_offsets(form,r,tag,4)?{
            r.seek(SeekFrom::Start(p))?;
            let name=u64::from(u32le(r)?);
            a.named_records+=1;
            if !names.contains(&name){a.unresolved_names+=1;}
        }
    }
    Ok(a)
}
#[cfg(test)]mod tests{
    use super::*;use std::io::Cursor;
    fn chunk(v:&mut Vec<u8>,tag:&[u8;4],data:&[u8]){v.extend_from_slice(tag);v.extend_from_slice(&(data.len() as u32).to_le_bytes());v.extend_from_slice(data);}
    fn fixture(page:u16)->Vec<u8>{
        let mut v=b"FORM\0\0\0\0".to_vec();
        chunk(&mut v,b"GEN8",&[0,17,0,0]);
        // TXTR starts at 28: one record at 36.
        let mut tx=Vec::new();for n in [1u32,36,0]{tx.extend_from_slice(&n.to_le_bytes());}
        chunk(&mut v,b"TXTR",&tx);
        // TPAG starts at 48: one record at 56.
        let mut tp=Vec::new();for n in [1u32,56]{tp.extend_from_slice(&n.to_le_bytes());}
        for n in [4u16,8,32,16,0,0,32,16,32,16,page]{tp.extend_from_slice(&n.to_le_bytes());}
        chunk(&mut v,b"TPAG",&tp);
        let len=(v.len()-8)as u32;v[4..8].copy_from_slice(&len.to_le_bytes());v
    }
    #[test]fn maps_texture(){let mut r=Cursor::new(fixture(0));let f=Form::read(&mut r).unwrap();let a=atlas(&f,&mut r).unwrap();assert_eq!(a[0].source,Rect{x:4,y:8,width:32,height:16});assert_eq!(a[0].texture_page,Some(0));}
    #[test]fn rejects_invalid_page(){let mut r=Cursor::new(fixture(1));let f=Form::read(&mut r).unwrap();assert!(atlas(&f,&mut r).is_err());}
    #[test]fn null_page(){let mut r=Cursor::new(fixture(65535));let f=Form::read(&mut r).unwrap();assert_eq!(atlas(&f,&mut r).unwrap()[0].texture_page,None);}
}
