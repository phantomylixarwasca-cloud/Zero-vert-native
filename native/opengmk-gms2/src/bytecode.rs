//! Structural decoder for modern GameMaker instructions. No execution semantics.
use crate::{Form, invalid, u32le};
use std::io::{self, Read, Seek, SeekFrom};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Instruction {
    pub offset: usize,
    pub opcode: u8,
    pub type1: u8,
    pub type2: u8,
    pub word: u32,
    pub operands: Vec<u32>,
}
pub fn decode(bytes: &[u8]) -> io::Result<Vec<Instruction>> {
    if bytes.len()%4 != 0 { return Err(invalid("unaligned instruction stream")); }
    let mut out=Vec::new();
    let mut pos=0;
    while pos<bytes.len() {
        let w=u32::from_le_bytes(bytes[pos..pos+4].try_into().unwrap());
        let op=(w>>24) as u8;
        let t=(w>>16) as u8;
        let words=match op {
            0x07..=0x15 | 0x86 | 0x99 | 0x9c..=0x9e | 0xb6..=0xb8 | 0xba | 0xbb => 1,
            0x45 => if t&15==15 {1} else {2},
            0x84 | 0xc0..=0xc3 => match t {
                0|3 => 3, 2|5|6 => 2, 15=>1,
                _=>return Err(invalid(&format!("unsupported push type {t:#x} at {pos:#x}"))),
            },
            0xd9 => 2,
            0xff => match t {2=>2, 15=>1, _=>return Err(invalid(&format!("unsupported extended type {t:#x} at {pos:#x}")))},
            _=>return Err(invalid(&format!("unknown opcode {op:#x} at {pos:#x}"))),
        };
        let end=pos+words*4;
        if end>bytes.len() {return Err(invalid("truncated instruction operands"));}
        let operands=bytes[pos+4..end].chunks_exact(4).map(|b|u32::from_le_bytes(b.try_into().unwrap())).collect();
        out.push(Instruction{offset:pos,opcode:op,type1:t&15,type2:t>>4,word:w,operands});
        pos=end;
    }
    Ok(out)
}
#[derive(Debug, PartialEq, Eq)]
pub struct CodeEntry {
    pub name_address: u64,
    pub address: u64,
    pub length: u32,
    pub locals: u16,
    pub args: u16,
    pub entry_offset: u32,
}
pub fn code_entries(form:&Form, r:&mut (impl Read+Seek))->io::Result<Vec<CodeEntry>> {
    if form.bytecode!=17 {return Err(invalid("requires bytecode 17"));}
    let c=form.chunk(b"CODE").ok_or_else(||invalid("CODE missing"))?;
    let count=form.pointer_count(r,b"CODE")?.unwrap_or(0);
    if count>1_000_000 {return Err(invalid("too many CODE entries"));}
    let table_end=c.offset+4+u64::from(count)*4;
    let end=c.offset+u64::from(c.len);
    let mut entries=Vec::new();
    for i in 0..count {
        r.seek(SeekFrom::Start(c.offset+4+4*u64::from(i)))?;
        let p=u64::from(u32le(r)?);
        if p<table_end || p+20>end {return Err(invalid("CODE record outside chunk"));}
        r.seek(SeekFrom::Start(p))?;
        let name_address=u64::from(u32le(r)?);
        let length=u32le(r)?;
        let counts=u32le(r)?;
        let relative=u32le(r)? as i32;
        let entry_offset=u32le(r)?;
        let signed=(p+12) as i64+i64::from(relative);
        if signed<0 {return Err(invalid("negative CODE address"));}
        let address=signed as u64;
        if length%4!=0 || (length>0 && (address<table_end || address+u64::from(length)>end)) || entry_offset>length || entry_offset%4!=0 {
            return Err(invalid("CODE bytecode range outside chunk or unaligned"));
        }
        entries.push(CodeEntry{name_address,address,length,locals:counts as u16,args:((counts>>16) as u16)&0x7fff,entry_offset});
    }
    Ok(entries)
}
/// Original GameMaker global initializer order. GLOB stores CODE indices,
/// not FUNC symbol IDs or pointers. Nested callable entries are not initializers.
pub fn global_initializers(form:&Form,r:&mut(impl Read+Seek),entries:&[CodeEntry])->io::Result<Vec<usize>>{
    let c=form.chunk(b"GLOB").ok_or_else(||invalid("GLOB missing"))?;
    if c.len<4{return Err(invalid("GLOB header truncated"));}
    r.seek(SeekFrom::Start(c.offset))?;
    let count=u32le(r)?;
    if count>1_000_000||4+u64::from(count)*4>u64::from(c.len){return Err(invalid("GLOB count outside chunk"));}
    let mut result=Vec::with_capacity(count as usize);
    for _ in 0..count{
        let id=u32le(r)? as usize;
        let entry=entries.get(id).ok_or_else(||invalid("GLOB CODE index out of range"))?;
        if entry.entry_offset!=0||entry.args!=0||entry.length==0{return Err(invalid("invalid GLOB initializer entry"));}
        result.push(id);
    }
    Ok(result)
}
#[derive(Debug, Default)]
pub struct Audit {
    pub entries: usize, pub unique_streams: usize, pub instructions: usize,
    pub decoded_streams: usize, pub failures: usize,
    pub branches: usize, pub valid_branches: usize, pub invalid_branches: usize, pub context_exits: usize,
    pub extended: BTreeMap<i16,usize>,
    pub opcodes: BTreeMap<u8,usize>, pub errors: BTreeMap<String,usize>,
}
pub fn audit(form:&Form,r:&mut (impl Read+Seek))->io::Result<Audit>{
    let entries=code_entries(form,r)?;
    let mut a=Audit{entries:entries.len(),..Default::default()};
    let mut seen=BTreeSet::new();
    for e in entries {
        if e.length==0 || !seen.insert((e.address,e.length)){continue;}
        a.unique_streams+=1;
        if e.length>16*1024*1024 {return Err(invalid("CODE stream above 16 MiB limit"));}
        let mut data=vec![0;e.length as usize];
        r.seek(SeekFrom::Start(e.address))?; r.read_exact(&mut data)?;
        match decode(&data){
            Ok(inst)=>{a.decoded_streams+=1;a.instructions+=inst.len();let b=crate::control_flow::audit(&inst,data.len()); a.branches+=b.branches; a.valid_branches+=b.valid; a.invalid_branches+=b.invalid; a.context_exits+=b.context_exit; for x in inst{*a.opcodes.entry(x.opcode).or_default()+=1; if x.opcode==0xff {*a.extended.entry(x.word as u16 as i16).or_default()+=1;}}},
            Err(err)=>{a.failures+=1;let key=err.to_string(); if a.errors.len()<32 || a.errors.contains_key(&key){*a.errors.entry(key).or_default()+=1;}}
        }
    }
    Ok(a)
}
#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;
    fn stream(words:&[u32])->Vec<u8>{words.iter().flat_map(|x|x.to_le_bytes()).collect()}
    #[test] fn global_initializer_order_and_bounds(){
        fn fixture(ids:&[u32],declared:u32)->Vec<u8>{
            let mut data=b"FORM\0\0\0\0".to_vec();
            data.extend_from_slice(b"GEN8");data.extend_from_slice(&4u32.to_le_bytes());data.extend_from_slice(&[0,17,0,0]);
            data.extend_from_slice(b"GLOB");data.extend_from_slice(&(4+ids.len() as u32*4).to_le_bytes());
            data.extend_from_slice(&declared.to_le_bytes());
            for i in ids{data.extend_from_slice(&i.to_le_bytes());}
            let len=(data.len()-8)as u32;data[4..8].copy_from_slice(&len.to_le_bytes());data
        }
        let mut entries:Vec<_>=(0..3).map(|_|CodeEntry{name_address:0,address:0,length:4,locals:0,args:0,entry_offset:0}).collect();
        let mut r=Cursor::new(fixture(&[2,0,1],3));let f=Form::read(&mut r).unwrap();
        assert_eq!(global_initializers(&f,&mut r,&entries).unwrap(),vec![2,0,1]);
        entries[0].entry_offset=4;
        assert!(global_initializers(&f,&mut r,&entries).is_err());
        entries[0].entry_offset=0;
        for (ids,n) in [(&[3u32][..],1),(&[0u32][..],2)]{
            let mut r=Cursor::new(fixture(ids,n));let f=Form::read(&mut r).unwrap();
            assert!(global_initializers(&f,&mut r,&entries).is_err());
        }
    }
    #[test] fn mixed_widths(){
        let x=decode(&stream(&[0x840f_fffe,0xc000_0000,0,0,0xd900_0002,7,0x9c00_0000])).unwrap();
        assert_eq!(x.iter().map(|i|i.offset).collect::<Vec<_>>(),vec![0,4,16,24]);
        assert_eq!(x[0].word as u16 as i16,-2);
        assert_eq!(x[1].operands.len(),2);
    }
    #[test] fn unknown_opcode(){assert!(decode(&stream(&[0x0100_0000])).is_err());}
    #[test] fn truncated_call(){assert!(decode(&stream(&[0xd900_0000])).is_err());}
    #[test] fn extended_width(){assert_eq!(decode(&stream(&[0xff02_fff0,42])).unwrap()[0].operands,vec![42]);}
    #[test] fn unaligned(){assert!(decode(&[0,0]).is_err());}
    #[test] fn code_entry_relative_address(){
        let mut data=Vec::new();
        data.extend_from_slice(b"FORM");data.extend_from_slice(&52u32.to_le_bytes());
        data.extend_from_slice(b"GEN8");data.extend_from_slice(&4u32.to_le_bytes());data.extend_from_slice(&[0,17,0,0]);
        data.extend_from_slice(b"CODE");data.extend_from_slice(&32u32.to_le_bytes());
        // CODE payload at 28: pointer table, bytecode at 36, record at 40.
        data.extend_from_slice(&stream(&[1,40,0x9d00_0000,0,4,0,(-16i32) as u32,0]));
        let mut r=Cursor::new(data);let f=Form::read(&mut r).unwrap();
        let e=code_entries(&f,&mut r).unwrap();assert_eq!(e[0].address,36);
        let a=audit(&f,&mut r).unwrap();assert_eq!((a.entries,a.decoded_streams,a.instructions,a.failures),(1,1,1,0));
    }
}
