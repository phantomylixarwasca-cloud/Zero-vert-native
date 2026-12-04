//! GMS2 tileset headers and 2024.2+ compressed tile maps, read-only.
//! Format follows public UndertaleModTool UndertaleBackground/UndertaleRoom.
//! Preserve raw tile words; no assumption about flag semantics or animation.
use crate::{Form,invalid,u32le,resources::{self,AtlasItem},room_layers};
use std::{collections::{BTreeMap,BTreeSet},io::{self,Read,Seek,SeekFrom}};
#[derive(Debug)]
pub struct Tileset{pub atlas:Option<usize>,pub width:u32,pub height:u32,pub separation:[u32;2],pub border:[u32;2],pub columns:u32,pub frames:u32,pub count:u32,pub tile_ids:Vec<u32>}
fn word(r:&mut(impl Read+Seek),p:u64,end:u64)->io::Result<u32>{
    if p.checked_add(4).is_none_or(|e|e>end){return Err(invalid("tile word outside record"))}
    r.seek(SeekFrom::Start(p))?;u32le(r)
}
fn parse_set(r:&mut(impl Read+Seek),p:u64,end:u64,atlas:&BTreeMap<u64,usize>,names:&BTreeSet<u64>,separated:bool,last:bool)->io::Result<Tileset>{
    if !names.contains(&u64::from(word(r,p,end)?)){return Err(invalid("tileset name pointer"))}
    for off in [4,8,12]{if word(r,p+off,end)?>1{return Err(invalid("tileset boolean"))}}
    let ptr=u64::from(word(r,p+16,end)?);
    let atlas=if ptr==0{None}else{Some(*atlas.get(&ptr).ok_or_else(||invalid("tileset atlas pointer"))?)};
    let width=word(r,p+24,end)?;let height=word(r,p+28,end)?;
    let separation=if separated{[word(r,p+32,end)?,word(r,p+36,end)?]}else{[0,0]};
    let q=p+32+if separated{8}else{0};
    let border=[word(r,q,end)?,word(r,q+4,end)?];
    let columns=word(r,q+8,end)?;let frames=word(r,q+12,end)?;let count=word(r,q+16,end)?;
    if width==0||height==0||width>65535||height>65535||columns==0||frames==0||count==0{return Err(invalid("tileset dimensions or count"))}
    let entries=u64::from(frames)*u64::from(count);
    if entries>10_000_000{return Err(invalid("tileset frame table limit"))}
    let finish=q+32+entries*4;
    if finish>end{return Err(invalid(&format!("tileset frame table exceeds record: expected={finish} end={end} frames={frames} count={count}")))}
    // BGND records use 8-byte alignment in modern GMS2 (see public
    // UndertaleChunkBGND format). Older packed records can have no padding.
    // The final record may also have FORM chunk padding.
    let trailing=end-finish;
    let align8=(8-finish%8)%8;
    let valid_padding=if last{trailing<=15}else{trailing==0||trailing==align8};
    if !valid_padding{return Err(invalid(&format!("tileset frame table extent: trailing={trailing} expected_align8={align8} last={last} frames={frames} count={count}")))}
    r.seek(SeekFrom::Start(finish))?;
    let mut padding=[0u8;15];r.read_exact(&mut padding[..trailing as usize])?;
    if padding[..trailing as usize].iter().any(|&b|b!=0){return Err(invalid("tileset nonzero trailing bytes"))}
    let mut tile_ids=Vec::with_capacity(entries as usize);
    r.seek(SeekFrom::Start(q+32))?;
    for _ in 0..entries{tile_ids.push(u32le(r)?);}
    Ok(Tileset{atlas,width,height,separation,border,columns,frames,count,tile_ids})
}
pub fn read_sets(form:&Form,r:&mut(impl Read+Seek),items:&[AtlasItem])->io::Result<Vec<Tileset>>{
    let offsets=resources::record_offsets(form,r,b"BGND",64)?;
    let atlas=items.iter().enumerate().map(|(i,a)|(a.address,i)).collect();
    let names=resources::record_offsets(form,r,b"STRG",4)?.into_iter().map(|p|p+4).collect();
    let sorted:BTreeSet<_>=offsets.iter().copied().collect();
    if sorted.len()!=offsets.len(){return Err(invalid("duplicate BGND pointer"))}
    let chunk=form.chunk(b"BGND").unwrap();let end=chunk.offset+u64::from(chunk.len);
    let mut candidates=Vec::new();let mut errors=Vec::new();
    for separated in [false,true]{
        let mut v=Vec::new();let mut error=None;
        for (i,&p) in offsets.iter().enumerate(){
            let e=sorted.range((std::ops::Bound::Excluded(p),std::ops::Bound::Unbounded)).next().copied().unwrap_or(end);
            match parse_set(r,p,e,&atlas,&names,separated,p==*sorted.last().unwrap()){Ok(t)=>v.push(t),Err(e)=>{error=Some(format!("separation={separated} BGND {i}: {e}"));break}}
        }
        if let Some(e)=error{errors.push(e)}else{candidates.push(v)}
    }
    if candidates.len()!=1{return Err(invalid(&format!("tileset layout candidates={} rejected={errors:?}",candidates.len())))}
    Ok(candidates.pop().unwrap())
}
#[derive(Debug)]
pub struct Grid{pub tileset:Option<usize>,pub width:u32,pub height:u32,pub words:Vec<u32>}
pub fn read_grid(r:&mut(impl Read+Seek),start:u64,end:u64,sets:usize)->io::Result<Grid>{
    let id=word(r,start,end)? as i32;
    let tileset=if id==-1{None}else if id>=0&&(id as usize)<sets{Some(id as usize)}else{return Err(invalid("tile layer tileset index"))};
    let width=word(r,start+4,end)?;let height=word(r,start+8,end)?;
    let n=u64::from(width)*u64::from(height);
    if n>16_000_000||(width==0)!=(height==0){return Err(invalid("tile grid dimensions"))}
    let mut p=start+12;let mut words=Vec::with_capacity(n as usize);
    while words.len()<n as usize{
        if p>=end{return Err(invalid("truncated tile run"))}
        r.seek(SeekFrom::Start(p))?;let mut op=[0];r.read_exact(&mut op)?;p+=1;
        let repeat=op[0]>=128;
        let len=if repeat{usize::from(op[0]&127)+1}else{usize::from(op[0])};
        if len==0||len>n as usize-words.len(){return Err(invalid("tile run overflows grid"))}
        if repeat{let v=word(r,p,end)?;p+=4;words.resize(words.len()+len,v);}
        else{for _ in 0..len{words.push(word(r,p,end)?);p+=4;}}
    }
    // Documented compiler sentinel: a run of two 0xffffffff words after
    // the final differing cells (or a one-cell grid). Not part of the map.
    if n>0&&(n==1||words[words.len()-1]!=words[words.len()-2]){
        if p>=end{return Err(invalid("tile sentinel missing"))}
        r.seek(SeekFrom::Start(p))?;let mut op=[0];r.read_exact(&mut op)?;p+=1;
        if op[0]!=0x81||word(r,p,end)?!=u32::MAX{return Err(invalid("tile sentinel mismatch"))}
        p+=4;
    }
    if end-p>3{return Err(invalid("tile grid trailing data"))}
    Ok(Grid{tileset,width,height,words})
}
/// Pixel-space source corners in destination TL, TR, BR, BL order.
#[derive(Debug,PartialEq)]
pub struct TileQuad{pub page:u16,pub uv:[[u32;2];4],pub xy:[[f32;2];4]}
/// Static tiles only. Output borders belong to the packed atlas, not the
/// room grid. Reject trimmed/scaled atlases until their mapping is supported.
pub fn quad(set:&Tileset,atlas:&AtlasItem,w:u32,col:u32,row:u32,offset:[f32;2])->Option<TileQuad>{
    let index=w&0x0fff_ffff;let flags=w>>28;
    if index==0||index>=set.count||flags>7||set.frames!=1||set.columns==0{return None}
    if flags&4!=0&&set.width!=set.height{return None}
    let page=atlas.texture_page?;
    if atlas.target.x!=0||atlas.target.y!=0||atlas.source.width!=atlas.target.width||atlas.source.height!=atlas.target.height{return None}
    let x=u64::from(set.border[0])+u64::from(index%set.columns)*(u64::from(set.width)+2*u64::from(set.border[0]));
    let y=u64::from(set.border[1])+u64::from(index/set.columns)*(u64::from(set.height)+2*u64::from(set.border[1]));
    if x+u64::from(set.width)>u64::from(atlas.source.width)||y+u64::from(set.height)>u64::from(atlas.source.height){return None}
    let x=x as u32+u32::from(atlas.source.x);let y=y as u32+u32::from(atlas.source.y);
    let mut uv=[[x,y],[x+set.width,y],[x+set.width,y+set.height],[x,y+set.height]];
    if flags&1!=0{uv.swap(0,1);uv.swap(3,2);}
    if flags&2!=0{uv.swap(0,3);uv.swap(1,2);}
    if flags&4!=0{uv.rotate_right(1);}
    let x=offset[0]+col as f32*set.width as f32;let y=offset[1]+row as f32*set.height as f32;
    let right=x+set.width as f32;let bottom=y+set.height as f32;
    if ![x,y,right,bottom].iter().all(|v|v.is_finite())||right<=x||bottom<=y{return None}
    Some(TileQuad{page,uv,xy:[[x,y],[right,y],[right,bottom],[x,bottom]]})
}
#[derive(Default,Debug)]
pub struct Audit{pub sets:usize,pub sets_with_atlas:usize,pub animated_sets:usize,pub layers:usize,pub visible_layers:usize,pub cells:u64,pub zero_words:u64,pub sentinel_words:u64,pub nonzero_words:u64,pub visible_nonzero_words:u64,pub raw_high_bits:BTreeMap<u32,u64>,pub missing_tileset_layers:usize,pub max_cells:usize,pub visible_quads:u64,pub visible_quad_rejected:u64,pub rotated_quads:u64,pub tile_id_nonidentity:usize}
pub fn audit(form:&Form,r:&mut(impl Read+Seek))->io::Result<Audit>{
    let atlas=resources::atlas(form,r)?;let sets=read_sets(form,r,&atlas)?;
    let layers=room_layers::read(form,r)?;
    let mut a=Audit{sets:sets.len(),sets_with_atlas:sets.iter().filter(|s|s.atlas.is_some()).count(),animated_sets:sets.iter().filter(|s|s.frames>1).count(),..Default::default()};
    a.tile_id_nonidentity=sets.iter().filter(|s|s.frames==1&&s.tile_ids.iter().enumerate().any(|(i,&id)|id!=i as u32)).count();
    for (ri,room) in layers.rooms.iter().enumerate(){for (li,l) in room.iter().enumerate(){
        let Some((p,e))=l.tile_data else{continue};
        let g=read_grid(r,p,e,sets.len()).map_err(|e|invalid(&format!("room {ri} tile layer {li}: {e}")))?;
        a.layers+=1;a.visible_layers+=usize::from(l.visible);a.cells+=g.words.len() as u64;a.max_cells=a.max_cells.max(g.words.len());
        a.missing_tileset_layers+=usize::from(g.tileset.is_none());
        for (i,w) in g.words.into_iter().enumerate(){match w{0=>a.zero_words+=1,u32::MAX=>a.sentinel_words+=1,_=>{a.nonzero_words+=1;a.visible_nonzero_words+=u64::from(l.visible);*a.raw_high_bits.entry(w>>28).or_default()+=1;if l.visible{let q=g.tileset.and_then(|id|{let set=&sets[id];quad(set,atlas.get(set.atlas?)?,w,(i%g.width as usize)as u32,(i/g.width as usize)as u32,l.offset)});if q.is_some(){a.visible_quads+=1;a.rotated_quads+=u64::from(w>>28&4!=0);}else{a.visible_quad_rejected+=1;}}}}}
    }}
    if a.cells!=a.zero_words+a.sentinel_words+a.nonzero_words{return Err(invalid("tile grid accounting"))}
    if a.visible_nonzero_words!=a.visible_quads+a.visible_quad_rejected{return Err(invalid("tile quad accounting"))}
    Ok(a)
}
#[cfg(test)]mod tests{
    use super::*;use std::io::Cursor;
    fn header(w:u32,h:u32)->Vec<u8>{[0,w,h].iter().flat_map(|v|v.to_le_bytes()).collect()}
    fn set_fixture(separated:bool,padding:usize)->Vec<u8>{
        let mut fields=vec![100u32,0,0,0,0,1,16,16];
        if separated{fields.extend([0,0]);}
        fields.extend([0,0,1,1,1,0,66666,0,0]);
        let mut b:Vec<u8>=fields.iter().flat_map(|v|v.to_le_bytes()).collect();
        b.resize(b.len()+padding,0);b
    }
    #[test]fn final_set_alignment(){
        let names=BTreeSet::from([100]);let atlas=BTreeMap::new();
        for separated in [false,true]{
            let b=set_fixture(separated,8);let e=b.len() as u64;
            assert!(parse_set(&mut Cursor::new(b.clone()),0,e,&atlas,&names,separated,true).is_ok());
            assert!(parse_set(&mut Cursor::new(b.clone()),0,e,&atlas,&names,separated,false).is_err());
            let mut corrupt=b;*corrupt.last_mut().unwrap()=1;
            assert!(parse_set(&mut Cursor::new(corrupt),0,e,&atlas,&names,separated,true).is_err());
        }
    }
    #[test]fn intermediate_set_alignment(){
        let names=BTreeSet::from([100]);let atlas=BTreeMap::new();
        for separated in [false,true]{
            let b=set_fixture(separated,4);let e=b.len() as u64;
            assert_eq!(e%8,0);
            assert!(parse_set(&mut Cursor::new(b.clone()),0,e,&atlas,&names,separated,false).is_ok());
            let mut corrupt=b;*corrupt.last_mut().unwrap()=1;
            assert!(parse_set(&mut Cursor::new(corrupt),0,e,&atlas,&names,separated,false).is_err());
            let b=set_fixture(separated,12);let e=b.len() as u64;
            assert!(parse_set(&mut Cursor::new(b),0,e,&atlas,&names,separated,false).is_err());
        }
    }
    #[test]fn tile_quad_uv_and_rotation(){
        use crate::resources::Rect;
        let s=Tileset{atlas:Some(0),width:16,height:16,separation:[0,0],border:[2,2],columns:4,frames:1,count:16,tile_ids:(0..16).collect()};
        let a=AtlasItem{address:0,source:Rect{x:100,y:200,width:80,height:80},target:Rect{x:0,y:0,width:80,height:80},bounding_width:80,bounding_height:80,texture_page:Some(3)};
        let q=quad(&s,&a,1,2,3,[1.,2.]).unwrap();
        assert_eq!(q.uv,[[122,202],[138,202],[138,218],[122,218]]);
        assert_eq!(q.xy,[[33.,50.],[49.,50.],[49.,66.],[33.,66.]]);
        let rot=quad(&s,&a,0x40000001,2,3,[1.,2.]).unwrap();
        assert_eq!(rot.uv,[[122,218],[122,202],[138,202],[138,218]]);
        assert!(quad(&s,&a,0,0,0,[0.,0.]).is_none());
        assert!(quad(&s,&a,16,0,0,[0.,0.]).is_none());
    }
    #[test]fn repeat_grid(){let mut b=header(2,2);b.push(0x83);b.extend(7u32.to_le_bytes());let e=b.len() as u64;let g=read_grid(&mut Cursor::new(b),0,e,1).unwrap();assert_eq!(g.words,vec![7;4]);}
    #[test]fn literal_grid_and_sentinel(){let mut b=header(2,1);b.push(2);b.extend(7u32.to_le_bytes());b.extend(0x20000003u32.to_le_bytes());b.push(0x81);b.extend(u32::MAX.to_le_bytes());let e=b.len() as u64;assert_eq!(read_grid(&mut Cursor::new(b),0,e,1).unwrap().words,vec![7,0x20000003]);}
    #[test]fn overflow_rejected(){let mut b=header(2,2);b.push(0x84);b.extend(7u32.to_le_bytes());let e=b.len() as u64;assert!(read_grid(&mut Cursor::new(b),0,e,1).is_err());}
    #[test]fn zero_run_rejected(){let mut b=header(2,2);b.push(0);let e=b.len() as u64;assert!(read_grid(&mut Cursor::new(b),0,e,1).is_err());}
}
