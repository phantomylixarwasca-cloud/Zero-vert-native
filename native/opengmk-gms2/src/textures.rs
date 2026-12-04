//! Texture page discovery and bounded PNG/GM-QOI RGBA decoding.
use crate::{Form,invalid,u32le,resources::{atlas,record_offsets}};
use std::{io::{self,Read,Seek,SeekFrom,Cursor},collections::{BTreeMap,BTreeSet}};
const MAX_PIXELS:u64=4096*4096;
const MAX_BLOB:u64=128*1024*1024;
#[derive(Clone,Copy,Debug,PartialEq,Eq,Ord,PartialOrd)]
pub enum Format{Png,GmQoi,BzipQoi,Dds}
#[derive(Clone,Debug)]
pub struct Page{pub id:usize,pub offset:u64,pub end:u64,pub width:u32,pub height:u32,pub format:Format}
fn dimensions(h:&[u8;24])->Option<(Format,u32,u32)>{
    let le=|n:usize|u32::from_le_bytes(h[n..n+4].try_into().unwrap());
    let be=|n:usize|u32::from_be_bytes(h[n..n+4].try_into().unwrap());
    let short=|n:usize|u16::from_le_bytes(h[n..n+2].try_into().unwrap()) as u32;
    let (f,w,h)=if h.starts_with(b"\x89PNG\r\n\x1a\n")&&&h[12..16]==b"IHDR"{
        (Format::Png,be(16),be(20))
    }else if h.starts_with(b"fioq"){(Format::GmQoi,short(4),short(6))}
    else if h.starts_with(b"2zoq"){(Format::BzipQoi,short(4),short(6))}
    else if h.starts_with(b"DDS "){(Format::Dds,le(16),le(12))}
    else{return None;};
    if w==0||h==0||u64::from(w)*u64::from(h)>MAX_PIXELS{return None;}
    Some((f,w,h))
}
pub fn pages(form:&Form,r:&mut(impl Read+Seek))->io::Result<Vec<Page>>{
    let records=record_offsets(form,r,b"TXTR",8)?;
    let c=form.chunk(b"TXTR").unwrap();
    let end=c.offset+u64::from(c.len);
    if records.is_empty(){return Ok(vec![]);}
    let mut layouts=Vec::new();
    // Known inline TXTR record layouts, selected only by consistent recognized image pointers.
    for field in [4u64,8,12,24]{
        let min_blob=records.iter().copied().max().unwrap()+field+4;
        let mut list=Vec::new();
        let mut ok=true;
        for (id,&record) in records.iter().enumerate(){
            if record+field+4>end || records.iter().any(|&p|p>record&&p<record+field+4){ok=false;break;}
            r.seek(SeekFrom::Start(record+field))?;
            let p=u64::from(u32le(r)?);
            if p==0{continue;} // external texture
            if p<min_blob||p+24>end{ok=false;break;}
            r.seek(SeekFrom::Start(p))?;
            let mut h=[0;24];r.read_exact(&mut h)?;
            match dimensions(&h){
                Some((format,width,height))=>list.push(Page{id,offset:p,end,width,height,format}),
                None=>{ok=false;break;}
            }
        }
        if ok&&!list.is_empty(){layouts.push(list);}
    }
    layouts.sort_by_key(|v|std::cmp::Reverse(v.len()));
    let mut list=layouts.first().cloned().ok_or_else(||invalid("no supported inline TXTR layout"))?;
    if layouts.get(1).is_some_and(|v|v.len()==list.len()&&v.iter().zip(&list).any(|(a,b)|a.offset!=b.offset)){
        return Err(invalid("ambiguous TXTR pointer layout"));
    }
    let starts:BTreeSet<_>=list.iter().map(|p|p.offset).collect();
    for p in &mut list{p.end=starts.range((std::ops::Bound::Excluded(p.offset),std::ops::Bound::Unbounded)).next().copied().unwrap_or(end);}
    Ok(list)
}
fn signed(v:u8,bits:u8)->i8{((v<<(8-bits)) as i8)>>(8-bits)}
fn next(data:&[u8],pos:&mut usize)->io::Result<u8>{
    let b=*data.get(*pos).ok_or_else(||invalid("truncated GM-QOI opcode"))?;
    *pos+=1;Ok(b)
}
pub fn decode_qoi(data:&[u8],w:u32,h:u32)->io::Result<Vec<u8>>{
    let total=u64::from(w)*u64::from(h);
    if total==0||total>MAX_PIXELS||data.len()<12||!data.starts_with(b"fioq"){return Err(invalid("invalid GM-QOI header or dimensions"));}
    if u16::from_le_bytes([data[4],data[5]]) as u32!=w||u16::from_le_bytes([data[6],data[7]]) as u32!=h{return Err(invalid("GM-QOI dimension mismatch"));}
    let n=u32::from_le_bytes(data[8..12].try_into().unwrap()) as usize;
    let bytes=data.get(12..12+n).ok_or_else(||invalid("GM-QOI payload truncated"))?;
    let mut rgba=Vec::with_capacity(total as usize*4);
    let mut px=[0u8,0,0,255];
    let mut index=[[0u8;4];64];
    let mut pos=0;
    while rgba.len()<total as usize*4{
        let op=next(bytes,&mut pos)?;
        let mut repeat=1usize;
        match op{
            0x00..=0x3f=>px=index[op as usize],
            0x40..=0x5f=>repeat=1+usize::from(op&31),
            0x60..=0x7f=>repeat=33+(usize::from(op&31)<<8)+usize::from(next(bytes,&mut pos)?),
            0x80..=0xbf=>{
                for (i,shift) in [4,2,0].into_iter().enumerate(){px[i]=px[i].wrapping_add_signed(signed((op>>shift)&3,2));}
            },
            0xc0..=0xdf=>{
                let b=next(bytes,&mut pos)?;
                let delta=[signed(op&31,5),signed(b>>4,4),signed(b&15,4)];
                for i in 0..3{px[i]=px[i].wrapping_add_signed(delta[i]);}
            },
            0xe0..=0xef=>{
                let x=next(bytes,&mut pos)?;let y=next(bytes,&mut pos)?;
                let word=(u32::from(op)<<16)|(u32::from(x)<<8)|u32::from(y);
                for (i,shift) in [15,10,5,0].into_iter().enumerate(){px[i]=px[i].wrapping_add_signed(signed(((word>>shift)&31)as u8,5));}
            },
            _=>{for i in 0..4{if op&(8>>i)!=0{px[i]=next(bytes,&mut pos)?;}}}
        }
        if repeat>(total as usize-rgba.len()/4){return Err(invalid("GM-QOI run exceeds pixel count"));}
        let slot=(px[0]^px[1]^px[2]^px[3])as usize&63;
        index[slot]=px;
        for _ in 0..repeat{rgba.extend_from_slice(&px);}
    }
    // Some GM encoders pad the encoded data. Nonzero trailing bytes are not accepted.
    if bytes[pos..].iter().any(|b|*b!=0){return Err(invalid("GM-QOI unexpected trailing data"));}
    Ok(rgba)
}
/// Decode the GameMaker 2zoq container (8-byte legacy or 12-byte modern header).
pub fn decode_bzip_qoi(data:&[u8],w:u32,h:u32)->io::Result<Vec<u8>>{
    let total=u64::from(w)*u64::from(h);
    if total==0||total>MAX_PIXELS||data.len()<12||!data.starts_with(b"2zoq"){return Err(invalid("invalid BZip2-QOI header"));}
    if u16::from_le_bytes([data[4],data[5]]) as u32!=w||u16::from_le_bytes([data[6],data[7]]) as u32!=h{return Err(invalid("BZip2-QOI dimension mismatch"));}
    let valid_header=|p:usize|data.get(p..p+4).is_some_and(|v|v.starts_with(b"BZh")&&(b'1'..=b'9').contains(&v[3]));
    let (start,declared)=if valid_header(12){(12,Some(u32::from_le_bytes(data[8..12].try_into().unwrap())as u64))}
    else if valid_header(8){(8,None)}else{return Err(invalid("BZip2 stream header missing"));};
    // Each GM-QOI pixel consumes at most five encoded bytes plus the 12-byte header
    // and a small allowance for encoder alignment.
    let limit=total*5+64;
    if declared.is_some_and(|n|n>limit||n<12){return Err(invalid("BZip2-QOI declared size exceeds bound"));}
    let mut qoi=Vec::new();
    let decoder=bzip2::read::BzDecoder::new(&data[start..]);
    decoder.take(limit+1).read_to_end(&mut qoi)?;
    if qoi.len()as u64>limit{return Err(invalid("BZip2-QOI decompression bound exceeded"));}
    if declared.is_some_and(|n|n!=qoi.len()as u64){return Err(invalid("BZip2-QOI uncompressed length mismatch"));}
    decode_qoi(&qoi,w,h)
}
pub fn decode_page(r:&mut(impl Read+Seek),p:&Page)->io::Result<Vec<u8>>{
    let length=p.end.checked_sub(p.offset).ok_or_else(||invalid("negative texture blob length"))?;
    if length>MAX_BLOB{return Err(invalid("texture blob limit exceeded"));}
    r.seek(SeekFrom::Start(p.offset))?;
    let mut b=vec![0;length as usize];r.read_exact(&mut b)?;
    match p.format{
        Format::GmQoi=>decode_qoi(&b,p.width,p.height),
        Format::BzipQoi=>decode_bzip_qoi(&b,p.width,p.height),
        Format::Png=>{
            let mut d=png::Decoder::new(Cursor::new(b));
            d.set_transformations(png::Transformations::EXPAND|png::Transformations::STRIP_16);
            d.set_limits(png::Limits{bytes:128*1024*1024});
            let mut reader=d.read_info().map_err(|e|invalid(&e.to_string()))?;
            let mut pixels=vec![0;reader.output_buffer_size()];
            let info=reader.next_frame(&mut pixels).map_err(|e|invalid(&e.to_string()))?;
            if info.width!=p.width||info.height!=p.height{return Err(invalid("PNG dimension mismatch"));}
            let src=&pixels[..info.buffer_size()];
            let mut out=Vec::with_capacity(p.width as usize*p.height as usize*4);
            match info.color_type{
                png::ColorType::Rgba=>out.extend_from_slice(src),
                png::ColorType::Rgb=>for q in src.chunks_exact(3){out.extend_from_slice(&[q[0],q[1],q[2],255]);},
                png::ColorType::Grayscale=>for &q in src{out.extend_from_slice(&[q,q,q,255]);},
                png::ColorType::GrayscaleAlpha=>for q in src.chunks_exact(2){out.extend_from_slice(&[q[0],q[0],q[0],q[1]]);},
                _=>return Err(invalid("unsupported PNG color type")),
            }
            if out.len()!=p.width as usize*p.height as usize*4{return Err(invalid("PNG output length mismatch"));}
            Ok(out)
        },
        _=>Err(io::Error::new(io::ErrorKind::Unsupported,"texture codec not implemented")),
    }
}
#[derive(Debug,Default)]
pub struct TextureAudit{pub formats:BTreeMap<Format,usize>,pub inline:usize,pub decoded:usize,pub decoded_bytes:u64,pub unsupported:usize,pub invalid_rectangles:usize,pub errors:Vec<String>}
pub fn audit(form:&Form,r:&mut(impl Read+Seek))->io::Result<TextureAudit>{
    let pages=pages(form,r)?;
    let mut a=TextureAudit{inline:pages.len(),..Default::default()};
    let map:BTreeMap<_,_>=pages.iter().map(|p|(p.id,p)).collect();
    for item in atlas(form,r)?{
        if let Some(id)=item.texture_page{
            if let Some(p)=map.get(&(id as usize)){
                let rect=item.source;
                if u32::from(rect.x)+u32::from(rect.width)>p.width||u32::from(rect.y)+u32::from(rect.height)>p.height{a.invalid_rectangles+=1;}
            }
        }
    }
    for p in pages{
        *a.formats.entry(p.format).or_default()+=1;
        match decode_page(r,&p){
            Ok(rgba)=>{a.decoded+=1;a.decoded_bytes+=rgba.len()as u64;},
            Err(e) if e.kind()==io::ErrorKind::Unsupported=>a.unsupported+=1,
            Err(e)=>a.errors.push(format!("page {} {:?}: {}",p.id,p.format,e)),
        }
    }
    Ok(a)
}
#[cfg(test)]mod tests{
    use super::*;
    fn qoi(w:u16,h:u16,data:&[u8])->Vec<u8>{let mut b=b"fioq".to_vec();b.extend(w.to_le_bytes());b.extend(h.to_le_bytes());b.extend((data.len()as u32).to_le_bytes());b.extend(data);b}
    #[test]fn qoi_rgba_run(){assert_eq!(decode_qoi(&qoi(2,1,&[0xff,1,2,3,4,0x40]),2,1).unwrap(),vec![1,2,3,4,1,2,3,4]);}
    #[test]fn qoi_signed_delta(){assert_eq!(decode_qoi(&qoi(2,1,&[0xff,10,20,30,40,0x80|0x30|0x04]),2,1).unwrap(),vec![10,20,30,40,9,21,30,40]);}
    #[test]fn qoi_truncated(){assert!(decode_qoi(&qoi(1,1,&[0xff,1]),1,1).is_err());}
    #[test]fn qoi_overrun(){assert!(decode_qoi(&qoi(1,1,&[0x41]),1,1).is_err());}
    fn bz_fixture(modern:bool)->Vec<u8>{
        use std::io::Write;
        let inner=qoi(2,1,&[0xff,21,22,23,24,0x40]);
        let mut e=bzip2::write::BzEncoder::new(Vec::new(),bzip2::Compression::fast());
        e.write_all(&inner).unwrap();let compressed=e.finish().unwrap();
        let mut b=b"2zoq".to_vec();b.extend(2u16.to_le_bytes());b.extend(1u16.to_le_bytes());
        if modern{b.extend((inner.len()as u32).to_le_bytes());}
        b.extend(compressed);b
    }
    #[test]fn bzip_modern(){assert_eq!(decode_bzip_qoi(&bz_fixture(true),2,1).unwrap(),vec![21,22,23,24,21,22,23,24]);}
    #[test]fn bzip_legacy(){assert_eq!(decode_bzip_qoi(&bz_fixture(false),2,1).unwrap(),vec![21,22,23,24,21,22,23,24]);}
    #[test]fn bzip_declared_mismatch(){let mut b=bz_fixture(true);b[8..12].copy_from_slice(&13u32.to_le_bytes());assert!(decode_bzip_qoi(&b,2,1).is_err());}
    #[test]fn bzip_truncated(){let mut b=bz_fixture(true);b.truncate(20);assert!(decode_bzip_qoi(&b,2,1).is_err());}
    #[test]fn png_roundtrip(){
        let mut bytes=Vec::new();{let mut e=png::Encoder::new(&mut bytes,1,1);e.set_color(png::ColorType::Rgba);e.set_depth(png::BitDepth::Eight);let mut w=e.write_header().unwrap();w.write_image_data(&[10,20,30,40]).unwrap();}
        let p=Page{id:0,offset:0,end:bytes.len()as u64,width:1,height:1,format:Format::Png};
        assert_eq!(decode_page(&mut Cursor::new(bytes),&p).unwrap(),vec![10,20,30,40]);
    }
}
