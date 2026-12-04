//! Read-only ROOM metadata and placed instances for modern GMS2.
//! Fixed prefix through the instance/tile list pointers is version-independent
//! within the supported format. Layers and creation-order extensions are not
//! interpreted here. No original assets or code are emitted.
use crate::{Form,invalid,u32le,resources::record_offsets};
use std::{collections::{BTreeMap,BTreeSet},io::{self,Read,Seek,SeekFrom}};
#[derive(Clone,Debug)]pub struct Instance{
    pub id:u32,pub object:Option<usize>,pub x:i32,pub y:i32,
    pub creation_code:Option<usize>,pub precreate_code:Option<usize>,
    pub scale_x:f32,pub scale_y:f32,pub image_speed:f32,pub image_index:i32,
    pub color:u32,pub rotation:f32,
}
#[derive(Clone,Debug)]pub struct Room{
    pub width:u32,pub height:u32,pub speed:u32,pub persistent:bool,
    pub creation_code:Option<usize>,pub instances:Vec<Instance>,
}
fn word(r:&mut(impl Read+Seek),p:u64,end:u64)->io::Result<u32>{
    if p.checked_add(4).is_none_or(|x|x>end){return Err(invalid("ROOM read outside record"))}
    r.seek(SeekFrom::Start(p))?;u32le(r)
}
fn optional(id:i32,count:usize)->io::Result<Option<usize>>{
    if id==-1{return Ok(None)}
    if id<0||id as usize>=count{return Err(invalid("ROOM resource index out of range"))}
    Ok(Some(id as usize))
}
fn parse(r:&mut(impl Read+Seek),p:u64,end:u64,objects:usize,codes:usize,modern:bool)->io::Result<Room>{
    let width=word(r,p+8,end)?;let height=word(r,p+12,end)?;let speed=word(r,p+16,end)?;
    let persistent=word(r,p+20,end)?;
    if width==0||height==0||width>1_000_000||height>1_000_000||persistent>1{return Err(invalid("ROOM invalid dimensions or flags"))}
    let creation_code=optional(word(r,p+32,end)? as i32,codes)?;
    let list=u64::from(word(r,p+48,end)?);let tiles=u64::from(word(r,p+52,end)?);
    if list<p+56||tiles<=list||tiles>end{return Err(invalid("ROOM invalid instance list bounds"))}
    let n=word(r,list,tiles)?;
    if n>1_000_000{return Err(invalid("ROOM instance count exceeds limit"))}
    let first=list+4+4*u64::from(n);
    if first>tiles{return Err(invalid("ROOM instance pointer table outside list"))}
    let size=if modern{48}else{40};
    let mut offsets=Vec::with_capacity(n as usize);
    for i in 0..n{
        let q=u64::from(word(r,list+4+4*u64::from(i),tiles)?);
        if q<first||q.checked_add(size).is_none_or(|x|x>tiles){return Err(invalid("ROOM instance pointer outside list"))}
        offsets.push(q);
    }
    // The serialized instance records are contiguous, with no trailing fields
    // between the final instance and the next pointer-list header.
    let mut sorted=offsets.clone();sorted.sort_unstable();
    for (i,&q) in sorted.iter().enumerate(){
        if q!=first+size*i as u64{return Err(invalid("ROOM instance layout mismatch"))}
    }
    if first+size*u64::from(n)!=tiles{return Err(invalid("ROOM instance list extent mismatch"))}
    let mut instances=Vec::with_capacity(n as usize);
    for q in offsets{
        let e=q+size;
        let x=word(r,q,e)? as i32;let y=word(r,q+4,e)? as i32;
        let object=optional(word(r,q+8,e)? as i32,objects)?;
        let id=word(r,q+12,e)?;
        let creation_code=optional(word(r,q+16,e)? as i32,codes)?;
        let scale_x=f32::from_bits(word(r,q+20,e)?);let scale_y=f32::from_bits(word(r,q+24,e)?);
        let (image_speed,image_index,tail)=if modern{(f32::from_bits(word(r,q+28,e)?),word(r,q+32,e)? as i32,q+36)}else{(1.0,0,q+28)};
        let color=word(r,tail,e)?;let rotation=f32::from_bits(word(r,tail+4,e)?);
        let precreate_code=optional(word(r,tail+8,e)? as i32,codes)?;
        if ![scale_x,scale_y,image_speed,rotation].iter().all(|x|x.is_finite()){return Err(invalid("ROOM nonfinite instance transform"))}
        instances.push(Instance{id,object,x,y,creation_code,precreate_code,scale_x,scale_y,image_speed,image_index,color,rotation});
    }
    Ok(Room{width,height,speed,persistent:persistent!=0,creation_code,instances})
}
pub fn read(form:&Form,r:&mut(impl Read+Seek))->io::Result<Vec<Room>>{
    let offsets=record_offsets(form,r,b"ROOM",56)?;
    let end=form.chunk(b"ROOM").unwrap().offset+u64::from(form.chunk(b"ROOM").unwrap().len);
    let objects=form.pointer_count(r,b"OBJT")?.ok_or_else(||invalid("OBJT missing"))? as usize;
    let codes=form.pointer_count(r,b"CODE")?.ok_or_else(||invalid("CODE missing"))? as usize;
    let names:BTreeSet<_>=record_offsets(form,r,b"STRG",4)?.into_iter().map(|p|p+4).collect();
    let sorted:BTreeSet<_>=offsets.iter().copied().collect();
    if sorted.len()!=offsets.len(){return Err(invalid("ROOM duplicate room pointer"))}
    let mut result=Vec::with_capacity(offsets.len());
    for (i,p) in offsets.into_iter().enumerate(){
        let e=sorted.range((std::ops::Bound::Excluded(p),std::ops::Bound::Unbounded)).next().copied().unwrap_or(end);
        if !names.contains(&u64::from(word(r,p,e)?)){return Err(invalid("ROOM unknown name pointer"))}
        // Require modern 48-byte record layout for this project. Explicitly
        // reject older/noncontiguous layouts rather than guessing transforms.
        result.push(parse(r,p,e,objects,codes,true).map_err(|err|invalid(&format!("ROOM record {i}: {err}")))?);
    }
    Ok(result)
}
/// Identity validation is separate from metadata decoding. Preserve duplicate
/// and zero IDs verbatim for inspection, but never admit ambiguous instances
/// into a live registry. Uniqueness is scoped to a room.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Admission{Ready,ZeroId,DuplicateId,MissingObject}
pub fn admissions(room:&Room)->Vec<Admission>{
    let mut counts=BTreeMap::<u32,usize>::new();
    for i in &room.instances{*counts.entry(i.id).or_default()+=1;}
    room.instances.iter().map(|i|{
        if i.id==0{Admission::ZeroId}
        else if counts[&i.id]!=1{Admission::DuplicateId}
        else if i.object.is_none(){Admission::MissingObject}
        else{Admission::Ready}
    }).collect()
}
#[derive(Default,Debug)]pub struct Audit{
    pub rooms:usize,pub nonempty:usize,pub instances:usize,pub placed_objects:usize,pub missing_objects:usize,
    pub room_creation:usize,pub instance_creation:usize,pub instance_precreation:usize,pub max_instances:usize,
    pub ready_instances:usize,pub zero_ids:usize,pub duplicate_records:usize,pub missing_object_only:usize,pub affected_rooms:usize,
}
pub fn audit(form:&Form,r:&mut(impl Read+Seek))->io::Result<Audit>{
    let rooms=read(form,r)?;let mut a=Audit{rooms:rooms.len(),..Default::default()};let mut used=BTreeSet::new();
    for room in rooms{
        a.room_creation+=usize::from(room.creation_code.is_some());
        a.nonempty+=usize::from(!room.instances.is_empty());a.instances+=room.instances.len();
        a.max_instances=a.max_instances.max(room.instances.len());
        let eligibility=admissions(&room);
        a.affected_rooms+=usize::from(eligibility.iter().any(|x|*x!=Admission::Ready));
        for status in eligibility{
            match status{
                Admission::Ready=>a.ready_instances+=1,
                Admission::ZeroId=>a.zero_ids+=1,
                Admission::DuplicateId=>a.duplicate_records+=1,
                Admission::MissingObject=>a.missing_object_only+=1,
            }
        }
        for i in room.instances{
            if let Some(o)=i.object{used.insert(o);}else{a.missing_objects+=1;}
            a.instance_creation+=usize::from(i.creation_code.is_some());a.instance_precreation+=usize::from(i.precreate_code.is_some());
        }
    }
    a.placed_objects=used.len();Ok(a)
}
#[cfg(test)]mod tests{
    use super::*;use std::io::Cursor;
    fn fixture()->Vec<u8>{
        let mut b=vec![0;160];let mut w=|p:usize,v:u32|b[p..p+4].copy_from_slice(&v.to_le_bytes());
        w(8,640);w(12,480);w(16,60);w(32,u32::MAX);w(48,100);w(52,156);
        w(100,1);w(104,108);w(108,(-12i32)as u32);w(112,32);w(116,1);w(120,100001);w(124,2);
        w(128,1.0f32.to_bits());w(132,(-1.0f32).to_bits());w(136,0.5f32.to_bits());w(140,3);w(144,u32::MAX);w(148,90.0f32.to_bits());w(152,u32::MAX);
        b
    }
    #[test]fn parses_placed_instance(){let mut r=Cursor::new(fixture());let room=parse(&mut r,0,160,2,3,true).unwrap();let i=&room.instances[0];assert_eq!((i.id,i.object,i.x,i.y,i.creation_code),(100001,Some(1),-12,32,Some(2)));assert_eq!(i.rotation,90.0);assert_eq!(i.scale_y,-1.0);assert_eq!(i.precreate_code,None);}
    #[test]fn zero_id_is_preserved_but_not_admitted(){
        let mut b=fixture();b[120..124].copy_from_slice(&0u32.to_le_bytes());
        let room=parse(&mut Cursor::new(b),0,160,2,3,true).unwrap();
        assert_eq!(room.instances[0].id,0);assert_eq!(admissions(&room),vec![Admission::ZeroId]);
    }
    #[test]fn duplicate_id_quarantines_every_copy(){
        let mut room=parse(&mut Cursor::new(fixture()),0,160,2,3,true).unwrap();
        let original=room.instances[0].clone();
        room.instances.push(original.clone());
        let mut unique=original.clone();unique.id+=1;room.instances.push(unique);
        let mut missing=original;missing.id+=2;missing.object=None;room.instances.push(missing);
        assert_eq!(admissions(&room),vec![Admission::DuplicateId,Admission::DuplicateId,Admission::Ready,Admission::MissingObject]);
    }
    #[test]fn rejects_wrong_object(){let mut r=Cursor::new(fixture());assert!(parse(&mut r,0,160,1,3,true).is_err());}
    #[test]fn rejects_wrong_extent(){let mut b=fixture();b[52..56].copy_from_slice(&152u32.to_le_bytes());assert!(parse(&mut Cursor::new(b),0,160,2,3,true).is_err());}
}


