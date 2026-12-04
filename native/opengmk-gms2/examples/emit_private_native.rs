//! Private build verification: emit only accepted native entry points into a local file.
//! Never publish generated proprietary game code or binaries. Optional private test harness covers only isolated literal returns and empty exits.
use std::{collections::{BTreeMap,BTreeSet},env,fs::File,io::{self,BufReader,BufWriter,Read,Seek,SeekFrom,Write}};
use zero_gms2_format::{Form,bytecode,symbols,native_c};
// Independent narrow oracle on raw instructions, deliberately not a VM.
fn expected(ins:&[bytecode::Instruction],entry:usize,base:u64,symbols:&symbols::Resolution)->Option<(&'static str,u64)>{
    let start=ins.iter().position(|i|i.offset==entry)?;
    let tail=&ins[start..];
    let first=tail.first()?;
    if first.opcode==0x9d{return Some(("Z_UNDEFINED",0));}
    if symbols.references.contains_key(&(base+first.offset as u64)){return None;}
    let (tag,bits)=match (first.opcode,first.type1,first.operands.as_slice()){
        (0x84|0xc0,15,[])=>("Z_I32",first.word as u16 as i16 as i32 as u32 as u64),
        (0xc0,2,[v])=>("Z_I32",u64::from(*v)),
        (0xc0,3,[lo,hi])=>("Z_I64",u64::from(*lo)|(u64::from(*hi)<<32)),
        (0xc0,0,[lo,hi])=>("Z_REAL",u64::from(*lo)|(u64::from(*hi)<<32)),
        (0xc0,6,[v])=>("Z_STRING",u64::from(*v)),
        _=>return None
    };
    let mut n=1;
    if tail.get(n).is_some_and(|i|i.opcode==0x07&&i.type2==5){n+=1;}
    if tail.get(n)?.opcode!=0x9c{return None;}
    Some((tag,bits))
}
fn main()->io::Result<()>{
    let mut args=env::args_os().skip(1);
    let input=args.next().ok_or_else(||io::Error::new(io::ErrorKind::InvalidInput,"input path missing"))?;
    let output=args.next().ok_or_else(||io::Error::new(io::ErrorKind::InvalidInput,"output path missing"))?;
    let harness=args.next();
    let mut cases=Vec::new();
    let mut r=BufReader::new(File::open(input)?);
    let form=Form::read(&mut r)?;
    let symbols=symbols::resolve(&form,&mut r)?;
    if symbols.unresolved_required!=0{return Err(io::Error::new(io::ErrorKind::InvalidData,"unresolved references"));}
    let mut groups=BTreeMap::<(u64,u32),BTreeSet<usize>>::new();
    for e in bytecode::code_entries(&form,&mut r)?{
        if e.length>0{groups.entry((e.address,e.length)).or_default().insert(e.entry_offset as usize);}
    }
    let mut out=BufWriter::new(File::options().write(true).create_new(true).open(output)?);
    writeln!(out,"#include \"zero_native_runtime.h\"")?;
    let mut count=0usize;let mut instructions=0usize;
    for ((addr,len),entries) in groups{
        if len>16*1024*1024{return Err(io::Error::new(io::ErrorKind::InvalidData,"stream too large"));}
        let mut data=vec![0;len as usize];r.seek(SeekFrom::Start(addr))?;r.read_exact(&mut data)?;
        let ins=bytecode::decode(&data)?;
        for &entry in &entries{
            let name=format!("zero_game_entry_{count}");
            if let Ok((source,n))=native_c::emit_at(&ins,addr,&symbols,&name,entry,&entries){
                out.write_all(source.as_bytes())?;
                if let Some((tag,bits))=expected(&ins,entry,addr,&symbols){
                    cases.push((name,tag,bits));
                }
                count+=1;instructions+=n;
            }
        }
    }
    out.flush()?;
    if let Some(path)=harness{
        let mut h=BufWriter::new(File::options().write(true).create_new(true).open(path)?);
        writeln!(h,"#include \"zero_native_runtime.h\"\n#include <stdio.h>")?;
        for (name,_,_) in &cases{writeln!(h,"extern int {name}(ZContext *,ZValue *);")?;}
        writeln!(h,"static uint64_t bits(ZValue v) {{ switch(v.tag) {{ case Z_I32: return (uint32_t)v.v.i; case Z_I64: return (uint64_t)v.v.l; case Z_REAL: {{uint64_t b;memcpy(&b,&v.v.d,8);return b;}} case Z_STRING: return v.v.str; default: return 0; }} }}")?;
        writeln!(h,"int main(void) {{ unsigned passed=0, failed=0, literal=0; ZContext c={{0}}; ZValue v;")?;
        for (name,tag,bits) in &cases{
            writeln!(h,"v=z_undefined(); if({name}(&c,&v)&&v.tag=={tag}&&bits(v)==UINT64_C({bits})){{passed++;{}}}else failed++;",if *tag=="Z_UNDEFINED"{""}else{"literal++;"})?;
        }
        writeln!(h,"printf(\"Private original-entry ARM64 execution: passed=%u failed=%u literal_returns=%u\\n\",passed,failed,literal); return failed||!passed; }}")?;
        h.flush()?;
        println!("private isolated test cases: total={}",cases.len());
    }
    if count==0{return Err(io::Error::new(io::ErrorKind::InvalidData,"no accepted entries"));}
    println!("private native emission: functions={count} reachable_instructions={instructions}");
    Ok(())
}
