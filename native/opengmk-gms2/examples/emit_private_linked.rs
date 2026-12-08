//! Private link execution diagnostic. No emitted game code is published.
use std::{collections::{BTreeMap,BTreeSet},env,fs::File,io::{self,BufReader,BufWriter,Read,Seek,SeekFrom,Write}};
use zero_gms2_format::{Form,bytecode,symbols,native_c,native_builtins,native_link::{self,Key}};
struct Candidate{src:String,deps:BTreeSet<(usize,usize)>,id:usize,indirect:bool,variadic:bool}
fn symbol_name(r:&mut(impl Read+Seek),symbol:&symbols::Symbol)->io::Result<String>{
    r.seek(SeekFrom::Start(symbol.name_address-4))?;
    let mut length=[0u8;4];r.read_exact(&mut length)?;
    let length=u32::from_le_bytes(length) as usize;
    if length>128{return Ok(format!("<name-length-{length}>"))}
    let mut bytes=vec![0;length];r.read_exact(&mut bytes)?;
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}
fn main()->io::Result<()>{
    let mut args=env::args_os().skip(1);
    let mut r=BufReader::new(File::open(args.next().ok_or_else(||io::Error::other("input required"))?)?);
    let path=args.next().ok_or_else(||io::Error::other("output required"))?;
    let form=Form::read(&mut r)?;
    let sym=symbols::resolve(&form,&mut r)?;
    if sym.unresolved_required!=0{return Err(io::Error::other("unresolved symbols"))}
    for decl in &sym.symbols {
        if decl.kind==symbols::Kind::Function {
            let name=symbol_name(&mut r,decl)?;
            let hash=name.bytes().fold(2166136261u32,|h,b|(h^u32::from(b)).wrapping_mul(16777619));
            println!("function lookup {} {hash:08x}",decl.id);
        }
    }
    let entries=bytecode::code_entries(&form,&mut r)?;
    let global_initializers=bytecode::global_initializers(&form,&mut r,&entries)?;
    // Classify unresolved startup FUNC references against the imported tables.
    let wanted=sym.symbols.iter().find(|d|d.kind==symbols::Kind::Function&&d.id==7797).ok_or_else(||io::Error::other("missing probe function"))?;
    let target_name=symbol_name(&mut r,wanted)?;
    let mut aliases=Vec::new();
    for (index,e) in entries.iter().enumerate() {
        let mut label=wanted.clone();label.name_address=e.name_address;
        let n=symbol_name(&mut r,&label)?;
        if n==target_name||n.strip_prefix("gml_Script_")==Some(target_name.as_str()) {aliases.push((index,n==target_name,e.length,e.entry_offset));}
    }
    println!("native startup unresolved symbol: id={} alias_entries={aliases:?} name_length={} name_ptr={}",wanted.id,target_name.len(),wanted.name_address);
    let (targets,_)=native_link::mapping_from_form(&form,&mut r,&entries,&sym)?;
    // Code-entry names identify private game functions. Anything outside this set
    // is an engine/external callable; only those names may appear in diagnostics.
    let object_table=zero_gms2_format::objects::read(&form,&mut r)?;
    let builtins=native_builtins::resolve(&form,&mut r,&entries,&sym)?;
    let global_names=native_builtins::global_name_slots(&form,&mut r,&sym)?;
    let instance_names=native_builtins::instance_name_slots(&form,&mut r,&sym)?;
    let static_names=native_builtins::static_name_slots(&form,&mut r,&sym)?;
    let public_names=native_builtins::public_engine_names(&form,&mut r,&entries,&sym)?;
    let mut arity=BTreeMap::<Key,BTreeSet<u16>>::new();
    let mut groups=BTreeMap::<(u64,u32),BTreeSet<usize>>::new();
    for e in &entries{if e.length>0{
        groups.entry((e.address,e.length)).or_default().insert(e.entry_offset as usize);
        arity.entry((e.address,e.length,e.entry_offset as usize)).or_default().insert(e.args);
    }}
    let mut compiled=BTreeMap::<Key,Candidate>::new();
    let mut rejected=BTreeMap::<Key,String>::new();
    for ((addr,len),offsets) in groups{
        if len>16*1024*1024{return Err(io::Error::other("stream limit"))}
        let mut data=vec![0;len as usize];r.seek(SeekFrom::Start(addr))?;r.read_exact(&mut data)?;
        let ins=bytecode::decode(&data)?;
        for &off in &offsets{
            let id=compiled.len();
            let key=(addr,len,off);
            match native_c::emit_at(&ins,addr,&sym,&format!("entry_{id}"),off,&offsets){
                Ok((src,_))=>{
                    let deps=native_link::call_sites(&src)?;
                    let indirect=native_link::has_dynamic_calls(&src)||deps.iter().any(|(s,_)|builtins.get(s).is_some_and(|b|b.c_name=="z_builtin_new_object"));
                    let variadic=native_link::has_variadic_arguments(&src);
                    compiled.insert(key,Candidate{src,deps,id,indirect,variadic});
                }
                Err(e)=>{rejected.insert(key,e.to_string());}
            }
        }
    }
    let arity_of=|k:&Key|arity.get(k).filter(|a|a.len()==1).and_then(|a|a.iter().next().copied()).map(usize::from).filter(|n|*n<=16);
    let accepts_arity=|k:&Key,n:usize|native_link::accepts_arity(arity_of(k),compiled.get(k).is_some_and(|c|c.variadic),n);
    let eligible:BTreeSet<Key>=compiled.iter()
        .filter(|(k,c)|(arity_of(k).is_some()||c.variadic)&&!c.indirect)
        .map(|(k,_)|*k).collect();
    let dependencies:BTreeMap<Key,BTreeSet<(usize,usize)>>=compiled.iter()
        .map(|(k,c)|(*k,c.deps.clone())).collect();
    // Recursive calls are valid registry edges: z_call enforces a 128-frame
    // depth cap and every generated instruction consumes the shared fuel budget.
    // Only statically compiled targets with verified arity and registered
    // builtin calls are admitted; unresolved and indirect edges are pruned.
    let closed=native_link::recursive_closure(
        &dependencies,&targets,&eligible,
        |symbol,n|builtins.get(&symbol).is_some_and(|b|b.accepts(n)),
        |target,n|accepts_arity(target,n),
    );
    let roots:Vec<_>=closed.iter().filter(|k|!compiled[*k].deps.is_empty()).copied().collect();
    // event_inherited is context-sensitive: it must not enter the generic
    // callable closure. Admit it only for a specific object/event whose
    // inherited handler, if present, is also fully linked.
    let inherited_symbols:BTreeSet<usize>=public_names.iter().filter(|(_,n)|**n=="event_inherited").map(|(s,_)|*s).collect();
    let key_for=|id:usize|->io::Result<Key>{
        let e=entries.get(id).ok_or_else(||io::Error::other("event code index"))?;
        Ok((e.address,e.length,e.entry_offset as usize))
    };
    let mut plans=BTreeMap::<(usize,u32,u32),(Vec<Key>,bool)>::new();
    for (owner,o) in object_table.records.iter().enumerate(){
        for (&(kind,sub),ids) in &o.events{
            if ids.is_empty(){continue}
            let keys=ids.iter().map(|id|key_for(*id)).collect::<io::Result<Vec<_>>>()?;
            let mut inherits=false;
            let eligible=keys.iter().all(|k|accepts_arity(k,0)&&compiled.get(k).is_some_and(|c|!c.indirect&&c.deps.iter().all(|(s,n)|{
                if inherited_symbols.contains(s){inherits=true;return *n==0}
                builtins.get(s).is_some_and(|b|b.accepts(*n))||targets.get(s).is_some_and(|t|closed.contains(t)&&accepts_arity(t,*n))
            })));
            if eligible{plans.insert((owner,kind,sub),(keys,inherits));}
        }
    }
    let mut event_ready=BTreeSet::<(usize,u32,u32)>::new();
    loop{
        let add:Vec<_>=plans.iter().filter(|(key,(_,inherits))|{
            let (owner,kind,sub)=**key;
            !event_ready.contains(key)&&(!*inherits||zero_gms2_format::objects::inherited(&object_table.records,owner,(kind,sub)).is_none_or(|(p,_)|event_ready.contains(&(p,kind,sub))))
        }).map(|(key,_)|*key).collect();
        if add.is_empty(){break}
        event_ready.extend(add);
    }
    // Resolve each placed object's effective phase handler once. Explicit
    // unlinked overrides must not silently fall through to a linked parent.
    let phases=[(0u32,0u32),(3,1),(3,0),(3,2),(8,0)];
    let rooms=zero_gms2_format::rooms::read(&form,&mut r)?;
    let sprite_names=zero_gms2_format::resources::sprite_name_ids(&form,&mut r)?;
    let sprite_count=sprite_names.len();
    let mut phase_owners=BTreeMap::new();
    for (obj,o) in object_table.records.iter().enumerate(){
        for &(kind,sub) in &phases{
            let event=(kind,sub);
            let owner=if o.events.get(&event).is_some_and(|v|!v.is_empty()){Some(obj)}
                else{zero_gms2_format::objects::inherited(&object_table.records,obj,event).map(|(p,_)|p)};
            phase_owners.insert((obj,kind,sub),owner);
        }
    }
    // Each category: missing explicit event, linked, present but blocked.
    // Draw without explicit handler is NOT evidence that default drawing works.
    let mut phase_counts=BTreeMap::<(u32,u32),[usize;3]>::new();
    let mut samples=BTreeMap::<(usize,u32,u32),u32>::new();
    let mut admitted=0usize;
    for room in &rooms{
        for (i,status) in room.instances.iter().zip(zero_gms2_format::rooms::admissions(room)){
            if status!=zero_gms2_format::rooms::Admission::Ready{continue}
            let obj=i.object.ok_or_else(||io::Error::other("admitted missing object"))?;
            admitted+=1;
            for &(kind,sub) in &phases{
                let owner=phase_owners[&(obj,kind,sub)];
                let category=match owner{
                    None=>0,
                    Some(p) if event_ready.contains(&(p,kind,sub))=>1,
                    Some(_)=>2,
                };
                phase_counts.entry((kind,sub)).or_default()[category]+=1;
                if category==1{samples.entry((obj,kind,sub)).or_insert(i.id);}
            }
        }
    }
    for &(kind,sub) in &phases{
        let [absent,linked,blocked]=phase_counts.get(&(kind,sub)).copied().unwrap_or_default();
        if absent+linked+blocked!=admitted{return Err(io::Error::other("phase coverage mismatch"))}
        println!("private placed phase: kind={kind} subtype={sub} admitted={admitted} no_explicit={absent} linked={linked} blocked={blocked}");
    }
    println!("private supported builtin state symbols: {}",sym.builtin_state.len());
    // Prioritize real startup room blockers without emitting private code or names.
    let startup_index=zero_gms2_format::rooms::startup_index(&form,&mut r,rooms.len())?;
    {
        let room=&rooms[startup_index];
        println!("private GEN8 startup: room={startup_index} placements={} room_creation_code={:?}",room.instances.len(),room.creation_code);
        for (i,status) in room.instances.iter().zip(zero_gms2_format::rooms::admissions(room)){
            if status!=zero_gms2_format::rooms::Admission::Ready{continue}
            let obj=i.object.ok_or_else(||io::Error::other("startup object missing"))?;
            for &(kind,sub) in &phases{
                let Some(owner)=phase_owners[&(obj,kind,sub)] else{continue};
                if event_ready.contains(&(owner,kind,sub)){continue}
                let ids=&object_table.records[owner].events[&(kind,sub)];
                for id in ids{
                    let key=key_for(*id)?;
                    let mut missing=BTreeMap::<&str,usize>::new();
                    let mut missing_detail=BTreeSet::<(usize,usize,&str)>::new();
                    let mut external_names=BTreeSet::<String>::new();
                    if let Some(candidate)=compiled.get(&key){
                        for (symbol,n) in &candidate.deps{
                            if builtins.get(symbol).is_some_and(|b|b.accepts(*n))||targets.get(symbol).is_some_and(|t|closed.contains(t)&&accepts_arity(t,*n)){continue}
                            let label=public_names.get(symbol).copied().unwrap_or("unclassified_or_private");
                            *missing.entry(label).or_default()+=1;
                            let reason=if let Some(t)=targets.get(symbol){if !compiled.contains_key(t){"target_not_compiled"}else if !accepts_arity(t,*n){"target_arity"}else{"target_dependencies"}}else{"unregistered_engine_or_external"};
                            missing_detail.insert((*symbol,*n,reason));
                            if reason=="unregistered_engine_or_external"{
                                // FUNC IDs are independent of VARI IDs. Never index the
                                // combined vector by FUNC ID, and log only public names.
                                if let Some(name)=public_names.get(symbol){
                                    external_names.insert(format!("{symbol}:{name}({n})"));
                                }else{
                                    external_names.insert(format!("{symbol}:unclassified({n})"));
                                }
                            }
                            if let Some(t)=targets.get(symbol){
                                let target_entries:Vec<_>=entries.iter().enumerate().filter(|(_,e)|(e.address,e.length,e.entry_offset as usize)==*t).map(|(idx,_)|idx).collect();
                                let mut target_builtin_fields=BTreeSet::<String>::new();
                                for &target_id in &target_entries{
                                    let target_entry=&entries[target_id];
                                    let mut target_bytes=vec![0;target_entry.length as usize];
                                    r.seek(SeekFrom::Start(target_entry.address))?;r.read_exact(&mut target_bytes)?;
                                    for target_ins in bytecode::decode(&target_bytes)?{
                                        if target_ins.offset<target_entry.entry_offset as usize{continue}
                                        let target_scope=target_ins.word as u16 as i16;
                                        let variable_access=(matches!(target_ins.opcode,0x84|0xc0..=0xc3)&&target_ins.type1==5)||(target_ins.opcode==0x45&&target_ins.type1!=15);
                                        if variable_access&&target_scope==-6{
                                            if let Some(reference)=sym.references.get(&(target_entry.address+target_ins.offset as u64)){
                                                if reference.kind==symbols::Kind::Variable{
                                                    if let Some(decl)=sym.symbols.get(reference.symbol){
                                                        target_builtin_fields.insert(format!("{}:{}:decl_scope={:?}:variable_id={:?}",reference.symbol,symbol_name(&mut r,decl)?,decl.scope,decl.variable_id));
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                                if !target_builtin_fields.is_empty(){
                                    println!("private startup target builtin-scope fields: caller={id} symbol={symbol} fields={target_builtin_fields:?}");
                                }
                                if arity_of(t)!=Some(*n){
                                    if let Some(target)=compiled.get(t){
                                        println!("private startup arity evidence: symbol={symbol} supplied_args={n} declared_args={:?} reads_indexed_argument={} reads_positional_argument={} reads_arg_count={} indirect={}",arity_of(t),target.src.contains("z_argument_array_load("),target.src.contains("z_arg("),target.src.contains("ctx->arg_count"),target.indirect);
                                    }
                                }
                                println!("private startup target blocker: caller={id} symbol={symbol} supplied_args={n} code_indices={target_entries:?} expected_args={:?} compile_rejection={:?}",arity_of(t),rejected.get(t));
                            }
                        }
                    }
                    let mut builtin_fields=BTreeSet::<String>::new();
                    let mut builtin_meta=BTreeSet::<String>::new();
                    let mut access_counts=BTreeMap::<(usize,i16,&str),usize>::new();
                    {
                        if let Some(entry)=entries.get(*id){
                            let mut bytes=vec![0;entry.length as usize];
                            r.seek(SeekFrom::Start(entry.address))?;r.read_exact(&mut bytes)?;
                            for ins in bytecode::decode(&bytes)?{
                                if ins.offset < entry.entry_offset as usize{continue;}
                                let scope=ins.word as u16 as i16;
                                let access=if matches!(ins.opcode,0x84|0xc0..=0xc3)&&ins.type1==5{Some("read")}else if ins.opcode==0x45&&ins.type1!=15{Some("write")}else{None};
                                if let (Some(access),Some(reference))=(access,sym.references.get(&(entry.address+ins.offset as u64))){
                                    if reference.kind==symbols::Kind::Variable{
                                        *access_counts.entry((reference.symbol,scope,access)).or_default()+=1;
                                    }
                                }
                                if access.is_some()&&scope==-6{
                                    if let Some(reference)=sym.references.get(&(entry.address+ins.offset as u64)){
                                        if let Some(symbol)=sym.symbols.get(reference.symbol){
                                            if symbol.name_address>=4{
                                                r.seek(SeekFrom::Start(symbol.name_address-4))?;
                                                let mut length_bytes=[0u8;4];r.read_exact(&mut length_bytes)?;
                                                let len=u64::from(u32::from_le_bytes(length_bytes));
                                                if len<=128{
                                                    let mut name=vec![0;len as usize];r.read_exact(&mut name)?;
                                                    builtin_fields.insert(format!("{}:{}",reference.symbol,String::from_utf8_lossy(&name)));
                                            let declaration=sym.symbols.get(reference.symbol);
                                            if let Some(v)=declaration{builtin_meta.insert(format!("{}:scope={:?}:variable_id={:?}",reference.symbol,v.scope,v.variable_id));}
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                    println!("private first-room variable accesses: code_index={id} symbol_scope_access_counts={access_counts:?}");
                    println!("private first-room external callable names: code_index={id} names={external_names:?}");
                    println!("private first-room event blocker: kind={kind} subtype={sub} code_index={id} compiled={} arity={:?} compile_rejection={:?} unresolved_direct={missing:?} unresolved_ids={missing_detail:?} builtin_fields={builtin_fields:?} builtin_meta={builtin_meta:?}",compiled.contains_key(&key),arity_of(&key),rejected.get(&key));
                }
            }
        }
    }
    println!("private placed receiver samples: {}",samples.len());
    // Audit whole-room readiness, rather than confusing isolated closure
    // counts with a playable scene. A missing explicit handler is not blocked,
    // but implicit engine behavior is still unimplemented.
    let mut room_ready=[0usize;3];let mut nonempty=0usize;
    let mut sample_rooms=Vec::<(usize,Vec<(u32,usize,i32,i32,i32,i32,f32,f32,f32,f32,bool)>,usize,usize)>::new();
    let mut first_blocked=false;let mut first_clear=false;
    for ri in std::iter::once(startup_index).chain((0..rooms.len()).filter(|&i|i!=startup_index)){
        let room=&rooms[ri];
        let mut placed=Vec::new();let mut blocked=[0usize;3];
        for (i,status) in room.instances.iter().zip(zero_gms2_format::rooms::admissions(room)){
            if status!=zero_gms2_format::rooms::Admission::Ready{continue}
            let obj=i.object.ok_or_else(||io::Error::other("admitted missing object"))?;
            let o=&object_table.records[obj];
            placed.push((i.id,obj,i.x,i.y,o.sprite.map(|n|n as i32).unwrap_or(-1),i.image_index,i.image_speed,i.scale_x,i.scale_y,i.rotation,o.visible));
            for (phase_index,&(kind,sub)) in phases.iter().enumerate(){
                if phase_owners[&(obj,kind,sub)].is_some_and(|owner|!event_ready.contains(&(owner,kind,sub))){
                    blocked[if phase_index==0{0}else if phase_index<4{1}else{2}]+=1;
                }
            }
        }
        if placed.is_empty(){continue}
        nonempty+=1;
        room_ready[0]+=usize::from(blocked[0]==0);
        room_ready[1]+=usize::from(blocked[1]==0);
        room_ready[2]+=usize::from(blocked.iter().all(|&n|n==0));
        // Keep the existing dense diagnostic state ABI within a small bound.
        if placed.len()<=32&&((blocked[1]>0&&!first_blocked)||(blocked[1]==0&&!first_clear)){
            first_blocked|=blocked[1]>0;first_clear|=blocked[1]==0;
            sample_rooms.push((ri,placed,blocked[1],blocked[0]));
        }
    }
    println!("private whole-room phase coverage: nonempty={nonempty} create_unblocked={} step_unblocked={} create_step_draw_unblocked={} bounded_samples={}",room_ready[0],room_ready[1],room_ready[2],sample_rooms.len());
    // Audit the full original initialization order separately from the
    // room-only probe. A compiled entry is not proof that it can run.
    let mut glob_compiled=0;let mut glob_closed=0;
    for (order,&id) in global_initializers.iter().enumerate(){
        let key=key_for(id)?;
        let status=if closed.contains(&key){glob_compiled+=1;glob_closed+=1;"closed"}
            else if compiled.contains_key(&key){glob_compiled+=1;"compiled_open"}
            else{"uncompiled"};
        println!("private global initializer: order={order} code={id} status={status} rejection={:?}",rejected.get(&key));
    }
    println!("private global initialization coverage: total={} compiled={glob_compiled} closed={glob_closed} executed=0",global_initializers.len());
    let mut emitted=closed.clone();
    for key in &event_ready{emitted.extend(plans[key].0.iter().copied());}
    let mut probe_functions=BTreeSet::new();
    // Runtime dispatch can select a supported path through a handler whose
    // other branches have unresolved dependencies. Preserve the real failures
    // at the call site and keep the static coverage report conservative.
    let mut pending=Vec::new();
    // GLOB roots have CODE identities, not necessarily FUNC entries.
    for &id in &global_initializers{
        let key=key_for(id)?;
        if compiled.contains_key(&key)&&accepts_arity(&key,0){
            emitted.insert(key);
            pending.push(key);
        }
    }
    let mut pending_objects:Vec<_>=rooms[startup_index].instances.iter().filter_map(|i|i.object).collect();
    let mut visited_objects=BTreeSet::new();
    let mut traced_events=BTreeSet::new();
    let mut visited_code=BTreeSet::new();
    loop {
        while let Some(obj)=pending_objects.pop(){
            if !visited_objects.insert(obj){continue}
            for &(kind,sub) in &phases[..4]{
                let Some(owner)=phase_owners[&(obj,kind,sub)] else{continue};
                if !traced_events.insert((owner,kind,sub)){continue}
                for &id in &object_table.records[owner].events[&(kind,sub)]{
                    let key=key_for(id)?;
                    if compiled.contains_key(&key)&&accepts_arity(&key,0){
                        emitted.insert(key);
                        pending.push(key);
                    }else{
                        println!("startup event unavailable: object={owner} kind={kind} subtype={sub} code={id} rejection={:?}",rejected.get(&key));
                    }
                }
            }
        }
        let Some(key)=pending.pop() else{break};
        if !visited_code.insert(key){continue}
        let candidate=&compiled[&key];
        if candidate.deps.iter().any(|(s,_)|builtins.get(s).is_some_and(|b|b.c_name=="z_builtin_instance_create_depth")){
            for value in candidate.src.split("z_asset(UINT32_C(").skip(1){
                if let Some(object)=value.split(')').next().and_then(|v|v.parse::<usize>().ok()).filter(|&v|v<object_table.records.len()){
                    pending_objects.push(object);
                }
            }
        }
        for occurrence in compiled[&key].src.split("z_function(UINT32_C(").skip(1){
            let Some(symbol)=occurrence.split(')').next().and_then(|v|v.parse::<usize>().ok()) else{continue};
            if let Some(t)=targets.get(&symbol).filter(|t|compiled.contains_key(t)){
                if probe_functions.insert(*t){emitted.insert(*t);pending.push(*t);}
            }
        }
        for &(symbol,n) in &compiled[&key].deps {
            if let Some(t)=targets.get(&symbol).filter(|t|compiled.contains_key(t)&&accepts_arity(t,n)){
                if probe_functions.insert(*t) {
                    emitted.insert(*t);
                    pending.push(*t);
                }
            }
        }
    }
    for (&symbol,key) in &targets {
        let kind=if !compiled.contains_key(key){"uncompiled"}else if probe_functions.contains(key)||closed.contains(key){"installed"}else{"outside_path"};
        println!("target status {symbol} {kind} rejection={:?}",rejected.get(key));
    }
    let inherited_ready=event_ready.iter().filter(|k|plans[*k].1).count();
    println!("private context-aware event closure: ready={} inherited_callers={} event_only_code={}",event_ready.len(),inherited_ready,emitted.len()-closed.len());

    let mut out=BufWriter::new(File::options().write(true).create_new(true).open(path)?);
    writeln!(out,"#define _XOPEN_SOURCE 700\n#define _POSIX_C_SOURCE 200809L\n#include \"zero_native_save.h\"\n#include \"zero_native_frame.h\"\n#include \"zero_native_builtins.h\"\n#include \"zero_native_instance_host.h\"\n#include \"zero_native_global_init.h\"\n#include <stdio.h>\n#include <stdlib.h>\nstatic unsigned entered,completed;")?;
    let strg=form.chunk(b"STRG").ok_or_else(||io::Error::other("STRG missing"))?;
    writeln!(out,"#include \"zero_native_literals.h\"\nstatic ZLiteralTable literals;\nstatic const char *game_executable;\n#include <sys/stat.h>\nstatic const char *game_save_directory;\nstatic size_t game_save_length;\nstatic int bind_save_directory(const char *path){{struct stat st;size_t n=strlen(path);if(!n||path[n-1]!='/'||stat(path,&st)||!S_ISDIR(st.st_mode))return 0;game_save_directory=path;game_save_length=n;return 1;}}\nstatic char game_directory[PATH_MAX];\nstatic int load_literals(const char *path){{\n    if(!realpath(path,game_directory))return 0;\n    char *slash=strrchr(game_directory,'/');\n    if(!slash)return 0;\n    slash[1]=0;\n    return z_literal_table_open(&literals,path,UINT64_C({}),UINT32_C({}));}}",strg.offset,strg.len)?;
    // Dense symbol IDs are used by the existing experimental ABI. Frames are
    // allocated per invocation; globals shared only within one test case.
    let slots=sym.variables.max(1);
    if slots>100000{return Err(io::Error::other("diagnostic frame cap"))}
    writeln!(out,"enum {{ SLOTS={slots}, FUNCS={} }};",sym.functions.max(1))?;
    // Local array subscripts can use the self declaration for the same VARI
    // name and variable ID, with the local selector supplied on the stack.
    let mut local_slots=BTreeMap::new();
    for v in &sym.symbols{
        if v.kind==symbols::Kind::Variable&&v.scope==Some(-7)&&v.variable_id.is_some_and(|id|id>=0){
            local_slots.entry((v.name_address,v.variable_id)).or_insert(v.id);
        }
    }
    writeln!(out,"static const size_t local_aliases[SLOTS]={{0,")?;
    for v in &sym.symbols{
        if v.kind==symbols::Kind::Variable&&matches!(v.scope,Some(-1|-7)){
            if let Some(slot)=local_slots.get(&(v.name_address,v.variable_id)){
                writeln!(out,"[{}]={},",v.id,slot+1)?;
            }
        }
    }
    writeln!(out,"}};")?;
    writeln!(out,"static const ZGlobalName global_names[]={{")?;
    for (name,slot) in &global_names{writeln!(out,"{{{name}u,{slot}}},")?;}
    if global_names.is_empty(){writeln!(out,"{{0,0}},")?;}
    writeln!(out,"}}; enum {{ GLOBAL_NAMES={} }};",global_names.len())?;
    writeln!(out,"static const ZInstanceName static_names[]={{")?;
    for (name,slot) in &static_names{writeln!(out,"{{{name}u,{slot}}},")?;}
    if static_names.is_empty(){writeln!(out,"{{0,0}},")?;}
    writeln!(out,"}}; enum {{ STATIC_NAMES={} }};",static_names.len())?;
    writeln!(out,"static const ZInstanceName instance_names[]={{")?;
    for (name,slot) in &instance_names{writeln!(out,"{{{name}u,{slot}}},")?;}
    if instance_names.is_empty(){writeln!(out,"{{0,0}},")?;}
    writeln!(out,"}}; enum {{ INSTANCE_NAMES={} }};",instance_names.len())?;
    println!("private global literal name slots: {}",global_names.len());
    println!("private instance literal name slots: {}",instance_names.len());
    for k in &emitted{out.write_all(compiled[k].src.as_bytes())?;}
    for k in &emitted{
        let id=compiled[k].id;let argc=arity_of(k).unwrap_or(0);
        let guard=if compiled[k].variadic{"n>64||(n&&!args)".to_owned()}else{format!("n!={argc}||(n&&!args)")};
        writeln!(out,"static int wrap_{id}(ZContext *ctx,const ZValue *args,size_t n,ZValue *out){{ if({guard})return z_fail(ctx,Z_ERR_CALL); ctx->args=args;ctx->arg_count=n; ZValue *frame=calloc(SLOTS,sizeof *frame); if(!frame)return z_fail(ctx,Z_ERR_FRAME); ctx->local=frame;ctx->local_count=SLOTS;entered++;int ok=entry_{id}(ctx,out);if(ok)completed++;free(frame);ctx->local=NULL;ctx->local_count=0;return ok; }}")?;
    }
    writeln!(out,"static const ZGlobalInit global_init[]={{")?;
    for &id in &global_initializers{
        let key=key_for(id)?;
        if emitted.contains(&key)&&accepts_arity(&key,0){
            writeln!(out,"{{{id},wrap_{}}},",compiled[&key].id)?;
        }else{writeln!(out,"{{{id},NULL}},")?;}
    }
    if global_initializers.is_empty(){writeln!(out,"{{0,NULL}},")?;}
    writeln!(out,"}}; enum {{ GLOBAL_INIT_COUNT={} }};",global_initializers.len())?;
    writeln!(out,"static const ZNativeCall funcs[FUNCS]={{")?;
    for (s,k) in &targets{if closed.contains(k)||probe_functions.contains(k){writeln!(out,"[{s}]=wrap_{},",compiled[k].id)?;}}
    for (s,b) in &builtins{writeln!(out,"[{s}]={},",b.c_name)?;}
    for s in &inherited_symbols{writeln!(out,"[{s}]=z_builtin_event_inherited,")?;}
    writeln!(out,"}};")?;
    let mut actions=Vec::<Option<usize>>::new();
    let mut events=Vec::<(usize,u32,u32,usize,usize)>::new();
    let mut event_counts=BTreeMap::<u32,(usize,usize,usize)>::new();
    for (object,o) in object_table.records.iter().enumerate(){
        for (&(kind,sub),ids) in &o.events{
            if ids.is_empty(){continue}
            let first=actions.len();
            let mut all_compiled=true;let mut all_closed=true;
            for &id in ids{
                let e=entries.get(id).ok_or_else(||io::Error::other("event code index"))?;
                let k=(e.address,e.length,e.entry_offset as usize);
                all_compiled&=compiled.contains_key(&k);
                let ready=event_ready.contains(&(object,kind,sub));
                all_closed&=ready;
                let traced=traced_events.contains(&(object,kind,sub));
                actions.push(if ready||traced&&emitted.contains(&k)&&accepts_arity(&k,0){Some(compiled[&k].id)}else{None});
            }
            let counts=event_counts.entry(kind).or_default();
            counts.0+=1;counts.1+=usize::from(all_compiled);counts.2+=usize::from(all_closed);
            events.push((object,kind,sub,first,ids.len()));
        }
    }
    writeln!(out,"enum {{ SPRITE_COUNT={sprite_count} }};")?;
    writeln!(out,"static const uint32_t sprite_names[]={{")?;
    if sprite_names.is_empty(){writeln!(out,"0,")?;}
    for id in &sprite_names{writeln!(out,"{id}u,")?;}
    writeln!(out,"}};")?;
    writeln!(out,"static const int32_t parents[]={{")?;
    for o in &object_table.records{writeln!(out,"{},",o.parent.map(|n|n as i32).unwrap_or(-1))?;}
    writeln!(out,"}};\nstatic const ZNativeCall event_actions[]={{")?;
    for a in &actions{if let Some(id)=a{writeln!(out,"wrap_{id},")?;}else{writeln!(out,"NULL,")?;}}
    if actions.is_empty(){writeln!(out,"NULL,")?;}
    writeln!(out,"}};\nstatic const ZEvent event_defs[]={{")?;
    for (owner,kind,sub,first,count) in &events{writeln!(out,"{{{owner},{kind},{sub},{first},{count}}},")?;}
    if events.is_empty(){writeln!(out,"{{0}},")?;}
    writeln!(out,"}};\nstatic const ZEventRuntime event_runtime={{parents,{},event_defs,{},event_actions,{}}};",object_table.records.len(),events.len(),actions.len())?;
    println!("private original object event coverage (event kind: total, compiled, context-linked zero-arg): {:?}",event_counts);
    // Native execution samples retain a real placement's object and ID.
    // State remains an explicitly isolated numeric test fixture, not room state.
    writeln!(out,"typedef struct {{size_t object;uint32_t kind,sub,id;}} ZPlacedSample;\nstatic const ZPlacedSample placed_samples[]={{")?;
    for (&(obj,kind,sub),&id) in &samples{writeln!(out,"{{{obj},{kind},{sub},{id}u}},")?;}
    if samples.is_empty(){writeln!(out,"{{0}},")?;}
    writeln!(out,"}};\nstatic int test_placed_receivers(ZValue *globals,ZValue *self){{size_t success=0,failed=0;for(size_t j=0;j<{};j++){{const ZPlacedSample *p=&placed_samples[j];for(size_t k=0;k<SLOTS;k++){{globals[k]=z_i32(0);self[k]=z_i32(0);}}unsigned char present[SLOTS]={{0}};memset(present,1,sizeof present);ZReceiver receiver={{.id=p->id,.slots=self,.count=SLOTS,.present=present,.present_count=SLOTS}};ZInstanceSlot slots[4];size_t order[4];ZInstanceRegistry live={{0}};ZWithRuntime with_runtime={{0}};int registry_ok=z_instances_init(&live,slots,order,4,event_runtime.object_count)&&z_instances_add(&live,(ZInstance){{.id=p->id,.object=p->object}});ZArrayArena arena={{0}};ZStringArena strings={{0}};size_t fuel=100000;unsigned error=0;ZContext ctx={{.array_arena=&arena,.string_arena=&strings,.receivers=&receiver,.receiver_count=1,.self_id=p->id,.instance_registry=&live,.with_runtime=&with_runtime,.object_parents=parents,.object_count=event_runtime.object_count,.global=globals,.global_count=SLOTS,.self=self,.self_count=SLOTS,.local_aliases=local_aliases,.local_alias_count=SLOTS,.instance_names=instance_names,.instance_name_count=INSTANCE_NAMES,.static_names=static_names,.static_name_count=STATIC_NAMES,.sprite_count=SPRITE_COUNT,.sprite_catalog_ready=1,.sprite_names=sprite_names,.functions=funcs,.function_count=FUNCS,.fuel=&fuel,.error=&error}};const ZEvent *e=z_event_lookup(&event_runtime,p->object,p->kind,p->sub);if(!registry_ok||!z_event_ready(&event_runtime,e))return 0;if(z_event_dispatch(&ctx,&event_runtime,p->object,p->kind,p->sub))success++;else failed++;}}printf(\"Private placed receiver dispatch: attempted=%zu success=%zu rejected=%zu isolated_fixture=1\\n\",success+failed,success,failed);return 1;}}",samples.len())?;
    // Real object IDs and effective original event table. Create handlers
    // run through the bounded host; receiver values remain diagnostic state.
    for (j,(ri,placed,blocked,create_blocked)) in sample_rooms.iter().enumerate(){
        writeln!(out,"static int test_room_frame_{j}(int run_global_init){{")?;
        writeln!(out,"enum {{ N={}, CAP=4096, HOST_CAP=N+64 }}; ZInstanceSlot slots[CAP];size_t order[CAP];ZInstanceRegistry live={{0}};ZReceiver *receivers=calloc(HOST_CAP,sizeof *receivers);ZBuiltinInstance *builtin_instances=calloc(HOST_CAP,sizeof *builtin_instances);ZBuiltinRoom builtin_room={{ {ri}, {}, {}, {} }};ZValue *state=calloc((size_t)HOST_CAP*SLOTS,sizeof *state),*globals=calloc(SLOTS,sizeof *globals);unsigned char *instance_present=calloc((size_t)HOST_CAP*SLOTS,1);if(!receivers||!builtin_instances||!state||!globals||!instance_present){{free(receivers);free(builtin_instances);free(state);free(globals);free(instance_present);return 0;}} int good=z_instances_init(&live,slots,order,CAP,event_runtime.object_count);",placed.len(),rooms[*ri].width,rooms[*ri].height,rooms[*ri].speed)?;
        for (i,(id,obj,x,y,sprite,image_index,image_speed,sx,sy,angle,visible)) in placed.iter().enumerate(){
            writeln!(out,"builtin_instances[{i}]=(ZBuiltinInstance){{.id={id}u,.object={obj},.x={x},.y={y},.depth=0,.sprite={sprite},.image_index={image_index},.image_speed={image_speed:e},.scale_x={sx:e},.scale_y={sy:e},.angle={angle:e},.visible={},.has_visual=1}};receivers[{i}]=(ZReceiver){{.id={id}u,.slots=state+(size_t){i}*SLOTS,.count=SLOTS,.present=instance_present+(size_t){i}*SLOTS,.present_count=SLOTS}};good=good&&z_instances_add(&live,(ZInstance){{.id={id}u,.object={obj},.x={x},.y={y},.depth=0,.state=state+(size_t){i}*SLOTS}});",usize::from(*visible))?;
        }
        writeln!(out,"unsigned char present[SLOTS]={{0}};unsigned debug_mode=0;ZArrayArena array_arena={{0}};ZStringArena strings={{0}};ZStructArena structs={{0}};ZWithRuntime with_runtime={{0}};ZTextFiles text_files={{.open_write=z_open_save_text,.open_append=z_append_save_text}};FILE *debug_output=tmpfile();if(!debug_output){{free(receivers);free(builtin_instances);free(state);free(globals);free(instance_present);return 0;}}const double fixture_gui_size[2]={{640.0,360.0}};uint64_t elapsed=0;size_t fuel=1000000;unsigned error=0;ZMapStore maps={{0}};ZTimeSources time_sources={{0}};ZStaticStore statics={{0}};ZContext base={{.maps=&maps,.time_sources=&time_sources,.statics=&statics,.receivers=receivers,.receiver_count=HOST_CAP,.builtin_instances=builtin_instances,.builtin_instance_count=HOST_CAP,.builtin_room=&builtin_room,.save_directory=game_save_directory,.save_directory_length=game_save_length,.file_exists=z_game_file_exists,.program_directory=game_directory[0]?game_directory:NULL,.launch_argv=&game_executable,.launch_argc=1,.text_files=&text_files,.debug_output=debug_output,.gui_size=fixture_gui_size,.literal_lookup=z_literal_table_lookup,.literal_user=&literals,.local_aliases=local_aliases,.local_alias_count=SLOTS,.instance_names=instance_names,.instance_name_count=INSTANCE_NAMES,.static_names=static_names,.static_name_count=STATIC_NAMES,.sprite_count=SPRITE_COUNT,.sprite_catalog_ready=1,.sprite_names=sprite_names,.current_time_ms=&elapsed,.debug_mode=&debug_mode,.instance_registry=&live,.with_runtime=&with_runtime,.object_parents=parents,.object_count=event_runtime.object_count,.array_arena=&array_arena,.string_arena=&strings,.struct_arena=&structs,.global=globals,.global_count=SLOTS,.global_names=global_names,.global_name_count=GLOBAL_NAMES,.global_present=present,.global_present_count=SLOTS,.functions=funcs,.function_count=FUNCS,.fuel=&fuel,.error=&error}};ZInstanceHost instance_host={{0}};good=good&&z_instance_host_bind(&instance_host,&base,&event_runtime,receivers,builtin_instances,state,instance_present,HOST_CAP,SLOTS);")?;
        writeln!(out,"if(run_global_init&&good){{ZContext init=base;init.receivers=NULL;init.receiver_count=0;init.builtin_instances=NULL;init.builtin_instance_count=0;init.builtin_room=NULL;init.instance_registry=NULL;init.instance_host=NULL;init.create_depth=NULL;ZGlobalInitStats gi={{0}};good=z_global_init_run(&init,global_init,GLOBAL_INIT_COUNT,1000000,&gi);printf(\"Private ordered global startup: total=%d attempted=%zu completed=%zu failed_order=%zu failed_code=%zu error=%u\\n\",GLOBAL_INIT_COUNT,gi.attempted,gi.completed,gi.failed_order,gi.failed_code,error);fuel=1000000;}}")?;
        writeln!(out,"ZFrameStats startup={{0}};int create_ok=good&&z_frame_phase(&live,&event_runtime,&base,&startup,0,0);unsigned create_error=error;size_t create_dispatched=startup.dispatched;int startup_step_ok=0;if(create_ok){{startup_step_ok=z_frame_step(&live,&event_runtime,&base,&startup);}}printf(\"Private original room startup fixture: room={ri} expected_create_blocked={create_blocked} create_ok=%d create_dispatched=%zu create_error=%u step_ok=%d frames=%zu failed_kind=%u failed_id=%u final_error=%u dynamic_host=1\\n\",create_ok,create_dispatched,create_error,startup_step_ok,startup.frames,startup.failed_kind,startup.failed_id,error);good=good&&(create_ok||({create_blocked}>0&&create_error!=0));")?;
        // Continue the initialized room before running the separate synthetic reset fixture.
        writeln!(out,"if(create_ok&&startup_step_ok){{for(size_t frame=1;frame<30;frame++){{elapsed=builtin_room.speed?(uint64_t)frame*1000/builtin_room.speed:(uint64_t)frame*1000/60;fuel=1000000;if(!z_frame_step(&live,&event_runtime,&base,&startup))break;}}printf(\"Private original persistent room: room={ri} frames=%zu phases=%zu dispatched=%zu stopped=%u error=%u failed_id=%u failed_subtype=%u\\n\",startup.frames,startup.phases,startup.dispatched,startup.stopped,error,startup.failed_id,startup.failed_subtype);}}")?;
        writeln!(out,"if(run_global_init){{int result=create_ok&&startup_step_ok&&!startup.stopped&&startup.frames==30;z_structs_cleanup(&structs);z_maps_cleanup(&maps);z_text_cleanup(&text_files);fclose(debug_output);free(receivers);free(builtin_instances);free(state);free(globals);free(instance_present);return result;}}")?;
        writeln!(out,"/* Step fixture retains spawned instances but resets receiver/global values. */for(size_t k=0;k<(size_t)HOST_CAP*SLOTS;k++)state[k]=z_i32(0);for(size_t i=0;i<HOST_CAP;i++)if(receivers[i].id)memset(receivers[i].present,1,SLOTS);for(size_t k=0;k<SLOTS;k++)globals[k]=z_i32(0);memset(present,1,sizeof present);z_maps_cleanup(&maps);memset(&time_sources,0,sizeof time_sources);statics.used=0;array_arena.used=0;strings.used=0;z_structs_cleanup(&structs);error=0;fuel=1000000;ZFrameStats stats={{0}};if(good){{for(size_t frame=0;frame<3;frame++){{elapsed=builtin_room.speed?(uint64_t)frame*1000/builtin_room.speed:0;if(!z_frame_step(&live,&event_runtime,&base,&stats))break;}}}}printf(\"Private original room step fixture: room={ri} instances=%d expected_blocked={blocked} frames=%zu phases=%zu dispatched=%zu implicit=%zu stopped=%u error=%u failed_id=%u failed_subtype=%u spawned_instances_included=1\\n\",N,stats.frames,stats.phases,stats.dispatched,stats.implicit,stats.stopped,error,stats.failed_id,stats.failed_subtype);good=good&&(stats.frames==3||(({blocked}>0||live.used>N)&&stats.stopped&&error!=0));z_structs_cleanup(&structs);z_maps_cleanup(&maps);z_text_cleanup(&text_files);fclose(debug_output);free(receivers);free(builtin_instances);free(state);free(globals);free(instance_present);return good;}}")?;
    }
    writeln!(out,"int main(int argc,char **argv){{ game_executable=argv[0];if(argc>3||(argc>=2&&!load_literals(argv[1]))||(argc==3&&!bind_save_directory(argv[2])))return 2; unsigned attempted=0,ok=0,linked=0,rejected=0, all_attempted=0,all_ok=0,arg_attempted=0,arg_ok=0, reasons[Z_ERR_COUNT]={{0}}, all_reasons[Z_ERR_COUNT]={{0}}; ZValue *globals=calloc(SLOTS,sizeof *globals),*self=calloc(SLOTS,sizeof *self),*other=calloc(SLOTS,sizeof *other);if(!globals||!self||!other)return 1;")?;
    if let Some(j)=sample_rooms.iter().position(|(ri,_,_,_)|*ri==startup_index){
        writeln!(out,"const char *global_mode=getenv(\"ZERO_GLOBAL_INIT\");if(global_mode&&!strcmp(global_mode,\"1\")){{int result=test_room_frame_{j}(1);z_literal_table_close(&literals);free(globals);free(self);free(other);return result?0:4;}}")?;
    }
    for k in &closed{
        let id=compiled[k].id;let argc=arity_of(k).unwrap_or(0);let is_root=usize::from(!compiled[k].deps.is_empty());
        writeln!(out,"for(int fixture=0;fixture<3;fixture++){{unsigned char self_present[SLOTS]={{0}},other_present[SLOTS]={{0}};for(size_t j=0;j<SLOTS;j++){{globals[j]=fixture==0?z_undefined():z_i32(fixture==1?0:7);self[j]=fixture==0?z_undefined():z_i32(fixture==1?0:11);other[j]=fixture==0?z_undefined():z_i32(fixture==1?0:13);self_present[j]=fixture!=0;other_present[j]=fixture!=0;}}ZReceiver receivers[2]={{{{.id=100001,.slots=self,.count=SLOTS,.present=self_present,.present_count=SLOTS}},{{.id=100002,.slots=other,.count=SLOTS,.present=other_present,.present_count=SLOTS}}}};ZArrayArena arena={{0}};ZStringArena strings={{0}};size_t fuel=100000;unsigned error=0;ZContext ctx={{.array_arena=&arena,.string_arena=&strings,.receivers=receivers,.receiver_count=2,.self_id=100001,.other_id=100002,.global=globals,.global_count=SLOTS,.self=self,.self_count=SLOTS,.other=other,.other_count=SLOTS,.local_aliases=local_aliases,.local_alias_count=SLOTS,.instance_names=instance_names,.instance_name_count=INSTANCE_NAMES,.static_names=static_names,.static_name_count=STATIC_NAMES,.sprite_count=SPRITE_COUNT,.sprite_catalog_ready=1,.sprite_names=sprite_names,.functions=funcs,.function_count=FUNCS,.fuel=&fuel,.error=&error}};ZValue result=z_undefined();ZValue args[16];for(size_t j=0;j<16;j++)args[j]=z_i32((int32_t)(fixture*10+j+1));entered=completed=0;all_attempted++;if({argc}>0)arg_attempted++;if({is_root})attempted++;if(wrap_{id}(&ctx,args,{argc},&result)){{all_ok++;if({argc}>0)arg_ok++;if({is_root}){{ok++;if(entered>1&&completed>1)linked++;}}}}else{{if(error<Z_ERR_COUNT)all_reasons[error]++;if({is_root}){{rejected++;if(error<Z_ERR_COUNT)reasons[error]++;}}}}}}")?;
    }
    writeln!(out,"unsigned event_attempted=0,event_ok=0;size_t inherited_runs=0;for(size_t j=0;j<event_runtime.event_count;j++){{const ZEvent *e=&event_runtime.events[j];if(!z_event_ready(&event_runtime,e))continue;unsigned char self_present[SLOTS],other_present[SLOTS];for(size_t k=0;k<SLOTS;k++){{globals[k]=z_i32(0);self[k]=z_i32(0);other[k]=z_i32(0);self_present[k]=1;other_present[k]=1;}}ZReceiver receivers[2]={{{{.id=100001,.slots=self,.count=SLOTS,.present=self_present,.present_count=SLOTS}},{{.id=100002,.slots=other,.count=SLOTS,.present=other_present,.present_count=SLOTS}}}};ZArrayArena arena={{0}};ZStringArena strings={{0}};size_t fuel=100000;unsigned error=0;ZContext ctx={{.array_arena=&arena,.string_arena=&strings,.receivers=receivers,.receiver_count=2,.self_id=100001,.other_id=100002,.global=globals,.global_count=SLOTS,.self=self,.self_count=SLOTS,.other=other,.other_count=SLOTS,.local_aliases=local_aliases,.local_alias_count=SLOTS,.instance_names=instance_names,.instance_name_count=INSTANCE_NAMES,.static_names=static_names,.static_name_count=STATIC_NAMES,.sprite_count=SPRITE_COUNT,.sprite_catalog_ready=1,.sprite_names=sprite_names,.functions=funcs,.function_count=FUNCS,.fuel=&fuel,.error=&error}};ctx.inherited_runs=&inherited_runs;event_attempted++;if(z_event_dispatch(&ctx,&event_runtime,e->owner,e->kind,e->subtype))event_ok++;}}printf(\"Private original event dispatch fixture: attempted=%u success=%u rejected=%u completed_parent_invocations=%zu\\n\",event_attempted,event_ok,event_attempted-event_ok,inherited_runs);")?;
    writeln!(out,"if(!test_placed_receivers(globals,self))return 2;")?;
    for j in 0..sample_rooms.len(){writeln!(out,"if(!test_room_frame_{j}(0))return 3;")?;}
    writeln!(out,"z_literal_table_close(&literals);free(globals);free(self);free(other);printf(\"Private closed-entry fixture execution: attempted=%u success=%u rejected=%u parameterized_attempted=%u parameterized_success=%u\\n\",all_attempted,all_ok,all_attempted-all_ok,arg_attempted,arg_ok);printf(\"All closed rejection classes: unknown=%u fuel=%u call=%u scope=%u uninitialized=%u value=%u condition=%u frame=%u\\n\",all_reasons[0],all_reasons[1],all_reasons[2],all_reasons[3],all_reasons[4],all_reasons[5],all_reasons[6],all_reasons[7]);printf(\"Private linked ARM64 execution: attempted=%u success=%u with_completed_native_calls=%u rejected=%u\\n\",attempted,ok,linked,rejected);printf(\"Linked rejection classes: unknown=%u fuel=%u call=%u scope=%u uninitialized=%u value=%u condition=%u frame=%u\\n\",reasons[0],reasons[1],reasons[2],reasons[3],reasons[4],reasons[5],reasons[6],reasons[7]);return 0;}}")?;
    out.flush()?;
    println!("private dynamic call candidates excluded from static closure: {}",compiled.values().filter(|c|c.indirect).count());
    println!("private link generation: arity_checked_closed={} arity_checked_callers={} fixture_cases={}",closed.len(),roots.len(),roots.len()*3);
    let builtin_callers=closed.iter().filter(|k|compiled[*k].deps.iter().any(|(s,n)|builtins.get(s).is_some_and(|b|b.accepts(*n)))).count();
    let builtin_sites:usize=compiled.values().map(|c|c.deps.iter().filter(|(s,n)|builtins.get(s).is_some_and(|b|b.accepts(*n))).count()).sum();
    println!("private builtin link coverage: registered={} accepted_dependency_pairs={} closed_builtin_callers={}",builtins.len(),builtin_sites,builtin_callers);
    // Aggregate unresolved dependency categories without emitting private names.
    let mut blockers=BTreeMap::<&str,usize>::new();
    let mut known_blockers=BTreeMap::<(&str,usize),usize>::new();
    let mut unknown_pairs=0usize;
    for (k,c) in &compiled{
        if closed.contains(k){continue}
        if arity_of(k).is_none(){*blockers.entry("entry_arity").or_default()+=1;continue}
        for (s,n) in &c.deps{
            let reason=if let Some(b)=builtins.get(s){if b.accepts(*n){continue}else{"builtin_arity"}}
                else if let Some(t)=targets.get(s){
                    if !compiled.contains_key(t){"target_not_compiled"}
                    else if !accepts_arity(t,*n){"target_arity"}
                    else if !closed.contains(t){"target_dependencies"}
                    else{continue}
                }else{"unregistered_engine_or_external"};
            if reason=="unregistered_engine_or_external"{
                if let Some(&name)=public_names.get(s){*known_blockers.entry((name,*n)).or_default()+=1;}
                else{unknown_pairs+=1;}
            }
            *blockers.entry(reason).or_default()+=1;
        }
    }
    println!("private unresolved dependency pairs: {:?}",blockers);
    let mut ranked:Vec<_>=known_blockers.into_iter().collect();
    ranked.sort_by(|a,b|b.1.cmp(&a.1).then_with(||a.0.cmp(&b.0)));
    println!("private unresolved public engine dependency pairs: top={:?} unclassified={}",ranked.iter().take(30).collect::<Vec<_>>(),unknown_pairs);
    println!("private positional argument coverage: verified_symbols={} linked_roots_with_args={}",sym.argument_indices.len(),roots.iter().filter(|k|arity_of(k).unwrap_or(0)>0).count());
    Ok(())
}
