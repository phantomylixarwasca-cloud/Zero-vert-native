//! Bounded OBJT metadata parser for bytecode 17. Read-only; no game code is exported.
//! The two modern header layouts are validated against every record, not guessed
//! from a product name. Events preserve their original CODE table indices.
use crate::{Form,invalid,u32le,resources::record_offsets};
use std::{collections::{BTreeMap,BTreeSet},io::{self,Read,Seek,SeekFrom}};
#[derive(Clone,Debug)]pub struct Object{
    pub sprite:Option<usize>,pub mask:Option<usize>,pub parent:Option<usize>,
    pub visible:bool,pub persistent:bool,pub depth:i32,
    pub events:BTreeMap<(u32,u32),Vec<usize>>,
}
#[derive(Debug)]pub struct Objects{pub records:Vec<Object>,pub managed_field:bool}
struct Bounds{start:u64,end:u64}
impl Bounds{
    fn check(&self,p:u64,n:u64)->io::Result<()>{
        if p<self.start||p.checked_add(n).is_none_or(|e|e>self.end)||p%4!=0{return Err(invalid("OBJT nested record outside bounds"))}Ok(())
    }
    fn word(&self,r:&mut(impl Read+Seek),p:u64)->io::Result<u32>{
        self.check(p,4)?;r.seek(SeekFrom::Start(p))?;u32le(r)
    }
    fn pointers(&self,r:&mut(impl Read+Seek),p:u64,cap:u32)->io::Result<Vec<u64>>{
        let n=self.word(r,p)?;
        if n>cap{return Err(invalid("OBJT pointer list count exceeds limit"))}
        let after=p+4+u64::from(n)*4;self.check(p,4+u64::from(n)*4)?;
        let mut out=Vec::with_capacity(n as usize);let mut unique=BTreeSet::new();
        for i in 0..n{
            let q=u64::from(self.word(r,p+4+4*u64::from(i))?);
            self.check(q,4)?;
            if q<after||!unique.insert(q){return Err(invalid("OBJT nested pointer order or duplicate"))}
            out.push(q);
        }Ok(out)
    }
}
fn optional(id:i32,count:usize,parent:bool)->io::Result<Option<usize>>{
    if id==-1||parent&&id==-100{return Ok(None)}
    if id<0||id as usize>=count{return Err(invalid("OBJT resource index out of range"))}
    Ok(Some(id as usize))
}
fn parse_record(r:&mut(impl Read+Seek),b:&Bounds,managed:bool,sprites:usize,objects:usize,codes:usize)->io::Result<Object>{
    let p=b.start;let extra=if managed{4}else{0};
    let w=|r:&mut _,off:u64|b.word(r,p+off);
    for off in [8,12+extra,20+extra,32+extra,36+extra,72+extra,76+extra]{
        if w(r,off)?>1{return Err(invalid("OBJT invalid boolean"))}
    }
    if managed&&w(r,12)?>1{return Err(invalid("OBJT invalid managed flag"))}
    let sprite=optional(w(r,4)? as i32,sprites,false)?;
    let mask=optional(w(r,28+extra)? as i32,sprites,false)?;
    let parent=optional(w(r,24+extra)? as i32,objects,true)?;
    let visible=w(r,8)?!=0;let persistent=w(r,20+extra)?!=0;let depth=w(r,16+extra)? as i32;
    let vertices=w(r,64+extra)?;
    if vertices>100_000{return Err(invalid("OBJT physics vertex limit"))}
    let ep=p+80+extra+8*u64::from(vertices);
    let groups=b.pointers(r,ep,64)?;
    if groups.len()<12||groups.len()>32{return Err(invalid("OBJT unexpected event group count"))}
    let mut events=BTreeMap::new();
    // Each nested event/action list is bounded by the next sibling's pointer.
    for (kind,&gp) in groups.iter().enumerate(){
        let ge=groups.iter().copied().filter(|x|*x>gp).min().unwrap_or(b.end);
        let gb=Bounds{start:gp,end:ge};
        let evs=gb.pointers(r,gp,100_000)?;
        for &e in &evs{
            let ee=evs.iter().copied().filter(|x|*x>e).min().unwrap_or(ge);
            let eb=Bounds{start:e,end:ee};
            let subtype=eb.word(r,e)?;
            let actions=eb.pointers(r,e+4,100_000)?;
            let mut ids=Vec::new();
            for &a in &actions{
                let ae=actions.iter().copied().filter(|x|*x>a).min().unwrap_or(ee);
                let ab=Bounds{start:a,end:ae};ab.check(a,56)?;
                let id=ab.word(r,a+32)? as i32;
                // -1 is a missing/non-code action, retained as no handler.
                if let Some(id)=optional(id,codes,false)?{ids.push(id)}
            }
            if events.insert((kind as u32,subtype),ids).is_some(){return Err(invalid("OBJT duplicate event subtype"))}
        }
    }
    Ok(Object{sprite,mask,parent,visible,persistent,depth,events})
}
fn validate_parents(records:&[Object])->io::Result<()>{
    for i in 0..records.len(){
        let mut seen=BTreeSet::new();let mut cur=Some(i);
        while let Some(n)=cur{
            if !seen.insert(n){return Err(invalid("OBJT parent cycle"))}
            cur=records.get(n).ok_or_else(||invalid("OBJT parent index"))?.parent;
        }
    }Ok(())
}
pub fn read(form:&Form,r:&mut(impl Read+Seek))->io::Result<Objects>{
    let offs=record_offsets(form,r,b"OBJT",80)?;
    let end=form.chunk(b"OBJT").unwrap().offset+u64::from(form.chunk(b"OBJT").unwrap().len);
    let sprites=form.pointer_count(r,b"SPRT")?.ok_or_else(||invalid("SPRT missing"))? as usize;
    let codes=form.pointer_count(r,b"CODE")?.ok_or_else(||invalid("CODE missing"))? as usize;
    let names:BTreeSet<_>=record_offsets(form,r,b"STRG",4)?.into_iter().map(|p|p+4).collect();
    let sorted:BTreeSet<_>=offs.iter().copied().collect();
    if sorted.len()!=offs.len(){return Err(invalid("OBJT duplicate object pointers"))}
    let parse=|r:&mut _,managed|->io::Result<Vec<Object>>{
        let mut result=Vec::with_capacity(offs.len());
        for &p in &offs{
            let b=Bounds{start:p,end:sorted.range((std::ops::Bound::Excluded(p),std::ops::Bound::Unbounded)).next().copied().unwrap_or(end)};
            if !names.contains(&u64::from(b.word(r,p)?)){return Err(invalid("OBJT unknown name pointer"))}
            result.push(parse_record(r,&b,managed,sprites,offs.len(),codes)?);
        }
        validate_parents(&result)?;Ok(result)
    };
    match (parse(r,false),parse(r,true)){
        (Ok(records),Err(_))=>Ok(Objects{records,managed_field:false}),
        (Err(_),Ok(records))=>Ok(Objects{records,managed_field:true}),
        (Ok(_),Ok(_))=>Err(invalid("OBJT layout ambiguous")),
        (Err(_),Err(_))=>Err(invalid("OBJT neither supported header layout validated")),
    }
}
/// Resolve an inherited event starting strictly at the parent's definition.
/// This only selects CODE metadata; invocation needs an instance/event context.
pub fn inherited(objects:&[Object],object:usize,event:(u32,u32))->Option<(usize,&[usize])>{
    let mut cur=objects.get(object)?.parent;
    for _ in 0..objects.len(){
        let i=cur?;let o=objects.get(i)?;
        if let Some(ids)=o.events.get(&event){if !ids.is_empty(){return Some((i,ids))}}
        cur=o.parent;
    }None
}
#[derive(Default,Debug)]pub struct Audit{pub objects:usize,pub managed_field:bool,pub parents:usize,pub events:usize,pub code_actions:usize,pub inherited_overrides:usize,pub create:usize,pub step:usize,pub draw:usize}
pub fn audit(form:&Form,r:&mut(impl Read+Seek))->io::Result<Audit>{
    let table=read(form,r)?;let mut a=Audit{objects:table.records.len(),managed_field:table.managed_field,..Default::default()};
    for (i,o) in table.records.iter().enumerate(){
        a.parents+=usize::from(o.parent.is_some());a.events+=o.events.len();
        for (&key,ids) in &o.events{
            a.code_actions+=ids.len();
            if !ids.is_empty(){
                if inherited(&table.records,i,key).is_some(){a.inherited_overrides+=1;}
                match key.0{0=>a.create+=1,3=>a.step+=1,8=>a.draw+=1,_=>{}}
            }
        }
    }Ok(a)
}
#[cfg(test)]mod tests{
    use super::*;use std::io::Cursor;
    fn object(parent:Option<usize>,events:BTreeMap<(u32,u32),Vec<usize>>)->Object{Object{sprite:None,mask:None,parent,visible:true,persistent:false,depth:0,events}}
    #[test]fn inherited_skips_missing(){
        let o=vec![object(None,BTreeMap::from([((3,0),vec![7])])),object(Some(0),BTreeMap::new()),object(Some(1),BTreeMap::from([((3,0),vec![9])]))];
        validate_parents(&o).unwrap();assert_eq!(inherited(&o,2,(3,0)),Some((0,&[7][..])));assert_eq!(inherited(&o,2,(8,0)),None);
    }
    #[test]fn parent_cycle(){assert!(validate_parents(&[object(Some(1),BTreeMap::new()),object(Some(0),BTreeMap::new())]).is_err());}
    #[test]fn parses_object_with_code_event(){
        // A self-contained synthetic object at offset 0: 12 groups; first group
        // contains one event and a 56-byte action with CODE index 2.
        let mut data=vec![0u8;256];
        let mut put=|p:usize,v:u32|data[p..p+4].copy_from_slice(&v.to_le_bytes());
        put(4,u32::MAX);put(8,1);put(24,(-100i32)as u32);put(28,u32::MAX);
        put(80,12);
        put(84,132);put(132,1);put(136,140);put(140,0);put(144,1);put(148,152);put(184,2);
        for i in 1..12{put(84+4*i,(208+4*(i-1))as u32);}
        let b=Bounds{start:0,end:256};let mut r=Cursor::new(data);
        let o=parse_record(&mut r,&b,false,0,1,3).unwrap();
        assert_eq!(o.events[&(0,0)],vec![2]);assert_eq!(o.parent,None);
        assert!(parse_record(&mut r,&b,false,0,1,2).is_err());
    }
}
