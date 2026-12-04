//! Strict local ARM64 literal-leaf compilation. No general GML execution.
use crate::{Form,invalid,bytecode::{self,Instruction},symbols::{self,Resolution},ir::{self,Op,Literal,Ty}};
use std::{collections::{BTreeMap,BTreeSet},io::{self,Read,Seek,SeekFrom}};
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
#[repr(C)]pub struct Value{pub tag:u64,pub bits:u64}
#[derive(Clone,Debug)]pub struct Leaf{pub expected:Value,pub machine:[u32;8],pub arithmetic:bool,pub binding:Option<Binding>}
/// Resolved variable projected to a single isolated test slot, not a game instance.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Binding{pub scope:i16,pub symbol:usize}
/// Fixed 32-byte leaf: BTI c, immediate tag in x0, immediate bits in x1, RET, NOP.
pub fn machine(value:Value)->[u32;8]{
    let mut w=[0xd503201f;8];
    w[0]=0xd503245f;
    w[1]=0xd2800000|((value.tag as u32&0xffff)<<5);
    w[2]=0xd2800001|((value.bits as u32&0xffff)<<5);
    for n in 1..4{w[2+n]=0xf2800001|((n as u32)<<21)|((((value.bits>>(16*n))as u32)&0xffff)<<5);}
    w[6]=0xd65f03c0;w
}
/// Two immediate i32 values and one typed arithmetic operation. No constant folding:
/// the generated ADD/SUB/MUL instruction executes on the device. Reject overflow.
fn arithmetic_candidate(ins:&[Instruction],start:usize,base:u64,symbols:&Resolution,entries:&BTreeSet<usize>)->Option<Leaf>{
    let pos=ins.iter().position(|i|i.offset==start)?;
    let tail=ins.get(pos..pos+4)?;
    if tail.iter().skip(1).any(|i|entries.contains(&i.offset))||tail.iter().any(|i|symbols.references.contains_key(&(base+i.offset as u64))){return None;}
    let read=|i:&Instruction|match(i.opcode,i.type1,i.operands.as_slice()){
        (0x84|0xc0,15,[])=>Some(i.word as u16 as i16 as i32),
        (0xc0,2,[v])=>Some(*v as i32),_=>None};
    let a=read(&tail[0])?;let b=read(&tail[1])?;
    let op=&tail[2];let ret=&tail[3];
    if op.type1!=2||op.type2!=2||ret.opcode!=0x9c||ret.type1!=2{return None;}
    let (expected,word)=match op.opcode{
        0x0c=>(a.checked_add(b)?,0x0b020021),
        0x0d=>(a.checked_sub(b)?,0x4b020021),
        0x08=>(a.checked_mul(b)?,0x1b027c21),
        _=>return None};
    let a=a as u32;let b=b as u32;
    Some(Leaf{expected:Value{tag:1,bits:expected as u32 as u64},arithmetic:true,binding:None,
        machine:[0xd503245f,0xd2800020,0x52800001|((a&65535)<<5),0x72a00001|((a>>16)<<5),
        0x52800002|((b&65535)<<5),0x72a00002|((b>>16)<<5),word,0xd65f03c0]})
}
/// Load a tagged value from a caller-provided slot. x0 is a valid Value pointer;
/// LDP returns the tag and payload in x0/x1. Scope resolution is external.
pub fn getter_machine()->[u32;8]{[0xd503245f,0xa9400400,0xd65f03c0,0xd503201f,0xd503201f,0xd503201f,0xd503201f,0xd503201f]}
fn getter_candidate(ins:&[Instruction],start:usize,base:u64,symbols:&Resolution,entries:&BTreeSet<usize>)->io::Result<Option<Leaf>>{
    let Some(pos)=ins.iter().position(|i|i.offset==start)else{return Ok(None)};
    let Some(tail)=ins.get(pos..pos+2)else{return Ok(None)};
    let first=&tail[0];let ret=&tail[1];
    if ret.opcode!=0x9c||ret.type1!=5||entries.contains(&ret.offset){return Ok(None);}
    let node=ir::lower(first,symbols.references.get(&(base+first.offset as u64)).copied())?;
    let Op::Load{symbol,scope}=node.op else{return Ok(None)};
    if symbol.mode!=0xa0||!matches!(scope,-1|-2|-5|-7|-15|-16){return Ok(None);}
    Ok(Some(Leaf{expected:Value{tag:1,bits:0x13579bdf},machine:getter_machine(),arithmetic:false,binding:Some(Binding{scope,symbol:symbol.symbol})}))
}
fn candidate(ins:&[Instruction],start:usize,base:u64,symbols:&Resolution,entries:&BTreeSet<usize>)->io::Result<Option<Value>>{
    let Some(pos)=ins.iter().position(|i|i.offset==start)else{return Ok(None)};
    let tail=&ins[pos..];
    let first=&tail[0];
    let n=ir::lower(first,symbols.references.get(&(base+first.offset as u64)).copied())?;
    if matches!(n.op,Op::Exit(_)){return Ok(Some(Value{tag:0,bits:0}));}
    let value=match n.op{
        Op::Constant(Literal::I32(v))=>Value{tag:1,bits:v as u32 as u64},
        Op::Constant(Literal::I64(v))=>Value{tag:2,bits:v as u64},
        Op::Constant(Literal::RealBits(v))=>Value{tag:3,bits:v},
        Op::Constant(Literal::StringId(v))=>Value{tag:5,bits:u64::from(v)},
        _=>return Ok(None)
    };
    let mut idx=1;
    if let Some(i)=tail.get(idx){
        if i.opcode==0x07&&i.type2==5{
            if entries.contains(&i.offset){return Ok(None);}
            let n=ir::lower(i,None)?;
            if !matches!(n.op,Op::Convert{to:Ty::Variant,..}){return Ok(None);}
            idx+=1;
        }
    }
    let Some(ret)=tail.get(idx)else{return Ok(None)};
    if ret.opcode!=0x9c||entries.contains(&ret.offset){return Ok(None);}
    Ok(Some(value))
}
pub fn compile(form:&Form,r:&mut(impl Read+Seek))->io::Result<(usize,Vec<Leaf>)>{compile_impl(form,r,false)}
pub fn compile_with_getters(form:&Form,r:&mut(impl Read+Seek))->io::Result<(usize,Vec<Leaf>)>{compile_impl(form,r,true)}
fn compile_impl(form:&Form,r:&mut(impl Read+Seek),getters:bool)->io::Result<(usize,Vec<Leaf>)>{
    let symbols=symbols::resolve(form,r)?;
    if symbols.unresolved_required!=0{return Err(invalid("unresolved required symbols"));}
    let mut groups=BTreeMap::<(u64,u32),BTreeSet<usize>>::new();
    for e in bytecode::code_entries(form,r)?{
        if e.length>0{groups.entry((e.address,e.length)).or_default().insert(e.entry_offset as usize);}
    }
    let mut total=0;let mut leaves=Vec::new();
    for ((addr,len),entries) in groups{
        if len>16*1024*1024{return Err(invalid("leaf stream too large"));}
        let mut data=vec![0;len as usize];r.seek(SeekFrom::Start(addr))?;r.read_exact(&mut data)?;
        let ins=bytecode::decode(&data)?;
        for &entry in &entries{
            total+=1;
            if let Some(value)=candidate(&ins,entry,addr,&symbols,&entries)?{
                if leaves.len()>=65536{return Err(invalid("leaf count limit"));}
                leaves.push(Leaf{expected:value,machine:machine(value),arithmetic:false,binding:None});
            }else if let Some(leaf)=arithmetic_candidate(&ins,entry,addr,&symbols,&entries){
                if leaves.len()>=65536{return Err(invalid("leaf count limit"));}
                leaves.push(leaf);
            }else if getters{if let Some(leaf)=getter_candidate(&ins,entry,addr,&symbols,&entries)?{
                if leaves.len()>=65536{return Err(invalid("leaf count limit"));}
                leaves.push(leaf);
            }}
        }
    }
    Ok((total,leaves))
}
#[cfg(test)]mod tests{
    use super::*;
    #[test]fn fixed_instruction_encoding(){
        let w=machine(Value{tag:3,bits:0x1122334455667788});
        assert_eq!(w,[0xd503245f,0xd2800060,0xd28ef101,0xf2aaacc1,0xf2c66881,0xf2e22441,0xd65f03c0,0xd503201f]);
    }
    #[test]fn arithmetic_emits_sub_not_folded(){
        let bytes:Vec<_>=[0x840f0007u32,0x840f0002,0x0d220000,0x9c020000].iter().flat_map(|w|w.to_le_bytes()).collect();
        let ins=bytecode::decode(&bytes).unwrap();
        let leaf=arithmetic_candidate(&ins,0,0,&Resolution::default(),&BTreeSet::from([0])).unwrap();
        assert_eq!(leaf.expected,Value{tag:1,bits:5});assert_eq!(leaf.machine[6],0x4b020021);
    }
    #[test]fn rejects_arithmetic_overflow(){
        let bytes:Vec<_>=[0xc0020000u32,0x7fffffff,0x840f0001,0x0c220000,0x9c020000].iter().flat_map(|w|w.to_le_bytes()).collect();
        let ins=bytecode::decode(&bytes).unwrap();
        assert!(arithmetic_candidate(&ins,0,0,&Resolution::default(),&BTreeSet::from([0])).is_none());
    }
    #[test]fn resolved_getter(){
        let bytes:Vec<_>=[0xc005ffffu32,0,0x9c050000].iter().flat_map(|w|w.to_le_bytes()).collect();
        let ins=bytecode::decode(&bytes).unwrap();
        let mut symbols=Resolution::default();
        symbols.references.insert(0,crate::symbols::Reference{kind:crate::symbols::Kind::Variable,symbol:42,mode:0xa0});
        let leaf=getter_candidate(&ins,0,0,&symbols,&BTreeSet::from([0])).unwrap().unwrap();
        assert_eq!(leaf.binding,Some(Binding{scope:-1,symbol:42}));
        assert_eq!(leaf.machine[1],0xa9400400);
        assert!(getter_candidate(&ins,0,0,&symbols,&BTreeSet::from([0,8])).unwrap().is_none());
    }
    #[test]fn rejects_cross_entry(){
        let bytes:Vec<_>=[0x840f0007u32,0x9c020000].iter().flat_map(|w|w.to_le_bytes()).collect();
        let ins=bytecode::decode(&bytes).unwrap();
        assert_eq!(candidate(&ins,0,0,&Resolution::default(),&BTreeSet::from([0,4])).unwrap(),None);
    }
}
