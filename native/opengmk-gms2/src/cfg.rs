//! Structural basic-block graph for bytecode 17, retaining context edges separately.
//! No stack typing, GML semantic equivalence, or game execution is implied.
use crate::{Form,invalid,bytecode::{self,Instruction},control_flow::branch_target,symbols::Resolution};
use std::{collections::{BTreeMap,BTreeSet,VecDeque},io::{self,Read,Seek,SeekFrom}};
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum EdgeKind{Fallthrough,Jump,True,False,ContextTarget,ContextFallthrough}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Edge{pub target:usize,pub kind:EdgeKind}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Exit{Return,Exit,ContextExit,End}
#[derive(Clone,Debug)]
pub struct Block{pub start:usize,pub end:usize,pub first:usize,pub last_exclusive:usize,pub edges:Vec<Edge>,pub exit:Option<Exit>}
#[derive(Clone,Debug)]
pub struct Graph{pub blocks:Vec<Block>,pub entries:Vec<usize>,pub reachable:usize}
fn terminator(op:u8)->bool{matches!(op,0x9c|0x9d|0xb6..=0xb8|0xba|0xbb)}
fn target(i:&Instruction,len:usize)->io::Result<usize>{
    let t=branch_target(i).ok_or_else(||invalid("missing branch target"))?;
    if t<0||t as u64>len as u64{return Err(invalid("branch outside code stream"));}
    Ok(t as usize)
}
pub fn build(ins:&[Instruction],len:usize,entry_offsets:&[usize])->io::Result<Graph>{
    if ins.is_empty()||len==0{return Err(invalid("empty CFG stream"));}
    if ins[0].offset!=0||ins.windows(2).any(|p|p[0].offset+4*(1+p[0].operands.len())!=p[1].offset)
        ||ins.last().unwrap().offset+4*(1+ins.last().unwrap().operands.len())!=len{
        return Err(invalid("noncontiguous CFG instructions"));
    }
    let index:BTreeMap<usize,usize>=ins.iter().enumerate().map(|(i,x)|(x.offset,i)).chain(std::iter::once((len,ins.len()))).collect();
    let mut leaders=BTreeSet::from([0,len]);
    let mut entries=BTreeSet::from([0]);
    for &p in entry_offsets{
        if !index.contains_key(&p){return Err(invalid("entry offset is not an instruction boundary"));}
        entries.insert(p);leaders.insert(p);
    }
    for (n,i) in ins.iter().enumerate(){
        if terminator(i.opcode){
            let next=ins.get(n+1).map_or(len,|x|x.offset);
            leaders.insert(next);
            if matches!(i.opcode,0xb6..=0xb8|0xba|0xbb)&&!(i.opcode==0xbb&&branch_target(i).is_none()){
                let t=target(i,len)?;
                if !index.contains_key(&t){return Err(invalid("branch into operand"));}
                leaders.insert(t);
            }
        }
    }
    let leaders:Vec<_>=leaders.into_iter().collect();
    let mut blocks=Vec::new();
    for p in leaders.windows(2){
        let (start,end)=(p[0],p[1]);
        let first=index[&start];let last_exclusive=index[&end];
        let i=&ins[last_exclusive-1];
        let mut edges=Vec::new();let mut exit=None;
        let mut edge=|target,kind|edges.push(Edge{target,kind});
        match i.opcode{
            0x9c=>exit=Some(Exit::Return),
            0x9d=>exit=Some(Exit::Exit),
            0xb6=>edge(target(i,len)?,EdgeKind::Jump),
            0xb7=>{edge(target(i,len)?,EdgeKind::True);edge(end,EdgeKind::False);},
            0xb8=>{edge(target(i,len)?,EdgeKind::False);edge(end,EdgeKind::True);},
            0xba|0xbb=>{
                if i.opcode==0xbb&&branch_target(i).is_none(){
                    // Special context-exit opcode is not a regular branch. Keep its
                    // linear continuation as a conservative structural edge.
                    exit=Some(Exit::ContextExit);
                    edge(end,EdgeKind::ContextFallthrough);
                }else{
                    edge(target(i,len)?,EdgeKind::ContextTarget);edge(end,EdgeKind::ContextFallthrough);
                }
            },
            _ if end==len=>exit=Some(Exit::End),
            _=>edge(end,EdgeKind::Fallthrough),
        }
        blocks.push(Block{start,end,first,last_exclusive,edges,exit});
    }
    // Explicit stream-end sentinel supports branch targets at len.
    blocks.push(Block{start:len,end:len,first:ins.len(),last_exclusive:ins.len(),edges:vec![],exit:Some(Exit::End)});
    let ids:BTreeMap<_,_>=blocks.iter().enumerate().map(|(i,b)|(b.start,i)).collect();
    let mut seen=BTreeSet::new();let mut queue:VecDeque<_>=entries.iter().copied().collect();
    while let Some(p)=queue.pop_front(){
        if !seen.insert(p){continue;}
        let b=&blocks[*ids.get(&p).ok_or_else(||invalid("edge target not a block leader"))?];
        queue.extend(b.edges.iter().map(|e|e.target));
    }
    Ok(Graph{blocks,entries:entries.into_iter().collect(),reachable:seen.len()})
}
#[derive(Default,Debug)]
pub struct Audit{
    pub streams:usize,pub blocks:usize,pub edges:usize,pub entries:usize,pub unreachable_blocks:usize,
    pub context_edges:usize,pub context_exits:usize,pub integer_leaf_candidates:usize,pub integer_leaf_instructions:usize,
}
pub fn audit(form:&Form,r:&mut(impl Read+Seek),symbols:&Resolution)->io::Result<Audit>{
    let mut groups:BTreeMap<(u64,u32),BTreeSet<usize>>=BTreeMap::new();
    for e in bytecode::code_entries(form,r)?{
        if e.length==0{continue;}
        groups.entry((e.address,e.length)).or_default().insert(e.entry_offset as usize);
    }
    let mut a=Audit::default();
    for ((address,length),entry_set) in groups{
        if length>16*1024*1024{return Err(invalid("CFG stream too large"));}
        let mut bytes=vec![0;length as usize];
        r.seek(SeekFrom::Start(address))?;r.read_exact(&mut bytes)?;
        let ins=bytecode::decode(&bytes)?;
        let entries:Vec<_>=entry_set.iter().copied().collect();
        let graph=build(&ins,bytes.len(),&entries)?;
        a.streams+=1;a.blocks+=graph.blocks.len();a.entries+=graph.entries.len();
        a.unreachable_blocks+=graph.blocks.len()-graph.reachable;
        for b in &graph.blocks{
            a.edges+=b.edges.len();
            a.context_edges+=b.edges.iter().filter(|e|matches!(e.kind,EdgeKind::ContextTarget|EdgeKind::ContextFallthrough)).count();
            if b.exit==Some(Exit::ContextExit){a.context_exits+=1;}
        }
        // Only isolated integer leaves with no resolved references or nested entry
        // are accepted by the existing synthetic native emitter. Never execute these
        // candidates or claim equivalence to original GML.
        if graph.entries==[0]&& !ins.iter().any(|i|symbols.references.contains_key(&(address+i.offset as u64)))
            &&crate::aot::emit_integer_leaf(&ins).is_ok(){
            a.integer_leaf_candidates+=1;a.integer_leaf_instructions+=ins.len();
        }
    }
    Ok(a)
}
#[cfg(test)]mod tests{
    use super::*;
    fn read(words:&[u32])->Vec<Instruction>{bytecode::decode(&words.iter().flat_map(|w|w.to_le_bytes()).collect::<Vec<_>>()).unwrap()}
    #[test]fn conditional_and_merge(){
        let i=read(&[0xb7000002,0xb6000002,0x840f0001,0x9d000000]);
        let g=build(&i,16,&[]).unwrap();
        assert_eq!(g.blocks[0].edges,vec![Edge{target:8,kind:EdgeKind::True},Edge{target:4,kind:EdgeKind::False}]);
        assert_eq!(g.blocks[1].edges[0].target,12);
        assert_eq!(g.reachable,4);
    }
    #[test]fn nested_entry_marks_reachable(){
        let i=read(&[0x9d000000,0x840f0001,0x9d000000]);
        let g=build(&i,12,&[4]).unwrap();
        assert_eq!(g.entries,vec![0,4]);assert_eq!(g.reachable,2);
    }
    #[test]fn reject_operand_entry(){
        let i=read(&[0xc0020000,123,0x9d000000]);
        assert!(build(&i,12,&[4]).is_err());
    }
    #[test]fn context_edges(){
        let i=read(&[0xba000002,0xbbf00000,0x9d000000]);
        let g=build(&i,12,&[]).unwrap();
        assert_eq!(g.blocks[0].edges[0].kind,EdgeKind::ContextTarget);
        assert_eq!(g.blocks[1].exit,Some(Exit::ContextExit));
    }
    #[test]fn end_sentinel(){
        let i=read(&[0xb6000001]);
        let g=build(&i,4,&[]).unwrap();assert_eq!(g.reachable,2);
    }
}
