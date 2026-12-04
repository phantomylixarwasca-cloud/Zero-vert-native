//! Structural control-flow audit, not a GML semantic validator.
use crate::bytecode::Instruction;
use std::collections::BTreeSet;
#[derive(Default,Debug)]
pub struct BranchAudit {pub branches:usize,pub valid:usize,pub invalid:usize,pub context_exit:usize}
pub fn branch_target(i:&Instruction)->Option<i64>{
    if !matches!(i.opcode,0xb6..=0xb8|0xba|0xbb){return None;}
    let bits=i.word&0xffffff;
    if i.opcode==0xbb && bits==0xf00000{return None;}
    // Modern branches use signed 23-bit word displacement.
    let offset=((bits&0x7fffff) as i32)<<9>>9;
    Some(i.offset as i64+i64::from(offset)*4)
}
pub fn audit(ins:&[Instruction],len:usize)->BranchAudit{
    let boundaries:BTreeSet<usize>=ins.iter().map(|i|i.offset).chain(std::iter::once(len)).collect();
    let mut r=BranchAudit::default();
    for i in ins{
        if !matches!(i.opcode,0xb6..=0xb8|0xba|0xbb){continue;}
        r.branches+=1;
        if let Some(t)=branch_target(i){
            if t>=0 && boundaries.contains(&(t as usize)){r.valid+=1;}else{r.invalid+=1;}
        }else{r.context_exit+=1;}
    }
    r
}
#[cfg(test)]mod tests{
    use super::*;use crate::bytecode::decode;
    fn read(w:&[u32])->Vec<Instruction>{decode(&w.iter().flat_map(|x|x.to_le_bytes()).collect::<Vec<_>>()).unwrap()}
    #[test]fn forward_backward(){let i=read(&[0xb6000001,0xb67fffff,0x9d000000]);let a=audit(&i,12);assert_eq!((a.valid,a.invalid),(2,0));assert_eq!(branch_target(&i[1]),Some(0));}
    #[test]fn rejects_operand_target(){let i=read(&[0xb6000002,0xc0020000,123,0x9d000000]);assert_eq!(audit(&i,16).invalid,1);}
    #[test]fn context_exit(){let i=read(&[0xbbf00000]);assert_eq!(audit(&i,4).context_exit,1);}
}
