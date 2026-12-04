//! Read-only GMS2 room layer metadata. Layout from public UndertaleRoom
//! serialization in UndertaleModTool. No tiles, effects or background drawing.
use crate::{Form,invalid,u32le,resources,rooms};
use std::{collections::{BTreeMap,BTreeSet},io::{self,Read,Seek,SeekFrom}};
#[derive(Debug)]
pub struct Layer{pub id:u32,pub kind:u32,pub depth:i32,pub visible:bool,pub offset:[f32;2],pub instance_ids:Vec<u32>,pub tile_data:Option<(u64,u64)>}
fn word(r:&mut(impl Read+Seek),p:u64,end:u64)->io::Result<u32>{
    if p.checked_add(4).is_none_or(|e|e>end){return Err(invalid("layer word outside record"))}
    r.seek(SeekFrom::Start(p))?;u32le(r)
}
fn parse_layer(r:&mut(impl Read+Seek),p:u64,end:u64,names:&BTreeSet<u64>,effects:bool)->io::Result<Layer>{
    if !names.contains(&u64::from(word(r,p,end)?)){return Err(invalid("layer name pointer"))}
    let id=word(r,p+4,end)?;let kind=word(r,p+8,end)?;let depth=word(r,p+12,end)? as i32;
    if !matches!(kind,0|1|2|3|4|6|7){return Err(invalid("unknown layer kind"))}
    let mut values=[0.0;4];for (i,v) in values.iter_mut().enumerate(){*v=f32::from_bits(word(r,p+16+4*i as u64,end)?);}
    let visible=word(r,p+32,end)?;
    if visible>1||values.iter().any(|v|!v.is_finite()){return Err(invalid("invalid layer visibility or transform"))}
    let mut data=p+36;
    if effects{
        if word(r,data,end)?>1{return Err(invalid("invalid layer effect flag"))}
        let ty=u64::from(word(r,data+4,end)?);
        if ty!=0&&!names.contains(&ty){return Err(invalid("layer effect type pointer"))}
        let count=word(r,data+8,end)?;
        if count>100000||data+12+12*u64::from(count)>end{return Err(invalid("effect property list extent"))}
        data+=12;
        for i in 0..count{
            let q=data+12*u64::from(i);
            if word(r,q,end)?>2{return Err(invalid("unknown effect property kind"))}
            for off in [4,8]{let v=u64::from(word(r,q+off,end)?);if v!=0&&!names.contains(&v){return Err(invalid("effect property string pointer"))}}
        }
        data+=12*u64::from(count);
    }
    let mut instance_ids=Vec::new();
    if kind==2{
        let count=word(r,data,end)?;
        let finish=data+4+4*u64::from(count);
        if count>1000000||finish>end||end-finish>3{return Err(invalid("instance layer extent"))}
        instance_ids.reserve(count as usize);
        for i in 0..count{instance_ids.push(word(r,data+4+4*u64::from(i),end)?);}
    }
    Ok(Layer{id,kind,depth,visible:visible!=0,offset:[values[0],values[1]],instance_ids,tile_data:if kind==4{Some((data,end))}else{None}})
}
fn layout(form:&Form,r:&mut(impl Read+Seek),offsets:&[u64],names:&BTreeSet<u64>,creation_order:bool,effects:bool)->io::Result<Vec<Vec<Layer>>>{
    let chunk=form.chunk(b"ROOM").ok_or_else(||invalid("ROOM missing"))?;
    let end=chunk.offset+u64::from(chunk.len);
    let sorted:BTreeSet<_>=offsets.iter().copied().collect();
    let sequences=form.chunk(b"SEQN").is_some();
    let mut all=Vec::with_capacity(offsets.len());
    for (index,&p) in offsets.iter().enumerate(){
        let e=sorted.range((std::ops::Bound::Excluded(p),std::ops::Bound::Unbounded)).next().copied().unwrap_or(end);
        let pos=p+88+if creation_order{4}else{0};
        let start=u64::from(word(r,pos,e)?);
        let background=u64::from(word(r,p+40,e)?);
        let tiles=u64::from(word(r,p+52,e)?);
        let header_end=pos+4+if sequences{4}else{0};
        let finish=if sequences{u64::from(word(r,pos+4,e)?)}else{e};
        if background<header_end||background-header_end>3||start<=tiles||finish<=start||finish>e{return Err(invalid(&format!("room {index}: layer list header")))}
        let count=word(r,start,finish)?;
        let first=start+4+4*u64::from(count);
        if count>100000||first>finish{return Err(invalid("layer list extent"))}
        let mut pointers=Vec::with_capacity(count as usize);
        for i in 0..count{
            let q=u64::from(word(r,start+4+4*u64::from(i),finish)?);
            if q<first||q>=finish||pointers.last().is_some_and(|v|*v>=q){return Err(invalid("layer pointer order or extent"))}
            pointers.push(q);
        }
        let mut layers=Vec::with_capacity(pointers.len());
        for (i,&q) in pointers.iter().enumerate(){
            let bound=pointers.get(i+1).copied().unwrap_or(finish);
            layers.push(parse_layer(r,q,bound,names,effects).map_err(|e|invalid(&format!("room {index} layer {i}: {e}")))?);
        }
        all.push(layers);
    }
    Ok(all)
}
#[derive(Default,Debug)]
pub struct Audit{pub rooms:usize,pub layers:usize,pub visible_layers:usize,pub kinds:BTreeMap<u32,usize>,pub creation_order_header:bool,pub effect_header:bool,pub instance_refs:usize,pub resolved_unique:usize,pub missing_refs:usize,pub ambiguous_refs:usize,pub multi_layer_refs:usize,pub admitted_unassigned:usize}
#[derive(Debug)]
pub struct RoomLayers{pub creation_order_header:bool,pub effect_header:bool,pub rooms:Vec<Vec<Layer>>}
pub fn read(form:&Form,r:&mut(impl Read+Seek))->io::Result<RoomLayers>{
    let offsets=resources::record_offsets(form,r,b"ROOM",92)?;
    let names=resources::record_offsets(form,r,b"STRG",4)?.into_iter().map(|p|p+4).collect();
    let mut accepted=Vec::new();let mut errors=Vec::new();
    for order in [false,true]{for effects in [false,true]{
        match layout(form,r,&offsets,&names,order,effects){
            Ok(l)=>accepted.push((order,effects,l)),
            Err(e)=>errors.push(format!("order={order} effects={effects}: {e}")),
        }
    }}
    if accepted.len()!=1{return Err(invalid(&format!("layer layout candidates={} rejected={errors:?}",accepted.len())))}
    let (order,effects,layers)=accepted.pop().unwrap();
    Ok(RoomLayers{creation_order_header:order,effect_header:effects,rooms:layers})
}
pub fn audit(form:&Form,r:&mut(impl Read+Seek))->io::Result<Audit>{
    let layers=read(form,r)?;
    let rooms=rooms::read(form,r)?;
    if layers.rooms.len()!=rooms.len(){return Err(invalid("layer room count mismatch"))}
    let mut a=Audit{rooms:rooms.len(),creation_order_header:layers.creation_order_header,effect_header:layers.effect_header,..Default::default()};
    for (room,layers) in rooms.iter().zip(layers.rooms){
        let mut counts=BTreeMap::<u32,usize>::new();let mut assignments=BTreeMap::<u32,usize>::new();
        for i in &room.instances{*counts.entry(i.id).or_default()+=1;}
        for l in layers{
            a.layers+=1;a.visible_layers+=usize::from(l.visible);*a.kinds.entry(l.kind).or_default()+=1;
            for id in l.instance_ids{
                a.instance_refs+=1;
                match counts.get(&id).copied(){
                    None=>a.missing_refs+=1,
                    Some(1) if id!=0=>{a.resolved_unique+=1;*assignments.entry(id).or_default()+=1;},
                    _=>a.ambiguous_refs+=1,
                }
            }
        }
        a.multi_layer_refs+=assignments.values().map(|n|n.saturating_sub(1)).sum::<usize>();
        for (i,status) in room.instances.iter().zip(rooms::admissions(room)){
            if status==rooms::Admission::Ready&&!assignments.contains_key(&i.id){a.admitted_unassigned+=1;}
        }
    }
    Ok(a)
}
#[cfg(test)]mod tests{
    use super::*;use std::io::Cursor;
    fn fixture()->Vec<u8>{
        let mut b=vec![0;60];let mut w=|p:usize,v:u32|b[p..p+4].copy_from_slice(&v.to_le_bytes());
        w(0,123);w(4,1);w(8,2);w(12,(-5i32)as u32);w(16,2.5f32.to_bits());w(32,1);w(36,1);w(48,2);w(52,100001);w(56,100002);b
    }
    #[test]fn modern_instance_layer(){let l=parse_layer(&mut Cursor::new(fixture()),0,60,&BTreeSet::from([123]),true).unwrap();assert_eq!(l.instance_ids,vec![100001,100002]);assert_eq!(l.depth,-5);assert_eq!(l.offset,[2.5,0.]);assert!(l.visible);}
    #[test]fn wrong_extent(){assert!(parse_layer(&mut Cursor::new(fixture()),0,56,&BTreeSet::from([123]),true).is_err());}
    #[test]fn rejects_unknown_name(){assert!(parse_layer(&mut Cursor::new(fixture()),0,60,&BTreeSet::new(),true).is_err());}
}
