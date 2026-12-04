//! Native AArch64 integer CFG prototype. Explicit i32 input ABI; no GML parity claim.
use crate::{invalid,bytecode::{self,Instruction},control_flow::branch_target,symbols::Resolution};
use std::{io::{self,Read,Seek,SeekFrom},collections::{BTreeMap,BTreeSet,VecDeque},fmt::Write};
#[derive(Clone,Copy,PartialEq,Eq,Debug)]enum Ty{Int,Bool}
fn pop(stack:&mut Vec<Ty>,ty:Ty)->io::Result<()>{
    if stack.pop()!=Some(ty){return Err(invalid("AOT stack type/height mismatch"));}Ok(())
}
fn cond(i:&Instruction)->io::Result<&'static str>{
    match (i.word>>8)&255{1=>Ok("lt"),2=>Ok("le"),3=>Ok("eq"),4=>Ok("ne"),5=>Ok("ge"),6=>Ok("gt"),_=>Err(invalid("unknown comparison"))}
}
fn constant(i:&Instruction)->Option<u32>{
    if matches!(i.opcode,0x84|0xc0)&&i.type1==15&&i.operands.is_empty(){Some(i.word as u16 as i16 as i32 as u32)}
    else if i.opcode==0xc0&&i.type1==2&&i.operands.len()==1{Some(i.operands[0])}else{None}
}
fn binary(i:&Instruction)->Option<&'static str>{
    if i.type1!=2||i.type2!=2{return None;}
    match i.opcode{0x08=>Some("mul"),0x0c=>Some("add"),0x0d=>Some("sub"),_=>None}
}
fn transfer(i:&Instruction,stack:&mut Vec<Ty>)->io::Result<()>{
    if constant(i).is_some(){stack.push(Ty::Int);}
    else if binary(i).is_some(){pop(stack,Ty::Int)?;pop(stack,Ty::Int)?;stack.push(Ty::Int);}
    else{match i.opcode{
        0x11 if i.type1==2=>{pop(stack,Ty::Int)?;stack.push(Ty::Int);},
        0x15 if i.type1==2&&i.type2==2=>{cond(i)?;pop(stack,Ty::Int)?;pop(stack,Ty::Int)?;stack.push(Ty::Bool);},
        0xb6=>{},0xb7|0xb8=>pop(stack,Ty::Bool)?,
        0x9c if i.type1==2=>{pop(stack,Ty::Int)?;if !stack.is_empty(){return Err(invalid("nonempty return stack"));}},
        _=>return Err(invalid("unsupported native CFG opcode/type")),
    }}
    if stack.len()>7{return Err(invalid("native register stack limit"));}Ok(())
}
fn successors(i:&Instruction,next:usize)->io::Result<Vec<usize>>{
    let target=||branch_target(i).and_then(|t|usize::try_from(t).ok()).ok_or_else(||invalid("invalid native branch"));
    Ok(match i.opcode{0x9c=>vec![],0xb6=>vec![target()?],0xb7|0xb8=>vec![target()?,next],_=>vec![next]})
}
fn immediate(s:&mut String,reg:usize,v:u32){
    writeln!(s,"    movz w{reg}, #{}",v&65535).unwrap();
    if v>>16!=0{writeln!(s,"    movk w{reg}, #{}, lsl #16",v>>16).unwrap();}
}
/// ABI: int32_t zero_cfg_test(const int32_t *inputs), initial stack bottom to top.
pub fn emit(ins:&[Instruction],inputs:usize)->io::Result<String>{
    if ins.is_empty()||inputs>7{return Err(invalid("invalid native CFG input"));}
    let index:BTreeMap<_,_>=ins.iter().enumerate().map(|(n,i)|(i.offset,n)).collect();
    if ins[0].offset!=0||index.len()!=ins.len(){return Err(invalid("invalid native CFG index"));}
    let mut states=BTreeMap::from([(0,vec![Ty::Int;inputs])]);let mut queue=VecDeque::from([0]);
    let mut returns=0;
    while let Some(pc)=queue.pop_front(){
        let n=*index.get(&pc).ok_or_else(||invalid("native branch/fallthrough outside stream"))?;
        let i=&ins[n];let mut stack=states[&pc].clone();transfer(i,&mut stack)?;
        if i.opcode==0x9c{returns+=1;}
        let next=pc+4*(1+i.operands.len());
        for target in successors(i,next)?{
            if let Some(prev)=states.get(&target){if prev!=&stack{return Err(invalid("native CFG merge stack mismatch"));}}
            else{states.insert(target,stack.clone());queue.push_back(target);}
        }
    }
    if returns==0{return Err(invalid("no reachable native return"));}
    let mut s=String::from(".text\n.p2align 2\n.global zero_cfg_test\n.type zero_cfg_test, %function\nzero_cfg_test:\n");
    for n in 0..inputs{writeln!(s,"    ldr w{}, [x0, #{}]",9+n,n*4).unwrap();}
    for (&pc,stack) in &states{
        let i=&ins[index[&pc]];let d=stack.len();
        writeln!(s,".Lzero_{pc}:").unwrap();
        if let Some(v)=constant(i){immediate(&mut s,9+d,v);}
        else if let Some(op)=binary(i){let a=9+d-2;let b=a+1;writeln!(s,"    {op} w{a}, w{a}, w{b}").unwrap();}
        else{match i.opcode{
            0x11=>{let a=9+d-1;writeln!(s,"    neg w{a}, w{a}").unwrap();},
            0x15=>{let a=9+d-2;writeln!(s,"    cmp w{a}, w{}\n    cset w{a}, {}",a+1,cond(i)?).unwrap();},
            0xb6=>{writeln!(s,"    b .Lzero_{}",branch_target(i).unwrap()).unwrap();continue;},
            0xb7|0xb8=>{let op=if i.opcode==0xb7{"cbnz"}else{"cbz"};writeln!(s,"    {op} w{}, .Lzero_{}",9+d-1,branch_target(i).unwrap()).unwrap();},
            0x9c=>{writeln!(s,"    mov w0, w{}\n    ret",9+d-1).unwrap();continue;},
            _=>unreachable!(),
        }}
        writeln!(s,"    b .Lzero_{}",pc+4*(1+i.operands.len())).unwrap();
    }
    s.push_str(".size zero_cfg_test, .-zero_cfg_test\n.section .note.GNU-stack,\"\",%progbits\n");
    Ok(s)
}
#[derive(Default,Debug)]pub struct Coverage{pub streams:usize,pub instructions:usize,pub candidate_entries:usize,pub candidate_instructions:usize,pub arithmetic_ops:usize,pub integer_comparisons:usize}
/// Count whole-stream candidates conservatively; references and nested entry points excluded.
/// Separate counts of typed arithmetic/comparisons are NOT executable coverage.
pub fn audit(form:&crate::Form,r:&mut(impl Read+Seek),symbols:&Resolution)->io::Result<Coverage>{
    let mut groups=BTreeMap::<(u64,u32),BTreeSet<u32>>::new();
    for e in bytecode::code_entries(form,r)?{if e.length>0{groups.entry((e.address,e.length)).or_default().insert(e.entry_offset);}}
    let mut a=Coverage::default();
    for ((addr,len),entries) in groups{
        if len>16*1024*1024{return Err(invalid("AOT stream too large"));}
        let mut bytes=vec![0;len as usize];r.seek(SeekFrom::Start(addr))?;r.read_exact(&mut bytes)?;
        let ins=bytecode::decode(&bytes)?;
        a.streams+=1;a.instructions+=ins.len();
        a.arithmetic_ops+=ins.iter().filter(|i|binary(i).is_some()||(i.opcode==0x11&&i.type1==2)).count();
        a.integer_comparisons+=ins.iter().filter(|i|i.opcode==0x15&&i.type1==2&&i.type2==2&&cond(i).is_ok()).count();
        if entries.len()==1&&entries.contains(&0)&&!ins.iter().any(|i|symbols.references.contains_key(&(addr+i.offset as u64)))&&emit(&ins,0).is_ok(){
            a.candidate_entries+=1;a.candidate_instructions+=ins.len();
        }
    }Ok(a)
}
#[cfg(test)]mod tests{
    use super::*;
    fn read(w:&[u32])->Vec<Instruction>{bytecode::decode(&w.iter().flat_map(|v|v.to_le_bytes()).collect::<Vec<_>>()).unwrap()}
    // input x; x<10 ? 45 : -3
    #[test]fn branch(){let i=read(&[0x840f000a,0x15220100,0xb8000003,0x840f002d,0xb6000002,0x840ffffd,0x9c020000]);let s=emit(&i,1).unwrap();assert!(s.contains("cset w9, lt"));assert!(s.contains("cbz w9, .Lzero_20"));}
    #[test]fn bad_merge(){let i=read(&[0x840f000a,0x15220100,0xb8000002,0x840f002d,0x9c020000]);assert!(emit(&i,1).is_err());}
    #[test]fn reject_dynamic(){assert!(emit(&read(&[0xc0050000,0,0x9c020000]),0).is_err());}
    #[test]fn reject_no_return(){assert!(emit(&read(&[0xb6000000]),0).is_err());}
}
