//! Resolve modern GML reference chains to symbol IDs, without executing code.
use crate::{Form,invalid,u32le,bytecode::{code_entries,decode},resources::record_offsets};
use std::{io::{self,Read,Seek,SeekFrom},collections::{BTreeMap,BTreeSet}};
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Kind{Variable,Function}
#[derive(Clone,Debug)]
pub struct Symbol{pub kind:Kind,pub id:usize,pub name_address:u64,pub scope:Option<i32>,pub variable_id:Option<i32>,pub occurrences:u32,pub first:u32}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Reference{pub kind:Kind,pub symbol:usize,pub mode:u8}
#[derive(Default,Debug)]
pub struct Resolution{
    pub symbols:Vec<Symbol>,pub references:BTreeMap<u64,Reference>,
    pub argument_indices:BTreeMap<usize,usize>,
    pub argument_counts:BTreeSet<usize>,
    pub argument_arrays:BTreeSet<usize>,
    pub builtin_arguments:BTreeMap<usize,usize>,pub builtin_argument_counts:BTreeSet<usize>,
    pub try_hooks:BTreeSet<usize>,
    pub try_unhooks:BTreeSet<usize>,
    pub set_static_functions:BTreeSet<usize>,
    pub builtin_state:BTreeMap<usize,u8>,
    pub builtin_categories:BTreeMap<&'static str,usize>,
    pub argument_scope_symbols:usize,pub argument_unmapped_scopes:BTreeMap<i32,usize>,
    pub variables:usize,pub functions:usize,pub variable_refs:usize,pub function_refs:usize,
    pub terminal_name_mismatches:usize,pub unresolved_required:usize,
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
struct Operand{opcode:u8,ty:u8,value:u32}
fn scoped_variable_load(i:&crate::bytecode::Instruction,scope:i16)->bool{
    matches!(i.opcode,0x84|0xc0..=0xc3)&&i.type1==5&&i.word as u16 as i16==scope
}
fn required(op:Operand)->Option<Kind>{
    if op.opcode==0xd9{Some(Kind::Function)}
    else if op.opcode==0x45&&op.ty!=15 || (matches!(op.opcode,0x84|0xc0..=0xc3)&&op.ty==5){Some(Kind::Variable)}
    else{None}
}
fn resolve_chain(sym:&Symbol,ops:&BTreeMap<u64,Operand>,out:&mut BTreeMap<u64,Reference>)->io::Result<Option<u32>>{
    if sym.occurrences==0{
        if sym.first!=u32::MAX{return Err(invalid("zero-occurrence symbol with nonempty pointer"));}
        return Ok(None);
    }
    if sym.occurrences as usize>ops.len(){return Err(invalid("symbol occurrence count exceeds instruction index"));}
    let mut address=u64::from(sym.first);
    if sym.kind==Kind::Function{address=address.checked_sub(4).ok_or_else(||invalid("function pointer underflow"))?;}
    for i in 0..sym.occurrences{
        let op=*ops.get(&address).ok_or_else(||invalid(&format!("{:?} #{} occurrence {} not at operand-bearing instruction",sym.kind,sym.id,i)))?;
        if let Some(k)=required(op){if k!=sym.kind{return Err(invalid("reference kind mismatch"));}}
        let valid=match sym.kind{
            Kind::Variable=>required(op)==Some(Kind::Variable)||matches!(op.opcode,0x84|0xc0..=0xc3)&&op.ty==2,
            Kind::Function=>op.opcode==0xd9||matches!(op.opcode,0x84|0xc0..=0xc3|0xff)&&op.ty==2,
        };
        if !valid{return Err(invalid(&format!("invalid {:?} reference opcode {:02x} type {}",sym.kind,op.opcode,op.ty)));}
        if out.insert(address,Reference{kind:sym.kind,symbol:sym.id,mode:(op.value>>24)as u8&0xf8}).is_some(){return Err(invalid("duplicate symbol reference"));}
        if i+1==sym.occurrences{return Ok(Some(op.value&0x00ff_ffff));}
        let step=op.value&0x07ff_ffff;
        if step==0||step%4!=0{return Err(invalid("invalid symbol chain displacement"));}
        address=address.checked_add(u64::from(step)).ok_or_else(||invalid("symbol chain overflow"))?;
    }
    unreachable!()
}
// Only exact canonical positional names with an explicit argument-scope instruction qualify.
// Never infer a position from the symbol ID or a user-defined name.
fn argument_index(name:&[u8])->Option<usize>{
    let s=std::str::from_utf8(name).ok()?.strip_prefix("argument")?;
    let i=s.parse::<usize>().ok()?;
    if i<16&&s==i.to_string(){Some(i)}else{None}
}
pub fn resolve(form:&Form,r:&mut(impl Read+Seek))->io::Result<Resolution>{
    if form.bytecode!=17{return Err(invalid("symbol resolver requires bytecode 17"));}
    let strings=record_offsets(form,r,b"STRG",4)?;
    let name_ids:BTreeMap<_,_>=strings.iter().enumerate().map(|(i,p)|(p+4,i as u32)).collect();
    let mut ops=BTreeMap::new();let mut seen=BTreeSet::new();let mut arg_sites=BTreeSet::new();let mut builtin_sites=BTreeSet::new();
    for e in code_entries(form,r)?{
        if e.length==0||!seen.insert((e.address,e.length)){continue;}
        if e.length>16*1024*1024{return Err(invalid("CODE stream too large"));}
        let mut bytes=vec![0;e.length as usize];r.seek(SeekFrom::Start(e.address))?;r.read_exact(&mut bytes)?;
        for x in decode(&bytes)?{
            if x.operands.len()!=1{continue;}
            let a=e.address+x.offset as u64;
            if scoped_variable_load(&x,-15){arg_sites.insert(a);}
            if scoped_variable_load(&x,-6){builtin_sites.insert(a);}
            let op=Operand{opcode:x.opcode,ty:x.type1,value:x.operands[0]};
            if let Some(old)=ops.insert(a,op){if old!=op{return Err(invalid("overlapping inconsistent instructions"));}}
        }
    }
    let mut res=Resolution::default();
    let var=form.chunk(b"VARI").ok_or_else(||invalid("VARI missing"))?;
    if var.len<12{return Err(invalid("VARI header truncated"));}
    let nv=(var.len-12)/20;
    if nv>1_000_000{return Err(invalid("VARI entry limit"));}
    r.seek(SeekFrom::Start(var.offset+12))?;
    for id in 0..nv as usize{
        res.symbols.push(Symbol{kind:Kind::Variable,id,name_address:u64::from(u32le(r)?),scope:Some(u32le(r)? as i32),variable_id:Some(u32le(r)? as i32),occurrences:u32le(r)?,first:u32le(r)?});
    }
    let func=form.chunk(b"FUNC").ok_or_else(||invalid("FUNC missing"))?;
    r.seek(SeekFrom::Start(func.offset))?;
    if func.len<4{return Err(invalid("FUNC header truncated"));}
    let nf=u32le(r)?;
    if nf>1_000_000||u64::from(nf)*12+4>u64::from(func.len){return Err(invalid("FUNC table out of bounds"));}
    for id in 0..nf as usize{
        res.symbols.push(Symbol{kind:Kind::Function,id,name_address:u64::from(u32le(r)?),scope:None,variable_id:None,occurrences:u32le(r)?,first:u32le(r)?});
    }
    res.variables=nv as usize;res.functions=nf as usize;
    for sym in &res.symbols{
        let name=*name_ids.get(&sym.name_address).ok_or_else(||invalid("symbol name not in STRG"))?;
        if let Some(end_id)=resolve_chain(sym,&ops,&mut res.references)?{
            if end_id!=name{res.terminal_name_mismatches+=1;}
        }
        match sym.kind{Kind::Variable=>res.variable_refs+=sym.occurrences as usize,Kind::Function=>res.function_refs+=sym.occurrences as usize}
    }
    // Scope on an instruction and the VARI declaration are distinct fields.
    // Resolve canonical names only for actual argument-scope references.
    let ids:BTreeSet<_>=arg_sites.iter().filter_map(|a|res.references.get(a)).filter(|r|r.kind==Kind::Variable&&r.mode==0xa0).map(|r|r.symbol).collect();
    res.argument_scope_symbols=ids.len();
    let end=form.chunk(b"STRG").ok_or_else(||invalid("STRG missing"))?.offset+u64::from(form.chunk(b"STRG").unwrap().len);
    for sym in res.symbols.iter().filter(|s|s.kind==Kind::Function){
        r.seek(SeekFrom::Start(sym.name_address-4))?;
        let len=u64::from(u32le(r)?);
        if sym.name_address+len+1>end{return Err(invalid("function name out of bounds"))}
        if len<=16{
            let mut bytes=[0u8;16];
            let name=&mut bytes[..len as usize];
            r.read_exact(name)?;
            match &*name{
                b"@@SetStatic@@"=>{res.set_static_functions.insert(sym.id);},
                b"@@try_hook@@"=>{res.try_hooks.insert(sym.id);},
                b"@@try_unhook@@"=>{res.try_unhooks.insert(sym.id);},
                _=>{}
            }
        }
    }
    for id in ids{
        let sym=res.symbols.get(id).ok_or_else(||invalid("argument symbol index out of range"))?;
        if sym.kind!=Kind::Variable||sym.id!=id{return Err(invalid("argument symbol identity mismatch"))}
        r.seek(SeekFrom::Start(sym.name_address-4))?;
        let len=u64::from(u32le(r)?);
        if sym.name_address+len+1>end{return Err(invalid("argument symbol name out of bounds"))}
        let mut matched=false;
        if len<=16{
            let mut buf=vec![0;len as usize];r.read_exact(&mut buf)?;
            if let Some(i)=argument_index(&buf){res.argument_indices.insert(id,i);matched=true;}
            else if buf==b"argument_count"{res.argument_counts.insert(id);matched=true;}
        }
        if !matched{*res.argument_unmapped_scopes.entry(sym.scope.unwrap_or(i32::MAX)).or_default()+=1;}
    }
    // Legacy argument[index] references use array-mode instructions with
    // the argument selector on the stack. Verify the canonical declaration.
    let array_ids:BTreeSet<_>=res.references.values().filter(|v|v.kind==Kind::Variable&&v.mode==0).map(|v|v.symbol).collect();
    for id in array_ids{
        let s=&res.symbols[id];
        if s.variable_id!=Some(-6)&&s.scope!=Some(-15){continue}
        r.seek(SeekFrom::Start(s.name_address-4))?;
        let len=u64::from(u32le(r)?);
        if s.name_address+len+1>end{return Err(invalid("argument array name out of bounds"))}
        if len==8{let mut name=[0u8;8];r.read_exact(&mut name)?;if &name==b"argument"{res.argument_arrays.insert(id);}}
    }
    let builtin_ids:BTreeSet<_>=builtin_sites.iter().filter_map(|a|res.references.get(a)).filter(|r|r.kind==Kind::Variable&&r.mode==0xa0).map(|r|r.symbol).collect();
    for id in builtin_ids{
        let sym=res.symbols.get(id).ok_or_else(||invalid("builtin symbol index out of range"))?;
        if sym.kind!=Kind::Variable||sym.id!=id{return Err(invalid("builtin symbol identity mismatch"))}
        r.seek(SeekFrom::Start(sym.name_address-4))?;
        let len=u64::from(u32le(r)?);
        if sym.name_address+len+1>end{return Err(invalid("builtin symbol name out of bounds"))}
        let mut category="other";
        if len<=64{
            let mut name=vec![0;len as usize];r.read_exact(&mut name)?;
            if let Some(i)=argument_index(&name){res.builtin_arguments.insert(id,i);category="positional_argument";}
            else if name==b"argument_count"{res.builtin_argument_counts.insert(id);category="argument_count";}
            else{
                // Stable indices shared with the native ABI. Only explicit
                // builtin-scope references and exact names are admitted.
                let state=match name.as_slice(){
                    b"x"=>Some(0),b"y"=>Some(1),b"id"=>Some(2),b"object_index"=>Some(3),
                    b"room"=>Some(4),b"room_width"=>Some(5),b"room_height"=>Some(6),b"room_speed"=>Some(7),
                    b"sprite_index"=>Some(8),b"image_index"=>Some(9),b"image_speed"=>Some(10),b"visible"=>Some(11),b"image_xscale"=>Some(12),b"image_yscale"=>Some(13),b"image_angle"=>Some(14),b"undefined"=>Some(15),b"current_time"=>Some(16),b"debug_mode"=>Some(17),b"game_save_id"=>Some(18),b"program_directory"=>Some(19),
                    _=>None
                };
                if let Some(v)=state{res.builtin_state.insert(id,v);}
                category=match name.as_slice(){
                b"argument"=>"argument_array",
                b"undefined"|b"noone"|b"self"|b"other"|b"global"|b"all"=>"special_value",
                b"room"|b"room_width"|b"room_height"|b"room_speed"=>"room_state",
                b"fps"|b"fps_real"|b"delta_time"|b"current_time"=>"timing",
                b"debug_mode"=>"runtime_state",
                b"game_save_id"|b"program_directory"=>"filesystem_state",
                b"mouse_x"|b"mouse_y"|b"mouse_button"|b"keyboard_key"|b"keyboard_lastkey"=>"input",
                b"x"|b"y"|b"id"|b"object_index"|b"sprite_index"|b"image_index"|b"image_speed"|b"visible"|b"image_xscale"=>"instance_state",
                _=>"other"
            };}
        }
        *res.builtin_categories.entry(category).or_default()+=1;
    }
    res.unresolved_required=ops.iter().filter(|(addr,op)|required(**op).is_some()&&!res.references.contains_key(addr)).count();
    Ok(res)
}
#[cfg(test)]mod tests{
    use super::*;
    fn sym(kind:Kind,first:u32,count:u32)->Symbol{Symbol{kind,id:3,name_address:0,scope:None,variable_id:None,occurrences:count,first}}
    #[test]fn scoped_variable_loads_include_push_and_copy_forms(){
        for opcode in [0x84,0xc0,0xc1,0xc2,0xc3]{
            let i=crate::bytecode::Instruction{offset:0,opcode,type1:5,type2:0,word:((opcode as u32)<<24)|(5<<16)|((-6i16) as u16 as u32),operands:vec![0]};
            assert!(scoped_variable_load(&i,-6));
            assert!(!scoped_variable_load(&i,-15));
        }
        let other=crate::bytecode::Instruction{offset:0,opcode:0xc0,type1:2,type2:0,word:0xc005fffa,operands:vec![0]};
        assert!(!scoped_variable_load(&other,-6));
    }
    #[test]fn canonical_argument_names(){
        assert_eq!(argument_index(b"argument0"),Some(0));assert_eq!(argument_index(b"argument15"),Some(15));
        for s in [b"argument".as_slice(),b"argument16",b"argument01",b"argument-1",b"argument_count",b"x"]{assert_eq!(argument_index(s),None)}
    }
    #[test]fn variable_chain(){
        let ops=BTreeMap::from([(100,Operand{opcode:0xc0,ty:5,value:0xa0000008}),(108,Operand{opcode:0x45,ty:5,value:0xa0000042})]);
        let mut out=BTreeMap::new();
        assert_eq!(resolve_chain(&sym(Kind::Variable,100,2),&ops,&mut out).unwrap(),Some(0x42));
        assert_eq!(out.len(),2);assert_eq!(out[&100].mode,0xa0);
    }
    #[test]fn function_operand_pointer(){
        let ops=BTreeMap::from([(100,Operand{opcode:0xd9,ty:2,value:42})]);
        assert_eq!(resolve_chain(&sym(Kind::Function,104,1),&ops,&mut BTreeMap::new()).unwrap(),Some(42));
    }
    #[test]fn rejects_cycle(){
        let ops=BTreeMap::from([(100,Operand{opcode:0xd9,ty:2,value:0}),(108,Operand{opcode:0xd9,ty:2,value:1})]);
        assert!(resolve_chain(&sym(Kind::Function,104,2),&ops,&mut BTreeMap::new()).is_err());
    }
    #[test]fn rejects_wrong_kind(){
        let ops=BTreeMap::from([(100,Operand{opcode:0xd9,ty:2,value:0})]);
        assert!(resolve_chain(&sym(Kind::Variable,100,1),&ops,&mut BTreeMap::new()).is_err());
    }
    #[test]fn empty_symbol(){
        assert_eq!(resolve_chain(&sym(Kind::Function,u32::MAX,0),&BTreeMap::new(),&mut BTreeMap::new()).unwrap(),None);
    }
}
