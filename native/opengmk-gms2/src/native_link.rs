//! Resolve original FUNC references to unambiguous CODE records.
//! Exact STRG pointer identity only; no guessing by prefix or ordinal.
//! Link audit, not a game runtime. No generated proprietary code is published.
use crate::{Form,invalid,bytecode::{self,CodeEntry},symbols::{Resolution,Kind},native_c};
use std::{collections::{BTreeMap,BTreeSet},io::{self,Read,Seek,SeekFrom}};
pub type Key=(u64,u32,usize);
fn key(e:&CodeEntry)->Key{(e.address,e.length,e.entry_offset as usize)}
/// Script declaration names are STRG identities. None reserves an ambiguous,
/// constructor or absent body so it cannot fall through to an engine builtin.
pub(crate) fn scripts(form:&Form,r:&mut(impl Read+Seek),entries:&[CodeEntry])->io::Result<BTreeMap<u64,Option<Key>>>{
    let mut declarations=BTreeMap::new();
    if form.chunk(b"SCPT").is_none(){return Ok(declarations)}
    for offset in crate::resources::record_offsets(form,r,b"SCPT",8)? {
        r.seek(SeekFrom::Start(offset))?;
        let name=u64::from(crate::u32le(r)?);
        let raw=crate::u32le(r)?;
        let target=if raw==u32::MAX {None} else {
            let e=entries.get((raw&0x7fff_ffff) as usize).ok_or_else(||invalid("SCPT code index outside CODE"))?;
            (raw>>31==0&&e.entry_offset<e.length).then(||key(e))
        };
        declarations.entry(name).and_modify(|old|{if *old!=target{*old=None}}).or_insert(target);
    }
    Ok(declarations)
}
fn resolve_targets(entries:&[CodeEntry],symbols:&Resolution,scripts:&BTreeMap<u64,Option<Key>>)->(BTreeMap<usize,Key>,usize){
    let mut names=BTreeMap::<u64,BTreeSet<Key>>::new();
    for e in entries{if e.entry_offset<e.length{names.entry(e.name_address).or_default().insert(key(e));}}
    let mut targets=BTreeMap::new();let mut ambiguous=0;
    for s in &symbols.symbols{
        if s.kind!=Kind::Function{continue}
        let direct=names.get(&s.name_address);
        if let Some(declaration)=scripts.get(&s.name_address) {
            if let Some(k)=declaration.filter(|k|direct.is_none_or(|set|set.len()==1&&set.contains(k))){
                targets.insert(s.id,k);
            }else{ambiguous+=1}
        }else if let Some(n)=direct{
            if n.len()==1{targets.insert(s.id,*n.iter().next().unwrap());}
            else{ambiguous+=1;}
        }
    }(targets,ambiguous)
}
pub fn mapping(entries:&[CodeEntry],symbols:&Resolution)->(BTreeMap<usize,Key>,usize){
    resolve_targets(entries,symbols,&BTreeMap::new())
}
pub fn mapping_from_form(form:&Form,r:&mut(impl Read+Seek),entries:&[CodeEntry],symbols:&Resolution)->io::Result<(BTreeMap<usize,Key>,usize)>{
    Ok(resolve_targets(entries,symbols,&scripts(form,r,entries)?))
}
#[derive(Default,Debug)]pub struct Audit{
    pub exact_targets:usize,pub ambiguous_targets:usize,pub direct_sites:usize,
    pub matched_sites:usize,pub compiled_targets:usize,pub compiled_callers:usize,
    pub compiled_edges:usize,pub closed_candidates:usize,pub closed_callers:usize,
}
/// Dependencies extracted only from statically emitted, reachable z_call sites.
/// The emitter itself validates stack depths and rejects unsupported IR.
pub fn calls(source:&str)->io::Result<BTreeSet<usize>>{
    source.match_indices("z_call(ctx,").map(|(p,_)|{
        let s=&source[p+"z_call(ctx,".len()..];
        s.split(',').next().unwrap_or("").parse().map_err(|_|invalid("invalid emitted call dependency"))
    }).collect()
}
/// Parse the compiler's fixed direct-call emission, including supplied arity.
pub fn call_sites(source:&str)->io::Result<BTreeSet<(usize,usize)>>{
    source.match_indices("z_call(ctx,").map(|(p,_)|{
        let s=&source[p+"z_call(ctx,".len()..];let mut parts=s.split(',');
        let id=parts.next().unwrap_or("").parse().map_err(|_|invalid("invalid emitted call ID"))?;
        let stack=parts.next().unwrap_or("");
        if !stack.starts_with("&v[")||!stack.ends_with(']'){return Err(invalid("invalid emitted call stack"))}
        let n=parts.next().unwrap_or("").parse().map_err(|_|invalid("invalid emitted call arity"))?;
        Ok((id,n))
    }).collect()
}
/// Indirect call targets cannot be proven from the direct-call registry.
pub fn has_dynamic_calls(source:&str)->bool{source.contains("z_call_dynamic(ctx,")}
/// A function using argument[] or argument_count accepts caller-supplied arity
/// independently of the formal parameter count in its CODE entry.
pub fn has_variadic_arguments(source:&str)->bool{
    source.contains("z_argument_array_load(ctx,")||source.contains("ctx->arg_count")
}
pub fn accepts_arity(declared:Option<usize>,variadic:bool,supplied:usize)->bool{
    declared==Some(supplied)||(variadic&&supplied<=64)
}
/// Greatest fixed-point dependency closure. Unlike a leaf-first closure, this
/// admits mutually recursive native functions when every edge resolves to an
/// eligible target or an arity-checked builtin. Runtime call-depth and fuel
/// guards bound recursion; unknown targets and dynamic calls stay excluded.
pub fn recursive_closure(
    compiled:&BTreeMap<Key,BTreeSet<(usize,usize)>>,
    targets:&BTreeMap<usize,Key>,
    eligible:&BTreeSet<Key>,
    builtin_accepts:impl Fn(usize,usize)->bool,
    target_accepts:impl Fn(&Key,usize)->bool,
)->BTreeSet<Key>{
    let mut closed=eligible.clone();
    loop{
        let blocked:Vec<Key>=closed.iter().filter(|key|{
            compiled.get(*key).map_or(true,|deps|deps.iter().any(|(symbol,n)|{
                !builtin_accepts(*symbol,*n)&&!targets.get(symbol).is_some_and(|target|{
                    closed.contains(target)&&target_accepts(target,*n)
                })
            }))
        }).copied().collect();
        if blocked.is_empty(){break}
        for key in blocked{closed.remove(&key);}
    }
    closed
}
pub fn audit(form:&Form,r:&mut(impl Read+Seek),symbols:&Resolution)->io::Result<Audit>{
    let entries=bytecode::code_entries(form,r)?;
    let (targets,ambiguous)=mapping_from_form(form,r,&entries,symbols)?;
    let mut a=Audit{exact_targets:targets.len(),ambiguous_targets:ambiguous,..Default::default()};
    let mut groups=BTreeMap::<(u64,u32),BTreeSet<usize>>::new();
    for e in &entries{if e.length>0{groups.entry((e.address,e.length)).or_default().insert(e.entry_offset as usize);}}
    let mut compiled=BTreeMap::<Key,BTreeSet<usize>>::new();let mut indirect=BTreeSet::<Key>::new();
    for ((addr,len),offsets) in groups{
        if len>16*1024*1024{return Err(invalid("link stream too large"))}
        let mut buf=vec![0;len as usize];r.seek(SeekFrom::Start(addr))?;r.read_exact(&mut buf)?;
        let ins=bytecode::decode(&buf)?;
        for i in &ins{if i.opcode==0xd9{
            a.direct_sites+=1;
            if let Some(s)=symbols.references.get(&(addr+i.offset as u64)){if targets.contains_key(&s.symbol){a.matched_sites+=1;}}
        }}
        for &off in &offsets{
            if let Ok((src,_))=native_c::emit_at(&ins,addr,symbols,"zero_link_candidate",off,&offsets){
                let key=(addr,len,off);if has_dynamic_calls(&src){indirect.insert(key);}compiled.insert(key,calls(&src)?);
            }
        }
    }
    a.compiled_targets=targets.values().filter(|k|compiled.contains_key(k)).count();
    for deps in compiled.values(){
        if !deps.is_empty(){a.compiled_callers+=1;}
        a.compiled_edges+=deps.iter().filter(|s|targets.get(s).is_some_and(|k|compiled.contains_key(k))).count();
    }
    // Conservative fixed point: only acyclic dependency closures whose leaves
    // are compilable. Recursion, unknown builtins and missing targets excluded.
    let mut closed:BTreeSet<Key>=compiled.iter().filter(|(k,d)|!indirect.contains(*k)&&d.is_empty()).map(|(k,_)|*k).collect();
    loop{
        let add:Vec<_>=compiled.iter().filter(|(k,d)|!closed.contains(k)&&!indirect.contains(*k)&&d.iter().all(|s|targets.get(s).is_some_and(|t|closed.contains(t)))).map(|(k,_)|*k).collect();
        if add.is_empty(){break}
        closed.extend(add);
    }
    a.closed_candidates=closed.len();
    a.closed_callers=closed.iter().filter(|k|!compiled[*k].is_empty()).count();
    Ok(a)
}
#[cfg(test)]mod tests{
    use super::*;use crate::symbols::Symbol;
    fn entry(name:u64,off:u32)->CodeEntry{CodeEntry{name_address:name,address:100,length:40,locals:0,args:0,entry_offset:off}}
    fn symbol(id:usize,name:u64)->Symbol{Symbol{kind:Kind::Function,id,name_address:name,scope:None,variable_id:None,occurrences:0,first:u32::MAX}}
    #[test]fn exact_identity_and_ambiguity(){
        let s=Resolution{symbols:vec![symbol(1,7),symbol(2,8),symbol(3,9)],..Default::default()};
        let (m,a)=mapping(&[entry(7,0),entry(7,0),entry(8,4),entry(8,8)],&s);
        assert_eq!(m,BTreeMap::from([(1,(100,40,0))]));assert_eq!(a,1);
    }
    #[test]fn script_alias_uses_serialized_target_and_rejects_conflicting_names(){
        let entries=[entry(10,0),entry(20,4)];
        let syms=Resolution{symbols:vec![symbol(1,30),symbol(2,10),symbol(3,40)],..Default::default()};
        let declarations=BTreeMap::from([(30,Some(key(&entries[1]))),(10,Some(key(&entries[1]))),(40,None)]);
        let (m,a)=resolve_targets(&entries,&syms,&declarations);
        assert_eq!(m,BTreeMap::from([(1,key(&entries[1]))]));assert_eq!(a,2);
    }
    #[test]fn variadic_arity_is_explicit_and_bounded(){
        assert!(has_variadic_arguments("z_argument_array_load(ctx,v[0],v[1],&v[0])"));
        assert!(has_variadic_arguments("v[0]=z_i32((int32_t)ctx->arg_count)"));
        assert!(!has_variadic_arguments("z_arg(ctx,2,&v[0])"));
        assert!(accepts_arity(Some(0),true,6));
        assert!(accepts_arity(Some(2),true,2));
        assert!(accepts_arity(Some(0),true,64));
        assert!(!accepts_arity(Some(0),true,65));
        assert!(!accepts_arity(Some(0),false,6));
    }
    #[test]fn recursive_closure_accepts_self_and_mutual_recursion_but_prunes_unresolved_edges(){
        let a=(10,1,0);let b=(20,1,0);let c=(30,1,0);let d=(40,1,0);let e=(50,1,0);
        let compiled=BTreeMap::from([
            (a,BTreeSet::from([(1,0)])),
            (b,BTreeSet::from([(0,0)])),
            (c,BTreeSet::from([(2,1)])),
            (d,BTreeSet::from([(99,0)])),
            (e,BTreeSet::from([(3,0)])),
        ]);
        let targets=BTreeMap::from([(0,a),(1,b),(2,c),(3,d)]);
        let eligible=BTreeSet::from([a,b,c,d,e]);
        let closed=recursive_closure(&compiled,&targets,&eligible,|_,_|false,|_,_|true);
        assert_eq!(closed,BTreeSet::from([a,b,c]));
    }
    #[test]fn recursive_closure_checks_arity_and_builtin_edges(){
        let a=(10,1,0);let b=(20,1,0);let c=(30,1,0);
        let compiled=BTreeMap::from([
            (a,BTreeSet::from([(1,1)])),
            (b,BTreeSet::from([(0,2)])),
            (c,BTreeSet::from([(99,2)])),
        ]);
        let targets=BTreeMap::from([(0,a),(1,b)]);
        let eligible=BTreeSet::from([a,b,c]);
        let closed=recursive_closure(&compiled,&targets,&eligible,|s,n|s==99&&n==2,|_,n|n==1);
        assert_eq!(closed,BTreeSet::from([c]));
    }
    #[test]fn reachable_call_dependencies(){
        assert_eq!(calls("if(!z_call(ctx,3,&v[0],0,&v[0]))return 0;\nif(!z_call(ctx,42,&v[0],2,&v[0]))return 0;").unwrap(),BTreeSet::from([3,42]));
        assert_eq!(call_sites("if(!z_call(ctx,3,&v[0],0,&v[0]))return 0;\nif(!z_call(ctx,42,&v[0],2,&v[0]))return 0;").unwrap(),BTreeSet::from([(3,0),(42,2)]));
    }
}
