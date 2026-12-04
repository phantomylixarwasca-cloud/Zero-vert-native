//! Experimental AArch64 code generator for a deliberately narrow synthetic integer subset.
//! Wrapping i32 arithmetic is a prototype contract; GML semantic parity is not established.
//! No interpreter, dynamic execution, fallback, or game asset distribution.
use crate::{invalid,bytecode::Instruction};
use std::{io,fmt::Write};
pub fn emit_integer_leaf(ins:&[Instruction])->io::Result<String>{
    let mut s=String::from(".text\n.p2align 2\n.global zero_aot_test\n.type zero_aot_test, %function\nzero_aot_test:\n");
    let mut depth=0usize;
    let mut returned=false;
    for (idx,i) in ins.iter().enumerate(){
        match i.opcode{
            0x84|0xc0 if (i.type1==15 && i.operands.is_empty()) || (i.opcode==0xc0 && i.type1==2 && i.operands.len()==1) => {
                if depth>=7{return Err(invalid("prototype register stack exceeded"));}
                let value=if i.type1==15 {i.word as u16 as i16 as i32 as u32}else{i.operands[0]};
                let reg=9+depth;
                writeln!(s,"    movz w{reg}, #{}",value&65535).unwrap();
                if value>>16!=0 {writeln!(s,"    movk w{reg}, #{}, lsl #16",value>>16).unwrap();}
                depth+=1;
            }
            0x08|0x0c|0x0d if i.type1==2 && i.type2==2=>{
                if depth<2{return Err(invalid("arithmetic stack underflow"));}
                let lhs=9+depth-2;let rhs=lhs+1;
                let op=match i.opcode{0x08=>"mul",0x0c=>"add",_=>"sub"};
                writeln!(s,"    {op} w{lhs}, w{lhs}, w{rhs}").unwrap();depth-=1;
            }
            0x9c if i.type1==2 && depth==1 && idx+1==ins.len()=>{
                s.push_str("    mov w0, w9\n    ret\n");returned=true;
            }
            _=>return Err(invalid("instruction outside experimental integer leaf subset")),
        }
    }
    if !returned{return Err(invalid("no terminal integer return"));}
    s.push_str(".size zero_aot_test, .-zero_aot_test\n.section .note.GNU-stack,\"\",%progbits\n");
    Ok(s)
}
#[cfg(test)]mod tests{
    use super::*;use crate::bytecode::decode;
    fn read(w:&[u32])->Vec<Instruction>{decode(&w.iter().flat_map(|x|x.to_le_bytes()).collect::<Vec<_>>()).unwrap()}
    #[test]fn emits_native_arithmetic(){let i=read(&[0x840f0006,0x840f0007,0x08220000,0x9c020000]);let s=emit_integer_leaf(&i).unwrap();assert!(s.contains("mul w9, w9, w10"));assert!(s.contains("ret"));}
    #[test]fn rejects_call(){assert!(emit_integer_leaf(&read(&[0xd9000000,0])).is_err());}
    #[test]fn rejects_underflow(){assert!(emit_integer_leaf(&read(&[0x0c220000,0x9c020000])).is_err());}
    #[test]fn rejects_missing_return(){assert!(emit_integer_leaf(&read(&[0x840f0001])).is_err());}
}
