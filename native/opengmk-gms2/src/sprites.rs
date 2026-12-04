//! Bounded sprite frame metadata for GMS2, based on the public
//! UndertaleSprite.Unserialize layout in UndertaleModTool. No image decoding.
//! SWF, Spine and Vector are explicitly excluded from normal sprite drawing.
use crate::{Form,invalid,u32le,resources::{self,AtlasItem}};
use std::{collections::{BTreeMap,BTreeSet},io::{self,Read,Seek,SeekFrom}};
#[derive(Debug)]
pub struct Sprite{
    pub width:u32,pub height:u32,pub origin_x:i32,pub origin_y:i32,
    pub kind:u32,pub special_version:Option<u32>,
    pub playback:Option<(f32,u32)>,pub frames:Vec<Option<usize>>,
}
fn word(r:&mut(impl Read+Seek),p:u64,end:u64)->io::Result<u32>{
    if p.checked_add(4).is_none_or(|v|v>end){return Err(invalid("SPRT word outside record"))}
    r.seek(SeekFrom::Start(p))?;u32le(r)
}
fn parse(r:&mut(impl Read+Seek),p:u64,end:u64,atlas:&BTreeMap<u64,usize>)->io::Result<Sprite>{
    let width=word(r,p+4,end)?;let height=word(r,p+8,end)?;
    if width>1_000_000||height>1_000_000{return Err(invalid("SPRT dimension limit"))}
    let origin_x=word(r,p+48,end)? as i32;let origin_y=word(r,p+52,end)? as i32;
    let marker=word(r,p+56,end)?;
    let (kind,special_version,playback,list)=if marker==u32::MAX{
        let version=word(r,p+60,end)?;let kind=word(r,p+64,end)?;
        if !(1..=3).contains(&version)||kind>3{return Err(invalid("SPRT unsupported special header"))}
        let speed=f32::from_bits(word(r,p+68,end)?);let mode=word(r,p+72,end)?;
        if !speed.is_finite()||mode>1{return Err(invalid("SPRT playback metadata"))}
        let list=p+76+if version>=2{4}else{0}+if version>=3{4}else{0};
        if list>end{return Err(invalid("SPRT truncated special header"))}
        (kind,Some(version),Some((speed,mode)),list)
    }else{(0,None,None,p+56)};
    let mut frames=Vec::new();
    if kind==0{
        let n=word(r,list,end)?;
        if n>1_000_000||list+4+4*u64::from(n)>end{return Err(invalid("SPRT frame list extent"))}
        frames.reserve(n as usize);
        for i in 0..n{
            let ptr=u64::from(word(r,list+4+4*u64::from(i),end)?);
            frames.push(if ptr==0{None}else{Some(*atlas.get(&ptr).ok_or_else(||invalid("SPRT frame points outside TPAG"))?)});
        }
        // Require mask-count field; mask payload/sequence/nine-slice data are
        // deliberately not interpreted by this normal-frame metadata reader.
        word(r,list+4+4*u64::from(n),end)?;
    }
    Ok(Sprite{width,height,origin_x,origin_y,kind,special_version,playback,frames})
}
pub fn read(form:&Form,r:&mut(impl Read+Seek),items:&[AtlasItem])->io::Result<Vec<Sprite>>{
    let atlas:BTreeMap<_,_>=items.iter().enumerate().map(|(i,a)|(a.address,i)).collect();
    if atlas.len()!=items.len(){return Err(invalid("duplicate TPAG address"))}
    let offsets=resources::record_offsets(form,r,b"SPRT",60)?;
    let names:BTreeSet<_>=resources::record_offsets(form,r,b"STRG",4)?.into_iter().map(|p|p+4).collect();
    let sorted:BTreeSet<_>=offsets.iter().copied().collect();
    if sorted.len()!=offsets.len(){return Err(invalid("duplicate SPRT address"))}
    let chunk=form.chunk(b"SPRT").unwrap();let end=chunk.offset+u64::from(chunk.len);
    let mut out=Vec::with_capacity(offsets.len());
    for (index,p) in offsets.into_iter().enumerate(){
        let bound=sorted.range((std::ops::Bound::Excluded(p),std::ops::Bound::Unbounded)).next().copied().unwrap_or(end);
        if !names.contains(&u64::from(word(r,p,bound)?)){return Err(invalid("SPRT unknown name pointer"))}
        out.push(parse(r,p,bound,&atlas).map_err(|e|invalid(&format!("SPRT record {index}: {e}")))?);
    }Ok(out)
}
#[derive(Debug,Default)]
pub struct Audit{
    pub sprites:usize,pub normal:usize,pub special_non_normal:usize,pub frames:usize,pub null_frames:usize,
    pub placed_visible_with_sprite:usize,pub exact_frame:usize,pub missing_frame:usize,pub unsupported_kind:usize,pub invalid_frame_index:usize,pub no_texture_page:usize,
    pub exact_frame_without_explicit_draw:usize,
}
pub fn audit(form:&Form,r:&mut(impl Read+Seek))->io::Result<Audit>{
    let atlas=resources::atlas(form,r)?;let sprites=read(form,r,&atlas)?;
    let objects=crate::objects::read(form,r)?.records;let rooms=crate::rooms::read(form,r)?;
    let mut a=Audit{sprites:sprites.len(),..Default::default()};
    for s in &sprites{
        if s.kind==0{a.normal+=1}else{a.special_non_normal+=1}
        a.frames+=s.frames.len();a.null_frames+=s.frames.iter().filter(|f|f.is_none()).count();
    }
    for room in &rooms{
        for (i,status) in room.instances.iter().zip(crate::rooms::admissions(room)){
            if status!=crate::rooms::Admission::Ready{continue}
            let object=i.object.ok_or_else(||invalid("admitted object missing"))?;
            let o=&objects[object];
            if !o.visible{continue}
            let Some(sprite)=o.sprite else{continue};
            a.placed_visible_with_sprite+=1;
            let s=&sprites[sprite];
            if s.kind!=0{a.unsupported_kind+=1;continue}
            if s.frames.is_empty(){a.missing_frame+=1;continue}
            // Use only the serialized exact integer frame, no guessed wrapping,
            // clamping, animation or changes performed by Create events.
            let Some(frame)=usize::try_from(i.image_index).ok().and_then(|n|s.frames.get(n)) else{a.invalid_frame_index+=1;continue};
            let Some(index)=*frame else{a.missing_frame+=1;continue};
            let tile=&atlas[index];
            if tile.texture_page.is_none()||tile.source.width==0||tile.source.height==0{a.no_texture_page+=1;continue}
            a.exact_frame+=1;
            if !o.events.get(&(8,0)).is_some_and(|v|!v.is_empty())&&crate::objects::inherited(&objects,object,(8,0)).is_none(){a.exact_frame_without_explicit_draw+=1;}
        }
    }
    if a.exact_frame+a.missing_frame+a.unsupported_kind+a.invalid_frame_index+a.no_texture_page!=a.placed_visible_with_sprite{return Err(invalid("SPRT placement coverage mismatch"))}
    Ok(a)
}
#[cfg(test)]mod tests{
    use super::*;use std::io::Cursor;
    fn fixture(special:bool,kind:u32,ptr:u32)->Vec<u8>{
        let mut b=vec![0;100];let mut w=|p:usize,v:u32|b[p..p+4].copy_from_slice(&v.to_le_bytes());
        w(4,32);w(8,64);w(48,(-8i32)as u32);w(52,40);
        let list=if special{w(56,u32::MAX);w(60,3);w(64,kind);w(68,30.0f32.to_bits());w(72,0);84}else{56};
        w(list,1);w(list+4,ptr);w(list+8,0);b
    }
    #[test]fn normal_frame(){let a=BTreeMap::from([(512,7)]);let s=parse(&mut Cursor::new(fixture(false,0,512)),0,100,&a).unwrap();assert_eq!((s.width,s.height,s.origin_x,s.origin_y),(32,64,-8,40));assert_eq!(s.frames,vec![Some(7)]);}
    #[test]fn special_normal(){let a=BTreeMap::from([(512,7)]);let s=parse(&mut Cursor::new(fixture(true,0,512)),0,100,&a).unwrap();assert_eq!(s.special_version,Some(3));assert_eq!(s.playback,Some((30.0,0)));assert_eq!(s.frames,vec![Some(7)]);}
    #[test]fn nonnormal_excluded(){let s=parse(&mut Cursor::new(fixture(true,2,999)),0,100,&BTreeMap::new()).unwrap();assert_eq!(s.kind,2);assert!(s.frames.is_empty());}
    #[test]fn unknown_frame(){assert!(parse(&mut Cursor::new(fixture(false,0,999)),0,100,&BTreeMap::new()).is_err());}
    #[test]fn null_frame(){let s=parse(&mut Cursor::new(fixture(false,0,0)),0,100,&BTreeMap::new()).unwrap();assert_eq!(s.frames,vec![None]);}
    #[test]fn truncated_special(){assert!(parse(&mut Cursor::new(fixture(true,0,0)),0,86,&BTreeMap::new()).is_err());}
}
