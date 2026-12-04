//! Strict isolated assignment AOT. Scope lookup is outside the native leaf.
//! No live instance binding, heap ownership or general GML execution.
use crate::{Form,invalid,bytecode::{self,Instruction},symbols::{self,Resolution},ir::{self,Op,Literal,Ty},leaf_aot::{Value,Binding}};
use std::{collections::{BTreeMap,BTreeSet},io::{self,Read,Seek,SeekFrom}};
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub enum Source{Literal(Value),Slot(Binding)}
#[derive(Clone,Debug)]pub struct Assignment{pub dest:Binding,pub source:Source,pub machine:[u32;12]}
fn supported(scope:i16)->bool{matches!(scope,-1|-2|-5|-7|-15|-16)}
/// ABI void assign(Value *destination,const Value *source). All stores are
/// to caller-owned slots. No addresses are embedded in emitted instructions.
pub fn machine(source:Source)->[u32;12]{
    let mut w=[0xd503201f;12];w[0]=0xd503245f;
    match source{
        Source::Slot(_)=>{w[1]=0xa9400c22;w[2]=0xa9000c02;w[3]=0xd65f03c0;},
        Source::Literal(v)=>{
            w[1]=0xd2800002|((v.tag as u32&65535)<<5);
            w[2]=0xd2800003|((v.bits as u32&65535)<<5);
            for n in 1..4{w[2+n]=0xf2800003|((n as u32)<<21)|((((v.bits>>(16*n))as u32)&65535)<<5);}
            w[6]=0xa9000c02;w[7]=0xd65f03c0;
        }
    }w
}
fn candidate(ins:&[Instruction],start:usize,base:u64,symbols:&Resolution,entries:&BTreeSet<usize>)->io::Result<Option<Assignment>>{
    let Some(pos)=ins.iter().position(|i|i.offset==start)else{return Ok(None)};
    let tail=&ins[pos..];let first=&tail[0];
    let lower=|i:&Instruction|ir::lower(i,symbols.references.get(&(base+i.offset as u64)).copied());
    let (source,ty)=match lower(first)?.op{
        Op::Load{symbol,scope} if symbol.mode==0xa0&&supported(scope)=>(Source::Slot(Binding{scope,symbol:symbol.symbol}),Ty::Variant),
        Op::Constant(Literal::I32(x))=>(Source::Literal(Value{tag:1,bits:x as u32 as u64}),if first.type1==15{Ty::Int16}else{Ty::Int}),
        Op::Constant(Literal::I64(x))=>(Source::Literal(Value{tag:2,bits:x as u64}),Ty::Long),
        Op::Constant(Literal::RealBits(x))=>(Source::Literal(Value{tag:3,bits:x}),Ty::Real),
        // String ownership is not implemented; do not accept string assignment.
        _=>return Ok(None)
    };
    let mut j=1;let mut stack_ty=ty;
    if let Some(i)=tail.get(j){
        if i.opcode==0x07{
            if entries.contains(&i.offset){return Ok(None)}
            if !matches!(lower(i)?.op,Op::Convert{from,to:Ty::Variant} if from==ty||(ty==Ty::Int16&&from==Ty::Int)){return Ok(None)}
            stack_ty=Ty::Variant;j+=1;
        }
    }
    let Some(store)=tail.get(j)else{return Ok(None)};
    let Some(exit)=tail.get(j+1)else{return Ok(None)};
    if entries.contains(&store.offset)||entries.contains(&exit.offset)||exit.opcode!=0x9d{return Ok(None)}
    let Op::Store{symbol,scope,source:st,destination}=lower(store)?.op else{return Ok(None)};
    if symbol.mode!=0xa0||!supported(scope)||destination!=Ty::Variant||!(st==stack_ty||(stack_ty==Ty::Int16&&st==Ty::Int)){return Ok(None)}
    Ok(Some(Assignment{dest:Binding{scope,symbol:symbol.symbol},source,machine:machine(source)}))
}
pub fn compile(form:&Form,r:&mut(impl Read+Seek))->io::Result<Vec<Assignment>>{
    let symbols=symbols::resolve(form,r)?;
    if symbols.unresolved_required!=0{return Err(invalid("unresolved required symbols"))}
    let mut groups=BTreeMap::<(u64,u32),BTreeSet<usize>>::new();
    for e in bytecode::code_entries(form,r)?{if e.length>0{groups.entry((e.address,e.length)).or_default().insert(e.entry_offset as usize);}}
    let mut result=Vec::new();
    for ((addr,len),entries) in groups{
        if len>16*1024*1024{return Err(invalid("assignment stream too large"))}
        let mut data=vec![0;len as usize];r.seek(SeekFrom::Start(addr))?;r.read_exact(&mut data)?;
        let ins=bytecode::decode(&data)?;
        for &entry in &entries{if let Some(a)=candidate(&ins,entry,addr,&symbols,&entries)?{
            if result.len()>=65536{return Err(invalid("assignment count limit"))}
            result.push(a);
        }}
    }Ok(result)
}
#[cfg(test)]mod tests{
    use super::*;
    #[test]fn copy_and_cross_entry(){
        let bytes:Vec<_>=[0xc005ffffu32,0,0x4555fffb,0,0x9d050000].iter().flat_map(|w|w.to_le_bytes()).collect();
        let ins=bytecode::decode(&bytes).unwrap();let mut s=Resolution::default();
        for (offset,symbol) in [(0,42),(8,7)]{s.references.insert(offset,crate::symbols::Reference{kind:crate::symbols::Kind::Variable,symbol,mode:0xa0});}
        let a=candidate(&ins,0,0,&s,&BTreeSet::from([0])).unwrap().unwrap();
        assert_eq!(a.dest,Binding{scope:-5,symbol:7});assert_eq!(a.source,Source::Slot(Binding{scope:-1,symbol:42}));
        assert_eq!(a.machine[1..4],[0xa9400c22,0xa9000c02,0xd65f03c0]);
        assert!(candidate(&ins,0,0,&s,&BTreeSet::from([0,8])).unwrap().is_none());
    }
    #[test]fn literal_assignment(){
        let bytes:Vec<_>=[0x840f0007u32,0x07520000,0x4555fffb,0,0x9d050000].iter().flat_map(|w|w.to_le_bytes()).collect();
        let ins=bytecode::decode(&bytes).unwrap();let mut s=Resolution::default();
        s.references.insert(8,crate::symbols::Reference{kind:crate::symbols::Kind::Variable,symbol:7,mode:0xa0});
        assert_eq!(candidate(&ins,0,0,&s,&BTreeSet::from([0])).unwrap().unwrap().source,Source::Literal(Value{tag:1,bits:7}));
    }
}
