//! Typed instruction IR. Separates resolved operands from encoded chain offsets.
//! Structural translation only; dynamic runtime semantics are not implemented here.
use crate::{invalid,Form,bytecode::{self,Instruction},symbols::{Kind,Reference,Resolution},control_flow::branch_target};
use std::{io::{self,Read,Seek,SeekFrom},collections::{BTreeMap,BTreeSet}};
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub enum Ty{Real,Float,Int,Long,Bool,Variant,String,Int16,Other(u8)}
fn ty(n:u8)->Ty{match n{0=>Ty::Real,1=>Ty::Float,2=>Ty::Int,3=>Ty::Long,4=>Ty::Bool,5=>Ty::Variant,6=>Ty::String,15=>Ty::Int16,n=>Ty::Other(n)}}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub enum Literal{I32(i32),I64(i64),RealBits(u64),StringId(u32)}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub enum Arithmetic{Mul,Div,Rem,Mod,Add,Sub,And,Or,Xor,Shl,Shr}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub enum Branch{Always,True,False,EnterContext,LeaveContext}
#[derive(Clone,Debug,PartialEq,Eq)]pub enum Op{
    Constant(Literal), SymbolValue(Reference),
    Load{symbol:Reference,scope:i16}, Store{symbol:Reference,scope:i16,source:Ty,destination:Ty},
    Convert{from:Ty,to:Ty}, Binary{kind:Arithmetic,top:Ty,next:Ty}, Neg(Ty),Not(Ty),
    Compare{kind:u8,top:Ty,next:Ty}, Drop(Ty),
    Call{symbol:usize,args:u16,result:Ty}, DynamicCall{raw:u16,ty:Ty},
    Branch{kind:Branch,target:i64}, ContextExit, Return(Ty), Exit(Ty),
    // Kept explicit: stack shuffles, arrays and extended ops need semantic analysis.
    Shuffle{opcode:u8,raw:u16,ty:Ty}, Extended{id:i16,operand:Option<u32>,symbol:Option<Reference>},
    Unsupported{opcode:u8,word:u32,operands:Vec<u32>},
}
#[derive(Clone,Debug,PartialEq,Eq)]pub struct Node{pub offset:usize,pub op:Op}
fn reference(reference:Option<Reference>,kind:Kind)->io::Result<Reference>{
    reference.filter(|r|r.kind==kind).ok_or_else(||invalid("missing or incorrect IR reference"))
}
pub fn lower(i:&Instruction,r:Option<Reference>)->io::Result<Node>{
    let a=ty(i.type1);let b=ty(i.type2);let low=i.word as u16;
    let unsupported=||Op::Unsupported{opcode:i.opcode,word:i.word,operands:i.operands.clone()};
    let operand=||i.operands.first().copied().ok_or_else(||invalid("IR operand missing"));
    let op=match i.opcode{
        0x84|0xc0..=0xc3=>{
            if a==Ty::Variant{Op::Load{symbol:reference(r,Kind::Variable)?,scope:low as i16}}
            else if let Some(r)=r{Op::SymbolValue(r)}
            else{match a{
                Ty::Int16=>Op::Constant(Literal::I32(low as i16 as i32)),
                Ty::Int=>Op::Constant(Literal::I32(operand()? as i32)),
                Ty::Long|Ty::Real if i.operands.len()==2=>{
                    let bits=u64::from(i.operands[0])|(u64::from(i.operands[1])<<32);
                    Op::Constant(if a==Ty::Long{Literal::I64(bits as i64)}else{Literal::RealBits(bits)})
                },
                Ty::String=>Op::Constant(Literal::StringId(operand()?)),
                _=>unsupported()
            }}
        },
        0x45 if a==Ty::Int16=>Op::Shuffle{opcode:i.opcode,raw:low,ty:a},
        0x45=>Op::Store{symbol:reference(r,Kind::Variable)?,scope:low as i16,source:b,destination:a},
        0x07=>Op::Convert{from:a,to:b},
        0x08..=0x10|0x13|0x14=>{
            let kind=match i.opcode{0x08=>Arithmetic::Mul,0x09=>Arithmetic::Div,0x0a=>Arithmetic::Rem,0x0b=>Arithmetic::Mod,0x0c=>Arithmetic::Add,0x0d=>Arithmetic::Sub,0x0e=>Arithmetic::And,0x0f=>Arithmetic::Or,0x10=>Arithmetic::Xor,0x13=>Arithmetic::Shl,_=>Arithmetic::Shr};
            Op::Binary{kind,top:a,next:b}
        },
        0x11=>Op::Neg(a),0x12=>Op::Not(a),
        0x15=>{let kind=(low>>8)as u8;if !(1..=6).contains(&kind){return Err(invalid("invalid IR comparison"));}Op::Compare{kind,top:a,next:b}},
        0x86=>Op::Shuffle{opcode:i.opcode,raw:low,ty:a},
        0x9c=>Op::Return(a),0x9d=>Op::Exit(a),0x9e=>Op::Drop(a),
        0xd9=>Op::Call{symbol:reference(r,Kind::Function)?.symbol,args:low,result:a},
        0x99=>Op::DynamicCall{raw:low,ty:a},
        0xbb if branch_target(i).is_none()=>Op::ContextExit,
        0xb6..=0xb8|0xba|0xbb=>{
            let kind=match i.opcode{0xb6=>Branch::Always,0xb7=>Branch::True,0xb8=>Branch::False,0xba=>Branch::EnterContext,_=>Branch::LeaveContext};
            Op::Branch{kind,target:branch_target(i).ok_or_else(||invalid("IR branch target missing"))?}
        },
        0xff=>Op::Extended{id:low as i16,operand:i.operands.first().copied(),symbol:r},
        _=>unsupported()
    };
    Ok(Node{offset:i.offset,op})
}
#[derive(Default,Debug)]pub struct Audit{
    pub streams:usize,pub instructions:usize,pub constants:usize,pub variable_loads:usize,pub variable_stores:usize,pub direct_calls:usize,
    pub dynamic_calls:usize,pub symbolic_values:usize,pub array_or_indirect_access:usize,pub stack_shuffles:usize,pub extended:usize,
    pub unsupported:usize,pub runtime_ops:usize,pub shape_candidates:usize,pub shape_candidate_instructions:usize,
    pub unsupported_opcodes:BTreeMap<u8,usize>,pub extended_ids:BTreeMap<i16,usize>,pub reference_modes:BTreeMap<u8,usize>,
}
pub fn audit(form:&Form,r:&mut(impl Read+Seek),symbols:&Resolution)->io::Result<Audit>{
    let mut seen=BTreeSet::new();let mut a=Audit::default();
    for e in bytecode::code_entries(form,r)?{
        if e.length==0||!seen.insert((e.address,e.length)){continue;}
        if e.length>16*1024*1024{return Err(invalid("IR stream too large"));}
        let mut data=vec![0;e.length as usize];r.seek(SeekFrom::Start(e.address))?;r.read_exact(&mut data)?;
        let ins=bytecode::decode(&data)?;a.streams+=1;a.instructions+=ins.len();
        let mut shape=true;
        for i in &ins{
            let node=lower(i,symbols.references.get(&(e.address+i.offset as u64)).copied())?;
            match node.op{
                Op::Constant(_)=>a.constants+=1,
                Op::SymbolValue(_)=>{a.symbolic_values+=1;shape=false;},
                Op::Load{symbol,..}|Op::Store{symbol,..}=>{
                    if matches!(node.op,Op::Load{..}){a.variable_loads+=1;}else{a.variable_stores+=1;}
                    *a.reference_modes.entry(symbol.mode).or_default()+=1;
                    if symbol.mode!=0xa0{a.array_or_indirect_access+=1;shape=false;}
                },
                Op::Call{..}=>a.direct_calls+=1,
                Op::DynamicCall{..}=>{a.dynamic_calls+=1;shape=false;},
                Op::Shuffle{..}=>{a.stack_shuffles+=1;shape=false;},
                Op::Extended{id,..}=>{a.extended+=1;*a.extended_ids.entry(id).or_default()+=1;shape=false;},
                Op::ContextExit|Op::Branch{kind:Branch::EnterContext|Branch::LeaveContext,..}=>{a.runtime_ops+=1;shape=false;},
                Op::Unsupported{opcode,..}=>{a.unsupported+=1;*a.unsupported_opcodes.entry(opcode).or_default()+=1;shape=false;},
                _=>a.runtime_ops+=1,
            }
        }
        // Shape coverage is only a prioritization metric, not native compilability.
        if shape{a.shape_candidates+=1;a.shape_candidate_instructions+=ins.len();}
    }
    Ok(a)
}
#[cfg(test)]mod tests{
    use super::*;
    fn i(w:&[u32])->Instruction{bytecode::decode(&w.iter().flat_map(|n|n.to_le_bytes()).collect::<Vec<_>>()).unwrap().remove(0)}
    #[test]fn preserves_real_bits(){assert_eq!(lower(&i(&[0xc0000000,0,0x3ff00000]),None).unwrap().op,Op::Constant(Literal::RealBits(1f64.to_bits())));}
    #[test]fn resolves_call_not_chain_offset(){
        let r=Reference{kind:Kind::Function,symbol:42,mode:0};
        assert_eq!(lower(&i(&[0xd9050003,0x123456]),Some(r)).unwrap().op,Op::Call{symbol:42,args:3,result:Ty::Variant});
    }
    #[test]fn preserves_array_mode(){
        let r=Reference{kind:Kind::Variable,symbol:9,mode:0x10};
        assert_eq!(lower(&i(&[0xc105fff9,24]),Some(r)).unwrap().op,Op::Load{symbol:r,scope:-7});
    }
    #[test]fn missing_reference_is_error(){assert!(lower(&i(&[0xd9050000,0]),None).is_err());}
    #[test]fn context_exit_is_distinct(){assert_eq!(lower(&i(&[0xbbf00000]),None).unwrap().op,Op::ContextExit);}
    #[test]fn extended_id_preserved(){assert_eq!(lower(&i(&[0xff0ffff5]),None).unwrap().op,Op::Extended{id:-11,operand:None,symbol:None});}
}