/// BC17 GEN8 stores the room sequence inline after the debugger port.
pub fn startup_index(form: &Form, reader: &mut (impl Read + Seek), room_count: usize) -> io::Result<usize> {
    if form.bytecode != 17 {
        return Err(invalid("unsupported GEN8 room-order format"));
    }
    let header = form.chunk(b"GEN8").ok_or_else(|| invalid("missing GEN8"))?;
    let end = header.offset + u64::from(header.len);
    let table = header.offset + 128;
    let count = word(reader, table, end)? as usize;
    if count == 0 || (count as u64) * 4 > end - table - 4 {
        return Err(invalid(&format!("invalid GEN8 room-order length {count} in {} bytes", header.len)));
    }
    // The startup lookup consumes only the first entry. A sequence can
    // repeat resources and is independent of the ROOM resource table size.
    let first = u32le(reader)? as usize;
    if first >= room_count {
        return Err(invalid(&format!("GEN8 startup index {first} exceeds ROOM count {room_count}")));
    }
    Ok(first)
}

#[cfg(test)]
mod startup_tests {
    use super::*;
    use std::io::Cursor;

    fn startup(order: &[u32], count: u32) -> io::Result<usize> {
        let mut bytes = vec![0; 128];
        bytes.extend(count.to_le_bytes());
        for room in order { bytes.extend(room.to_le_bytes()); }
        let header = crate::Chunk { tag: *b"GEN8", offset: 0, len: bytes.len() as u32 };
        startup_index(&Form { bytecode: 17, chunks: vec![header] }, &mut Cursor::new(bytes), 3)
    }

    #[test]
    fn honors_room_order_and_checks_bounds() {
        assert_eq!(startup(&[2, 0, 1], 3).unwrap(), 2);
        assert!(startup(&[1], 2).is_err());
        assert_eq!(startup(&[2, 1, 2, 0], 4).unwrap(), 2);
        assert!(startup(&[3], 1).is_err());
        assert!(startup(&[], 0).is_err());
    }
}
