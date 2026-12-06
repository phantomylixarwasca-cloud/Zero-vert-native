//! Compile a conservative tagged-value IR subset to C, then native ARM64 with a C compiler.
//! Generated functions have direct operations, not a bytecode interpreter.
//! This ABI is experimental: no GameMaker semantic equivalence is claimed.
use crate::{invalid,Form,bytecode::{self,Instruction},ir::{self,Op,Ty,Literal,Arithmetic,Branch},symbols::Resolution};
use std::{io::{self,Read,Seek,SeekFrom},collections::{BTreeMap,BTreeSet,VecDeque},fmt::Write};
fn valid_scope(scope:i16)->bool{matches!(scope,-1|-2|-5|-7|-16)}
// BC17 builtin-scope references can still address ordinary self variables.
// VARI.varID classifies the declaration; storage in this diagnostic ABI is
// dense by VARI table index, consistently with normal self loads/stores.
fn builtin_scope_self_slot(symbol:crate::symbols::Reference,symbols:&Resolution)->Option<usize>{
    if symbol.kind!=crate::symbols::Kind::Variable||symbol.mode!=0xa0||symbol.symbol>=symbols.variables{return None;}
    let decl=symbols.symbols.get(symbol.symbol)?;
    if decl.kind!=crate::symbols::Kind::Variable||decl.id!=symbol.symbol||decl.scope!=Some(-1)||decl.variable_id?<0{return None;}
    if symbols.builtin_state.contains_key(&symbol.symbol)||symbols.builtin_arguments.contains_key(&symbol.symbol)||symbols.builtin_argument_counts.contains(&symbol.symbol){return None;}
    Some(symbol.symbol)
}
// StackTop scalar accesses consume a receiver, not an array index.
fn receiver_slot(symbol:crate::symbols::Reference,symbols:&Resolution)->bool{
    if symbol.kind!=crate::symbols::Kind::Variable||symbol.symbol>=symbols.variables{return false;}
    symbols.symbols.get(symbol.symbol).is_some_and(|d|d.kind==crate::symbols::Kind::Variable&&d.id==symbol.symbol&&d.scope==Some(-1)&&d.variable_id.is_some_and(|v|v>=0))
}
// Receiver-qualified reads may only use fields supplied by that instance.
fn receiver_field(symbol:crate::symbols::Reference,symbols:&Resolution)->Option<u8>{
    let decl=symbols.symbols.get(symbol.symbol)?;
    if decl.kind!=crate::symbols::Kind::Variable||decl.id!=symbol.symbol||decl.variable_id!=Some(-6){return None}
    symbols.builtin_state.get(&symbol.symbol).copied().filter(|f|matches!(f,0..=3|8..=14))
}
fn comparison(k:u8)->Option<&'static str>{Some(match k{1=>"z_lt",2=>"z_le",3=>"z_eq",4=>"z_ne",5=>"z_ge",6=>"z_gt",_=>return None})}
fn binary(k:Arithmetic)->Option<&'static str>{Some(match k{Arithmetic::Add=>"z_add",Arithmetic::Sub=>"z_sub",Arithmetic::Mul=>"z_mul",Arithmetic::Div=>"z_div",_=>return None})}
fn effects(op:&Op,symbols:&Resolution)->io::Result<(usize,usize)>{
    Ok(match op{
        Op::Constant(_)=> (0,1),
        Op::Load{symbol,scope} if ((*scope==-9&&symbol.mode==0xa0)||(*scope==0&&symbol.mode==0x80))&&(receiver_slot(*symbol,symbols)||receiver_field(*symbol,symbols).is_some())=>(1,1),
        Op::Store{symbol,scope:0,source:Ty::Long,destination:Ty::Variant}
        |Op::Store{symbol,scope:0,source:Ty::Variant|Ty::Bool,destination:Ty::Variant|Ty::Int} if symbol.mode==0x80&&receiver_slot(*symbol,symbols)=>(2,0),
        // Legacy one-dimensional array form: scope and index are on stack.
        Op::Load{symbol,scope:0} if symbol.mode==0=>(2,1),
        Op::Store{symbol,scope:0,source:Ty::Variant,destination:Ty::Variant|Ty::Int} if symbol.mode==0&&!symbols.argument_arrays.contains(&symbol.symbol)=>(3,0),
        Op::SymbolValue(s) if s.kind==crate::symbols::Kind::Function&&s.mode==0=>(0,1),
        // pushref.i produces a Variant-width reference, not an integer.
        Op::Extended{id:-6,operand:None,..}=>(0,1),
        Op::Extended{id:-7,operand:None,..}=>(0,0),
        // BC17 chknullish preserves the operand below the boolean for ?? branches.
        Op::Extended{id:-10,operand:None,..}=>(0,1),
        Op::Extended{id:-11,operand:Some(_),symbol:None}=>(0,1),
        Op::Extended{id:-11,operand:Some(_),symbol:Some(s)} if s.kind==crate::symbols::Kind::Function=>(0,1),
        Op::Load{symbol,scope} if symbol.mode==0xa0&&(*scope==-15&&(symbols.argument_indices.contains_key(&symbol.symbol)||symbols.argument_counts.contains(&symbol.symbol))||*scope==-6&&(symbols.builtin_arguments.contains_key(&symbol.symbol)||symbols.builtin_argument_counts.contains(&symbol.symbol)||symbols.builtin_state.contains_key(&symbol.symbol)||builtin_scope_self_slot(*symbol,symbols).is_some())||valid_scope(*scope))=>(0,1),
        Op::Store{symbol,scope,source,destination} if symbol.mode==0xa0&&(valid_scope(*scope)||(*scope==-6&&(builtin_scope_self_slot(*symbol,symbols).is_some()||symbols.builtin_arguments.contains_key(&symbol.symbol)))||(*scope==-15&&symbols.argument_indices.contains_key(&symbol.symbol)))&&(*destination==Ty::Variant||source==destination)=>(1,0),
        Op::Convert{to:Ty::Variant,..}|Op::Convert{from:Ty::Int|Ty::Variant,to:Ty::Bool}|Op::Convert{from:Ty::Int,to:Ty::Real}|Op::Convert{from:Ty::Long|Ty::Variant,to:Ty::Int}=>(1,1),
        Op::Binary{kind,..} if binary(*kind).is_some()=>(2,1),
        Op::Neg(Ty::Int|Ty::Real|Ty::Variant)|Op::Not(Ty::Bool|Ty::Variant)=>(1,1),
        Op::Compare{kind,..} if comparison(*kind).is_some()=>(2,1),
        Op::Drop(_)=>(1,0),
        Op::Call{symbol,args:0,..} if symbols.set_static_functions.contains(symbol)=>(0,0),
        Op::Call{args,..} if *args<=64=>(*args as usize,1),
        Op::DynamicCall{raw,ty:Ty::Variant} if *raw<=64=>(*raw as usize+2,1),
        Op::Branch{kind:Branch::Always,..}=>(0,0),
        Op::Branch{kind:Branch::True|Branch::False,..}=>(1,0),
        Op::Branch{kind:Branch::EnterContext,..}=>(1,0),
        Op::Branch{kind:Branch::LeaveContext,..}|Op::ContextExit=>(0,0),
        Op::Return(_)=>(1,0),Op::Exit(_)=>(0,0),
        Op::Load{symbol,scope}|Op::Store{symbol,scope,..}=>{
            let declaration=symbols.symbols.get(symbol.symbol);
            return Err(invalid(&format!("unsupported variable access: {op:?} scope={scope} mode={:02x} declaration_scope={:?} variable_id={:?} builtin_field={:?}",symbol.mode,declaration.and_then(|d|d.scope),declaration.and_then(|d|d.variable_id),symbols.builtin_state.get(&symbol.symbol))))
        },
        Op::SymbolValue(s)=>return Err(invalid(&format!("unsupported symbolic value: kind={:?} mode={:02x}",s.kind,s.mode))),
        Op::Convert{from,to}=>return Err(invalid(&format!("unsupported conversion: {from:?}->{to:?}"))),
        Op::Extended{id,..}=>return Err(invalid(&format!("unsupported extended operation: id={id}"))),
        // Classify first unsupported operation without logging private symbols.
        _=>return Err(invalid(match op{
            Op::Binary{..}|Op::Compare{..}|Op::Neg(_)|Op::Not(_)=>"unsupported arithmetic or comparison",
            Op::Shuffle{..}=>"unsupported stack shuffle",
            Op::DynamicCall{..}=>"unsupported dynamic call",
            Op::Branch{..}|Op::ContextExit=>"unsupported instance context branch",
            _=>"unsupported native tagged IR operation"
        })),
    })
}
// Logical GML stack widths (not sizeof the experimental ZValue).
// A zero width means unknown, e.g. a mixed-type arithmetic result.
// No duplication may split a slot or consume a slot of unknown width.
fn width(t:Ty)->u8{match t{Ty::Int|Ty::Int16|Ty::Bool|Ty::String=>4,Ty::Long|Ty::Real=>8,Ty::Variant=>16,_=>0}}
// High bit marks a proven StackTop selector (-9), occupying four VM bytes.
const STACKTOP_SELECTOR:u8=0x84;
fn produced_width(op:&Op)->u8{match op{
    Op::Constant(Literal::I32(-9))=>STACKTOP_SELECTOR,
    Op::Constant(Literal::I32(_)|Literal::StringId(_))|Op::SymbolValue(_)=>4,
    Op::Constant(Literal::I64(_)|Literal::RealBits(_))=>8,
    Op::Extended{id:-11,..}|Op::Load{..}=>16,
    Op::Call{..}|Op::DynamicCall{..}=>16,
    Op::Convert{to,..}|Op::Neg(to)|Op::Not(to)=>width(*to),
    Op::Compare{..}|Op::Extended{id:-6|-10,..}=>4,
    // BC17 numeric binary result stack width follows encoded type precedence:
    // Variant > Double/Int64 > Int32/Bool. This is VM storage width, not
    // sizeof(ZValue) or the runtime numeric tag. Keep unverified string and
    // other operand combinations unknown rather than allowing split copies.
    Op::Binary{kind:Arithmetic::Add|Arithmetic::Sub|Arithmetic::Mul|Arithmetic::Div,top,next}
        if matches!(top,Ty::Variant|Ty::Real|Ty::Long|Ty::Int|Ty::Bool)
        &&matches!(next,Ty::Variant|Ty::Real|Ty::Long|Ty::Int|Ty::Bool)
        =>width(*top).max(width(*next)),
    _=>0
}}
#[derive(Clone,Copy,Debug)]enum ShufflePlan{Copy(usize),Swap{bottom:usize,top:usize},Noop}
fn suffix_slots(stack:&[u8],wanted:usize)->io::Result<usize>{
    if wanted==0{return Ok(0)}
    let mut total=0;
    for (i,&w) in stack.iter().rev().enumerate(){
        if w==0{return Err(invalid("unknown stack width"))}
        total+=usize::from(w&0x7f);
        if total==wanted{return Ok(i+1)}
        if total>wanted{return Err(invalid("splits stack value"))}
    }
    Err(invalid("stack underflow"))
}
// Based on public GML bytecode duplication layout. For swap, the
// top and bottom byte ranges exchange positions without reversing values.
// Extended reversed encoding (dup.e) uses 16-byte units.
fn shuffle_plan(op:&Op,stack:&[u8])->io::Result<Option<ShufflePlan>>{
    let Op::Shuffle{opcode:0x86,raw,ty}=op else{return Ok(None)};
    let low=usize::from(*raw&255);let flags=(*raw>>8)as u8;
    if flags!=0&&(flags&0x87)!=0x80{return Err(invalid("unsupported dup flag bits"))}
    let mut unit=usize::from(width(*ty));let mut first=low;let mut second=usize::from((flags&0x7f)>>3);
    if *ty==Ty::Int16{unit=16;std::mem::swap(&mut first,&mut second);}
    if unit==0{return Err(invalid("unsupported dup type"))}
    let describe=|e:io::Error|invalid(&format!("dup {}: type={ty:?} raw={raw:04x} slots={}",e,stack.len().min(16)));
    if second!=0{
        if first==0&&*ty==Ty::Variant{return Ok(Some(ShufflePlan::Noop))}
        if first==0{return Err(invalid("unsupported empty dup swap"))}
        let top=suffix_slots(stack,first*unit).map_err(describe)?;
        let bottom=suffix_slots(&stack[..stack.len()-top],second*unit).map_err(describe)?;
        return Ok(Some(ShufflePlan::Swap{bottom,top}))
    }
    Ok(Some(ShufflePlan::Copy(suffix_slots(stack,(first+1)*unit).map_err(describe)?)))
}
// Array mode uses a receiver selector below the index. StackTop means
// that an additional Variant receiver sits immediately below the selector.
fn array_stacktop(op:&Op,stack:&[u8])->io::Result<bool>{
    let offset=match op{
        Op::Load{symbol,scope} if (*scope==-9&&symbol.mode==0xa0)||(*scope==0&&symbol.mode==0x80)=>1,
        Op::Store{symbol,scope:0,destination:Ty::Variant,..} if symbol.mode==0x80=>1,
        Op::Store{symbol,scope:0,destination:Ty::Int,..} if symbol.mode==0x80=>2,
        Op::Load{symbol,scope:0} if symbol.mode==0=>2,
        Op::Store{symbol,scope:0,destination:Ty::Variant,..} if symbol.mode==0=>2,
        Op::Store{symbol,scope:0,destination:Ty::Int,..} if symbol.mode==0=>3,
        _=>return Ok(false)
    };
    if stack.len()<offset{return Err(invalid("array selector stack underflow"))}
    let pos=stack.len()-offset;
    if stack[pos]!=STACKTOP_SELECTOR{return Ok(false)}
    if pos==0||stack[pos-1]!=16{return Err(invalid("stacktop array receiver is not a complete Variant"))}
    Ok(true)
}
fn targets(op:&Op,next:usize)->io::Result<Vec<usize>>{
    let p=|t:i64|usize::try_from(t).map_err(|_|invalid("negative native target"));
    Ok(match op{Op::Return(_)|Op::Exit(_)=>vec![],Op::Branch{kind:Branch::Always,target}=>vec![p(*target)?],
        Op::Branch{kind:Branch::True|Branch::False|Branch::EnterContext|Branch::LeaveContext,target}=>vec![p(*target)?,next],_=>vec![next]})
}
// Recognize the forward, straight-line success path of a try/catch. Calls in
// its body still propagate all runtime failures until exception values exist.
fn simple_try(nodes:&BTreeMap<usize,(Op,usize)>,pc:usize,symbols:&Resolution)->Option<(usize,usize)>{
    let mut prefix=nodes.range(..pc).rev().map(|(_,node)|&node.0);
    let mut address=||{
        if !matches!(prefix.next()?,Op::Convert{to:Ty::Variant,..}){return None;}
        match prefix.next()?{Op::Constant(Literal::I32(n))=>usize::try_from(*n).ok(),_=>None}
    };
    let catch=address()?;
    let end=address()?;
    if !(pc<catch&&catch<end&&nodes.contains_key(&catch)){return None;}
    if !matches!(&nodes.get(&end)?.0,Op::Call{symbol,args:0,..} if symbols.try_unhooks.contains(symbol)){return None;}
    for (_, (op,next)) in nodes.range((std::ops::Bound::Excluded(pc),std::ops::Bound::Excluded(catch))){
        match op{
            Op::Branch{kind:Branch::Always,target} if *next==catch&&usize::try_from(*target).ok()==Some(end)=>return Some((catch,end)),
            Op::Constant(_)|Op::Convert{..}|Op::Drop(_)|Op::Extended{id:-11,..}=>{},
            Op::Call{symbol,..} if !symbols.try_hooks.contains(symbol)&&!symbols.try_unhooks.contains(symbol)=>{},
            _=>return None
        }
    }
    None
}
pub fn emit(ins:&[Instruction],base:u64,symbols:&Resolution,name:&str)->io::Result<String>{
    emit_at(ins,base,symbols,name,0,&BTreeSet::from([0])).map(|x|x.0)
}
/// Compile one entry without crossing into another declared entry.
/// Returns generated source and number of reachable instructions, not stream size.
pub fn emit_at(ins:&[Instruction],base:u64,symbols:&Resolution,name:&str,entry:usize,entries:&BTreeSet<usize>)->io::Result<(String,usize)>{
    if name.is_empty()||!name.as_bytes()[0].is_ascii_alphabetic()||!name.bytes().all(|b|b.is_ascii_alphanumeric()||b==b'_'){
        return Err(invalid("invalid C symbol name"));
    }
    if ins.is_empty()||ins[0].offset!=0{return Err(invalid("empty native tagged function"));}
    let stream_end=ins.last().unwrap().offset+4*(1+ins.last().unwrap().operands.len());
    if entry>=stream_end{return Err(invalid("entry at or beyond stream end"));}
    let mut nodes=BTreeMap::new();
    for i in ins{
        let n=ir::lower(i,symbols.references.get(&(base+i.offset as u64)).copied())?;
        if nodes.insert(i.offset,(n.op,i.offset+4*(1+i.operands.len()))).is_some(){return Err(invalid("duplicate IR offset"));}
    }
    let mut depths=BTreeMap::from([(entry,0usize)]);let mut widths=BTreeMap::from([(entry,Vec::<u8>::new())]);let mut copies=BTreeMap::<usize,ShufflePlan>::new();let mut stacktop_arrays=BTreeSet::new();let mut work=VecDeque::from([entry]);let mut max_depth=0;let mut exits=0;
    while let Some(pc)=work.pop_front(){
        if pc!=entry&&entries.contains(&pc){return Err(invalid("native path crosses another entry"));}
        // The exact stream-end sentinel is a structural exit, not a bytecode
        // instruction. Accept only an empty evaluation stack, only for a
        // top-level entry. Nested function fallthrough still needs proof.
        if pc==stream_end{
            if entry!=0{return Err(invalid("nested function reaches stream end"))}
            if depths[&pc]!=0{return Err(invalid("stream end with nonempty stack"))}
            exits+=1;continue;
        }
        let (op,next)=nodes.get(&pc).ok_or_else(||invalid(if pc>stream_end{"native jump beyond stream end"}else{"native jump into instruction operand"}))?;
        let d=depths[&pc];let before=widths[&pc].clone();
        let dup=shuffle_plan(op,&before)?;
        let (mut p,q)=if let Some(plan)=dup{
            copies.insert(pc,plan);
            match plan{ShufflePlan::Copy(n)=>(0,n),ShufflePlan::Swap{..}|ShufflePlan::Noop=>(0,0)}
        }else{effects(op,symbols)?};
        if matches!(op,Op::Branch{kind:Branch::EnterContext,..})&&before.last()==Some(&STACKTOP_SELECTOR){
            if before.len()<2||before[before.len()-2]!=16{return Err(invalid("with stacktop requires a Variant receiver"))}
            p+=1;
        }
        if array_stacktop(op,&before)?{
            if matches!(op,Op::Load{symbol,..} if symbols.argument_arrays.contains(&symbol.symbol)){return Err(invalid("invalid stacktop argument array selector"))}
            stacktop_arrays.insert(pc);p+=1;
        }else{stacktop_arrays.remove(&pc);}
        if matches!(op,Op::Extended{id:-10,operand:None,..})&&d==0{return Err(invalid("nullish check stack underflow"));}
        if d<p{return Err(invalid("native tagged stack underflow"));}
        let after=d-p+q;
        if after>256{return Err(invalid("native tagged stack limit"));}
        let mut shape=before.clone();
        if let Some(plan)=dup{match plan{
            ShufflePlan::Copy(n)=>shape.extend_from_slice(&before[d-n..]),
            ShufflePlan::Swap{bottom,top}=>shape[d-bottom-top..].rotate_left(bottom),
            ShufflePlan::Noop=>{}
        }}
        else{shape.truncate(d-p);if q!=0{shape.extend(std::iter::repeat(produced_width(op)).take(q));}}
        max_depth=max_depth.max(after);
        if matches!(op,Op::Return(_)|Op::Exit(_)){if after!=0{return Err(invalid("native tagged return stack not empty"));}exits+=1;}
        for t in targets(op,*next)?{
            if let Some(old)=depths.get(&t){
                if *old!=after{return Err(invalid(&format!("native tagged merge mismatch: predecessor={pc} target={t} prior_depth={old} incoming_depth={after} prior_widths={:?} incoming_widths={shape:?}",widths[&t])))}
                let prior=widths.get_mut(&t).unwrap();let mut changed=false;
                for (a,b) in prior.iter_mut().zip(&shape){if *a!=*b&&(*a==STACKTOP_SELECTOR||*b==STACKTOP_SELECTOR){return Err(invalid("ambiguous stacktop selector at branch merge"))}if *a!=0&&*a!=*b{*a=0;changed=true;}}
                if changed{work.push_back(t);}
            }else{depths.insert(t,after);widths.insert(t,shape.clone());work.push_back(t);}
        }
    }
    if exits==0{return Err(invalid("no reachable return"));}
    let mut protected=BTreeMap::new();
    for (&pc,&depth) in &depths{
        if depth==2&&matches!(nodes.get(&pc),Some((Op::Call{symbol,args:2,..},_)) if symbols.try_hooks.contains(symbol)){
            if let Some(region)=simple_try(&nodes,pc,symbols){protected.insert(pc,region);}
        }
    }
    let try_state=if protected.is_empty(){""}else{" size_t active_try=SIZE_MAX;"};
    let has_statics=depths.keys().any(|pc|matches!(nodes.get(pc),Some((Op::Extended{id:-6|-7,..}|Op::Load{scope:-16,..}|Op::Store{scope:-16,..},_))));
    let static_scope=if has_statics{"static char static_owner; ctx->static_owner=&static_owner;"}else{""};
    let mut s=format!("int {name}(ZContext *ctx,ZValue *out) {{\n    ZValue v[{}]; int truth;{try_state}{static_scope}\n    goto L{entry};\n",max_depth.max(1));
    for (&pc,&d) in &depths{
        if pc==stream_end{
            writeln!(s,"L{pc}:;\n    *out=z_undefined();return 1;").unwrap();
            continue;
        }
        let (op,next)=&nodes[&pc];writeln!(s,"L{pc}:;\n    if(!z_tick(ctx))return 0;").unwrap();
        match op{
            Op::Constant(lit)=>{
                let expr=match lit{Literal::I32(n)=>format!("z_i32((int32_t)UINT32_C({}))",*n as u32),
                    Literal::I64(n)=>format!("z_i64((int64_t)UINT64_C({}))",*n as u64),
                    Literal::RealBits(n)=>format!("z_real(UINT64_C({n}))"),Literal::StringId(n)=>format!("z_string(UINT32_C({n}))")};
                writeln!(s,"    v[{d}]={expr};").unwrap();
            },
            Op::Shuffle{opcode:0x86,..}=>{
                match copies[&pc]{
                    ShufflePlan::Copy(n)=>for i in 0..n{writeln!(s,"    v[{}]=v[{}];",d+i,d-n+i).unwrap();},
                    ShufflePlan::Swap{bottom,top}=>{
                        let start=d-bottom-top;
                        // C temporaries are block scoped at each label.
                        writeln!(s,"    {{ ZValue tmp[{bottom}];").unwrap();
                        for i in 0..bottom{writeln!(s,"        tmp[{i}]=v[{}];",start+i).unwrap();}
                        for i in 0..top{writeln!(s,"        v[{}]=v[{}];",start+i,start+bottom+i).unwrap();}
                        for i in 0..bottom{writeln!(s,"        v[{}]=tmp[{i}];",start+top+i).unwrap();}
                        s.push_str("    }\n");
                    },
                    ShufflePlan::Noop=>{}
                }
            },
            Op::SymbolValue(reference)=>writeln!(s,"    v[{d}]=z_function(UINT32_C({}));",reference.symbol).unwrap(),
            Op::Extended{id:-6,operand:None,..}=>writeln!(s,"    if(!z_static_initialized(ctx,&v[{d}]))return 0;").unwrap(),
            Op::Extended{id:-7,operand:None,..}=>writeln!(s,"    if(!z_store(ctx,-16,SIZE_MAX,z_bool(1)))return 0;").unwrap(),
            Op::Extended{id:-10,operand:None,..}=>writeln!(s,"    v[{d}]=z_is_nullish(v[{}]);",d-1).unwrap(),
            Op::Extended{id:-11,operand:Some(raw),symbol:None}=>writeln!(s,"    v[{d}]=z_asset(UINT32_C({raw}));").unwrap(),
            Op::Extended{id:-11,symbol:Some(reference),..}=>writeln!(s,"    v[{d}]=z_function(UINT32_C({}));",reference.symbol).unwrap(),
            Op::Load{symbol,scope} if (*scope==-9&&symbol.mode==0xa0)||(*scope==0&&symbol.mode==0x80)=>{
                let pos=d-1-usize::from(stacktop_arrays.contains(&pc));
                if let Some(field)=receiver_field(*symbol,symbols){
                    writeln!(s,"    if(!z_receiver_field(ctx,{field},v[{pos}],&v[{pos}]))return 0;").unwrap();
                }else{
                    writeln!(s,"    if(!z_receiver_load(ctx,{},v[{pos}],&v[{pos}]))return 0;",symbol.symbol).unwrap();
                }
            },
            Op::Store{symbol,scope:0,source,destination} if symbol.mode==0x80=>{
                let selector=usize::from(stacktop_arrays.contains(&pc));
                let (receiver,value)=if *destination==Ty::Int{(d-2-selector,d-1)}else{(d-1-selector,d-2-selector)};
                if *source==Ty::Bool{
                    writeln!(s,"    if(!z_to_bool(v[{value}],&v[{value}]))return z_fail(ctx,Z_ERR_VALUE);").unwrap();
                }
                writeln!(s,"    if(!z_receiver_store(ctx,{},v[{receiver}],v[{value}]))return 0;",symbol.symbol).unwrap();
            },
            Op::Load{symbol,scope:0} if symbol.mode==0&&stacktop_arrays.contains(&pc)=>writeln!(s,"    if(!z_array_receiver_load(ctx,{},v[{}],v[{}],&v[{}]))return 0;",symbol.symbol,d-3,d-1,d-3).unwrap(),
            Op::Store{symbol,scope:0,destination:Ty::Variant,..} if symbol.mode==0&&stacktop_arrays.contains(&pc)=>writeln!(s,"    if(!z_array_receiver_store(ctx,{},v[{}],v[{}],v[{}]))return 0;",symbol.symbol,d-3,d-1,d-4).unwrap(),
            Op::Store{symbol,scope:0,destination:Ty::Int,..} if symbol.mode==0&&stacktop_arrays.contains(&pc)=>writeln!(s,"    if(!z_array_receiver_store(ctx,{},v[{}],v[{}],v[{}]))return 0;",symbol.symbol,d-4,d-2,d-1).unwrap(),
            Op::Load{symbol,scope:0} if symbol.mode==0&&symbols.argument_arrays.contains(&symbol.symbol)=>writeln!(s,"    if(!z_argument_array_load(ctx,v[{}],v[{}],&v[{}]))return 0;",d-2,d-1,d-2).unwrap(),
            Op::Load{symbol,scope:0} if symbol.mode==0=>writeln!(s,"    if(!z_array_load(ctx,{},v[{}],v[{}],&v[{}]))return 0;",symbol.symbol,d-2,d-1,d-2).unwrap(),
            Op::Store{symbol,scope:0,destination:Ty::Variant,..} if symbol.mode==0=>writeln!(s,"    if(!z_array_store(ctx,{},v[{}],v[{}],v[{}]))return 0;",symbol.symbol,d-2,d-1,d-3).unwrap(),
            Op::Store{symbol,scope:0,destination:Ty::Int,..} if symbol.mode==0=>writeln!(s,"    if(!z_array_store(ctx,{},v[{}],v[{}],v[{}]))return 0;",symbol.symbol,d-3,d-2,d-1).unwrap(),
            Op::Load{symbol,scope:-6} if symbols.builtin_argument_counts.contains(&symbol.symbol)=>writeln!(s,"    v[{d}]=z_i32((int32_t)ctx->arg_count);").unwrap(),
            Op::Load{symbol,scope:-6} if symbols.builtin_state.contains_key(&symbol.symbol)=>writeln!(s,"    if(!z_builtin_state(ctx,{},&v[{d}]))return 0;",symbols.builtin_state[&symbol.symbol]).unwrap(),
            Op::Load{symbol,scope:-6} if symbols.builtin_arguments.contains_key(&symbol.symbol)=>writeln!(s,"    if(!z_arg(ctx,{},&v[{d}]))return 0;",symbols.builtin_arguments[&symbol.symbol]).unwrap(),
            Op::Load{symbol,scope:-6}=>{let slot=builtin_scope_self_slot(*symbol,symbols).expect("validated builtin-scope self variable");writeln!(s,"    if(!z_load(ctx,-1,{slot},&v[{d}]))return 0;").unwrap();},
            Op::Load{symbol,scope:-15} if symbols.argument_counts.contains(&symbol.symbol)=>writeln!(s,"    v[{d}]=z_i32((int32_t)ctx->arg_count);").unwrap(),
            Op::Load{symbol,scope:-15}=>writeln!(s,"    if(!z_arg(ctx,{},&v[{d}]))return 0;",symbols.argument_indices[&symbol.symbol]).unwrap(),
            Op::Load{symbol,scope}=>writeln!(s,"    if(!z_load(ctx,{scope},{},&v[{d}]))return 0;",symbol.symbol).unwrap(),
            Op::Store{symbol,scope:-6,..} if symbols.builtin_arguments.contains_key(&symbol.symbol)=>writeln!(s,"    if(!z_arg_store(ctx,{},v[{}]))return 0;",symbols.builtin_arguments[&symbol.symbol],d-1).unwrap(),
            Op::Store{symbol,scope:-15,..}=>writeln!(s,"    if(!z_arg_store(ctx,{},v[{}]))return 0;",symbols.argument_indices[&symbol.symbol],d-1).unwrap(),
            Op::Store{symbol,scope:-6,..}=>{let slot=builtin_scope_self_slot(*symbol,symbols).expect("validated builtin-scope self variable");writeln!(s,"    if(!z_store(ctx,-1,{slot},v[{}]))return 0;",d-1).unwrap();},
            Op::Store{symbol,scope,source:Ty::Bool,..}=>writeln!(s,"    if(!z_to_bool(v[{0}],&v[{0}]))return z_fail(ctx,Z_ERR_VALUE);\n    if(!z_store(ctx,{scope},{1},v[{0}]))return 0;",d-1,symbol.symbol).unwrap(),
            Op::Store{symbol,scope,..}=>writeln!(s,"    if(!z_store(ctx,{scope},{},v[{}]))return 0;",symbol.symbol,d-1).unwrap(),
            Op::Binary{kind:Arithmetic::Add,..}=>writeln!(s,"    if(!z_add_ctx(ctx,v[{}],v[{}],&v[{}]))return z_fail(ctx,Z_ERR_VALUE);",d-2,d-1,d-2).unwrap(),
            Op::Binary{kind,..}=>writeln!(s,"    if(!{}(v[{}],v[{}],&v[{}]))return z_fail(ctx,Z_ERR_VALUE);",binary(*kind).unwrap(),d-2,d-1,d-2).unwrap(),
            Op::Compare{kind:3|4,..}=>writeln!(s,"    if(!{}(ctx,v[{}],v[{}],&v[{}]))return z_fail(ctx,Z_ERR_VALUE);",if matches!(op,Op::Compare{kind:3,..}){"z_eq_ctx"}else{"z_ne_ctx"},d-2,d-1,d-2).unwrap(),
            Op::Compare{kind,..}=>writeln!(s,"    if(!{}(v[{}],v[{}],&v[{}]))return z_fail(ctx,Z_ERR_VALUE);",comparison(*kind).unwrap(),d-2,d-1,d-2).unwrap(),
            Op::Neg(_)|Op::Not(_)=>writeln!(s,"    if(!{}(v[{}],&v[{}]))return z_fail(ctx,Z_ERR_VALUE);",if matches!(op,Op::Neg(_)){"z_neg"}else{"z_not"},d-1,d-1).unwrap(),
            Op::DynamicCall{raw,..}=>{
                let n=*raw as usize;let start=d-n-2;
                // Stack layout: reversed arguments, receiver, callable.
                writeln!(s,"    if(!z_call_dynamic(ctx,v[{}],v[{}],&v[{start}],{n},&v[{start}]))return 0;",d-2,d-1).unwrap();
            },
            Op::Call{symbol,args:0,..} if symbols.set_static_functions.contains(symbol)=>s.push_str("    if(!z_ctor_set_static(ctx))return 0;\n"),
            Op::Call{..} if protected.contains_key(&pc)=>{
                let (catch,end)=protected[&pc];
                writeln!(s,"    if(active_try!=SIZE_MAX||v[0].tag!=Z_I32||v[0].v.i!={end}||v[1].tag!=Z_I32||v[1].v.i!={catch})return z_fail(ctx,Z_ERR_FRAME);").unwrap();
                writeln!(s,"    active_try={end};v[0]=z_undefined();").unwrap();
            },
            Op::Call{args:0,..} if protected.values().any(|&(_,end)|end==pc)=>{
                writeln!(s,"    if(active_try!={pc})return z_fail(ctx,Z_ERR_FRAME);").unwrap();
                writeln!(s,"    active_try=SIZE_MAX;v[{d}]=z_undefined();").unwrap();
            },
            Op::Call{symbol,args,..}=>{
                let n=*args as usize;let start=d-n;
                // GML direct calls pop arg0 first. The helper reverses stack order.
                writeln!(s,"    if(!z_call(ctx,{symbol},&v[{start}],{n},&v[{start}]))return 0;").unwrap();
            },
            Op::Convert{to:Ty::Variant,..}|Op::Drop(_)=>{},
            Op::Convert{to,..}=>writeln!(s,"    if(!{}(v[{}],&v[{}]))return z_fail(ctx,Z_ERR_VALUE);",match to{Ty::Bool=>"z_to_bool",Ty::Int=>"z_to_int",Ty::Real=>"z_to_real",_=>unreachable!()},d-1,d-1).unwrap(),
            Op::Branch{kind:Branch::Always,target}=>{writeln!(s,"    goto L{target};").unwrap();continue;},
            Op::Branch{kind:Branch::True|Branch::False,target}=>{
                let negate=if matches!(op,Op::Branch{kind:Branch::False,..}){"!"}else{""};
                writeln!(s,"    if(!z_truth(v[{}],&truth))return z_fail(ctx,Z_ERR_CONDITION);\n    if({negate}truth)goto L{target};",d-1).unwrap();
            },
            Op::Branch{kind:Branch::EnterContext,target}=>{
                let slot=if widths[&pc].last()==Some(&STACKTOP_SELECTOR){d-2}else{d-1};
                writeln!(s,"    int with_entered_{pc}; if(!z_with_enter(ctx,v[{}],&with_entered_{pc}))return 0; if(!with_entered_{pc})goto L{target};",slot).unwrap();
            },
            Op::Branch{kind:Branch::LeaveContext,target}=>{
                writeln!(s,"    int with_more_{pc}; if(!z_with_next(ctx,&with_more_{pc}))return 0; if(with_more_{pc})goto L{target};").unwrap();
            },
            Op::ContextExit=>writeln!(s,"    if(!z_with_exit(ctx))return 0;").unwrap(),
            Op::Return(_)=>{writeln!(s,"    *out=v[{}];return 1;",d-1).unwrap();continue;},
            Op::Exit(_)=>{s.push_str("    *out=z_undefined();return 1;\n");continue;},
            _=>unreachable!(),
        }
        writeln!(s,"    goto L{next};").unwrap();
    }
    s.push_str("}\n");Ok((s,depths.len()-usize::from(depths.contains_key(&stream_end))))
}
#[derive(Default,Debug)]pub struct Audit{pub streams:usize,pub entries:usize,pub candidates:usize,pub nested_candidates:usize,pub candidate_instructions:usize,pub reject_reasons:BTreeMap<String,usize>}
pub fn audit(form:&Form,r:&mut(impl Read+Seek),symbols:&Resolution)->io::Result<Audit>{
    let mut groups=BTreeMap::<(u64,u32),BTreeSet<usize>>::new();
    for e in bytecode::code_entries(form,r)?{if e.length>0{groups.entry((e.address,e.length)).or_default().insert(e.entry_offset as usize);}}
    let mut a=Audit::default();
    for ((addr,len),entries) in groups{
        a.streams+=1;
        if len>16*1024*1024{return Err(invalid("native tagged stream too large"));}
        let mut data=vec![0;len as usize];r.seek(SeekFrom::Start(addr))?;r.read_exact(&mut data)?;
        let ins=bytecode::decode(&data)?;
        for &entry in &entries{
            a.entries+=1;
            match emit_at(&ins,addr,symbols,"zero_candidate",entry,&entries){
                Ok((_,count))=>{a.candidates+=1;a.candidate_instructions+=count;if entry!=0{a.nested_candidates+=1;}},
                Err(e)=>*a.reject_reasons.entry(e.to_string()).or_default()+=1,
            }
        }
    }Ok(a)
}
#[cfg(test)]mod tests{
    use super::*;use crate::symbols::{Reference,Kind};
    fn read(w:&[u32])->Vec<Instruction>{bytecode::decode(&w.iter().flat_map(|v|v.to_le_bytes()).collect::<Vec<_>>()).unwrap()}
    #[test]fn simple_try_requires_the_matching_cleanup_and_a_straight_success_path(){
        let mut symbols=Resolution::default();
        symbols.try_unhooks.insert(19);
        let cv=Op::Convert{from:Ty::Int,to:Ty::Variant};
        let call=|symbol,args|Op::Call{symbol,args,result:Ty::Variant};
        let mut nodes=BTreeMap::from([
            (0,(Op::Constant(Literal::I32(60)),8)),(8,(cv.clone(),12)),
            (12,(Op::Constant(Literal::I32(52)),20)),(20,(cv,24)),
            (24,(call(18,2),32)),(32,(Op::Drop(Ty::Variant),36)),
            (36,(call(42,0),44)),(44,(Op::Drop(Ty::Variant),48)),(48,(Op::Branch{kind:Branch::Always,target:60},52)),
            (52,(call(19,0),60)),(60,(call(19,0),68)),
        ]);
        assert_eq!(simple_try(&nodes,24,&symbols),Some((52,60)));
        nodes.insert(36,(Op::Branch{kind:Branch::True,target:48},44));
        assert_eq!(simple_try(&nodes,24,&symbols),None);
        nodes.insert(36,(call(42,0),44));
        nodes.insert(60,(call(20,0),68));
        assert_eq!(simple_try(&nodes,24,&symbols),None);
    }
    #[test]fn constructor_set_static_has_no_stack_result(){
        let code=read(&[0xd9020000,0,0x9d020000]);
        let mut symbols=Resolution::default();
        symbols.references.insert(0,Reference{kind:Kind::Function,symbol:9,mode:0});
        assert!(emit(&code,0,&symbols,"ctor").is_err());
        symbols.set_static_functions.insert(9);
        assert!(emit(&code,0,&symbols,"ctor").unwrap().contains("z_ctor_set_static(ctx)"));
    }
    fn ordinary_builtin_var(symbol_id:usize,var_id:i32)->Resolution{
        let mut symbols=Resolution::default();symbols.variables=26678;
        symbols.symbols.resize_with(symbol_id+1,||crate::symbols::Symbol{kind:crate::symbols::Kind::Variable,id:0,name_address:0,scope:Some(-1),variable_id:Some(0),occurrences:0,first:u32::MAX});
        symbols.symbols[symbol_id]=crate::symbols::Symbol{kind:crate::symbols::Kind::Variable,id:symbol_id,name_address:0,scope:Some(-1),variable_id:Some(var_id),occurrences:1,first:0};
        symbols
    }
    #[test]fn with_context_branches_compile_to_runtime_helpers(){
        let i=read(&[0x840f0001,0xba000003,0xb6000001,0xbbffffff,0x9d000000]);
        let s=emit(&i,0,&Resolution::default(),"zero_with_loop").unwrap();
        assert!(s.contains("z_with_enter(ctx,v[0]"));
        assert!(s.contains("z_with_next(ctx"));
        let i=read(&[0xff02fff5,7,0x840ffff7,0xba000002,0xbb000000,0x9d000000]);
        let s=emit(&i,0,&Resolution::default(),"zero_with_stacktop").unwrap();
        assert!(s.contains("z_with_enter(ctx,v[0]"));
        let i=read(&[0xbbf00000,0x9d000000]);
        let s=emit(&i,0,&Resolution::default(),"zero_with_break").unwrap();
        assert!(s.contains("z_with_exit(ctx)"));
    }
    #[test]fn builtin_scope_save_directory_uses_host_string_state(){
        let i=read(&[0xc005fffa,0,0x9c050000]);
        let mut sym=Resolution::default();
        sym.references.insert(0,Reference{kind:Kind::Variable,symbol:9,mode:0xa0});
        sym.builtin_state.insert(9,18);
        let s=emit(&i,0,&sym,"zero_save_directory").unwrap();
        assert!(s.contains("z_builtin_state(ctx,18"));
    }
    #[test]fn builtin_scope_debug_mode_uses_host_runtime_state(){
        let i=read(&[0xc005fffa,0,0x9c050000]);
        let mut sym=Resolution::default();
        sym.references.insert(0,Reference{kind:Kind::Variable,symbol:9,mode:0xa0});
        sym.builtin_state.insert(9,17);
        let s=emit(&i,0,&sym,"zero_debug_mode").unwrap();
        assert!(s.contains("z_builtin_state(ctx,17"));
    }
    #[test]fn builtin_scope_ordinary_variable_uses_dense_slot(){
        let i=read(&[0xc005fffa,0,0x9c050000]);
        let mut sym=ordinary_builtin_var(24902,29375);
        sym.references.insert(0,Reference{kind:Kind::Variable,symbol:24902,mode:0xa0});
        let s=emit(&i,0,&sym,"zero_builtin_slot").unwrap();
        assert!(s.contains("z_load(ctx,-1,24902"));
        assert!(!s.contains("z_arg("));
    }
    #[test]fn nullish_check_preserves_operand_and_pushes_boolean(){
        let i=read(&[0xc005fff1,0,0xff0ffff6,0xb8000003,0x9e050000,0x840f0007,0x9c050000]);
        let mut sym=Resolution::default();
        sym.references.insert(0,Reference{kind:Kind::Variable,symbol:9,mode:0xa0});
        sym.argument_indices.insert(9,0);
        let s=emit(&i,0,&sym,"zero_nullish").unwrap();
        assert!(s.contains("v[1]=z_is_nullish(v[0])"));
        assert!(emit(&read(&[0xff0ffff6,0x9c050000]),0,&sym,"zero_bad_nullish").is_err());
    }
    #[test]fn canonical_argument_store_uses_writable_call_frame(){
        for (scope,raw) in [(-6,0x4555fffa),(-15,0x4555fff1)]{
            let i=read(&[0x840f0007,raw,0,0x840f0009,0x9c050000]);
            let mut sym=Resolution::default();
            sym.references.insert(4,Reference{kind:Kind::Variable,symbol:9,mode:0xa0});
            if scope==-6{sym.builtin_arguments.insert(9,0);}else{sym.argument_indices.insert(9,0);}
            assert!(emit(&i,0,&sym,"zero_arg_store").unwrap().contains("z_arg_store(ctx,0"));
        }
    }
    #[test]fn builtin_scope_ordinary_variable_store_uses_dense_slot(){
        let i=read(&[0x840f0007,0x4555fffa,0,0x840f0009,0x9c050000]);
        let mut sym=ordinary_builtin_var(24902,29375);
        sym.references.insert(4,Reference{kind:Kind::Variable,symbol:24902,mode:0xa0});
        let s=emit(&i,0,&sym,"zero_builtin_store").unwrap();
        assert!(s.contains("z_store(ctx,-1,24902"));
    }
    #[test]fn builtin_and_self_access_share_dense_slot(){
        let i=read(&[0x840f0007,0x4555fffa,0,0xc005ffff,0,0x9c050000]);
        let mut sym=ordinary_builtin_var(24902,29375);
        let r=Reference{kind:Kind::Variable,symbol:24902,mode:0xa0};
        sym.references.insert(4,r);sym.references.insert(12,r);
        let s=emit(&i,0,&sym,"zero_shared_slot").unwrap();
        assert!(s.contains("z_store(ctx,-1,24902")&&s.contains("z_load(ctx,-1,24902"));
        sym.symbols[24902].scope=Some(-5);
        assert!(emit(&i,0,&sym,"zero_wrong_scope").is_err());
    }
    #[test]fn unknown_builtin_sentinel_is_not_treated_as_instance_slot(){
        let i=read(&[0xc005fffa,0,0x9c050000]);
        let mut sym=ordinary_builtin_var(9,-6);
        sym.references.insert(0,Reference{kind:Kind::Variable,symbol:9,mode:0xa0});
        assert!(emit(&i,0,&sym,"zero_unknown_builtin").is_err());
    }
    #[test]fn extended_pushref_preserves_kind_and_width(){
        let i=read(&[0xff02fff5,0x0100002a,0x9c050000]);
        let sym=Resolution::default();
        assert!(emit(&i,0,&sym,"zero_asset_ref").unwrap().contains("z_asset(UINT32_C(16777258))"));
        let mut sym=Resolution::default();
        sym.references.insert(0,Reference{kind:Kind::Function,symbol:19,mode:0});
        assert!(emit(&i,0,&sym,"zero_fn_ref").unwrap().contains("z_function(UINT32_C(19))"));
        sym.references.insert(0,Reference{kind:Kind::Variable,symbol:19,mode:0});
        assert!(emit(&i,0,&sym,"zero_bad_ref").is_err());
        assert!(emit(&read(&[0xff0ffff5,0x9c050000]),0,&Resolution::default(),"zero_missing_ref").is_err());
        assert_eq!(produced_width(&Op::Extended{id:-11,operand:Some(0),symbol:None}),16);
    }
    #[test]fn local_roundtrip(){
        let i=read(&[0x840f0007,0x4555fff9,0,0xc105fff9,0,0x9c050000]);
        let mut sym=Resolution::default();let rf=Reference{kind:Kind::Variable,symbol:2,mode:0xa0};
        sym.references.insert(4,rf);sym.references.insert(12,rf);
        let s=emit(&i,0,&sym,"zero_test").unwrap();
        assert!(s.contains("z_store(ctx,-7,2"));assert!(s.contains("z_load(ctx,-7,2"));
    }
    #[test]fn nested_entry(){
        let i=read(&[0x9d000000,0x840f0007,0x9c020000]);
        let (s,n)=emit_at(&i,0,&Resolution::default(),"zero_test",4,&BTreeSet::from([0,4])).unwrap();
        assert!(s.contains("goto L4;"));assert_eq!(n,2);assert!(!s.contains("L0:"));
    }
    #[test]fn rejects_cross_entry(){
        let i=read(&[0xb6000001,0x9d000000]);
        assert!(emit_at(&i,0,&Resolution::default(),"zero_test",0,&BTreeSet::from([0,4])).is_err());
    }
    #[test]fn dynamic_call_consumes_receiver_callable_and_arguments(){
        let mut sym=Resolution::default();
        sym.references.insert(12,Reference{kind:Kind::Function,symbol:3,mode:0});
        let i=read(&[0x840f0007,0x840fffff,0x07520000,0xff02fff5,0,0x99050001,0x9c050000]);
        let s=emit(&i,0,&sym,"zero_dynamic").unwrap();
        assert!(s.contains("z_call_dynamic(ctx,v[1],v[2],&v[0],1,&v[0])"));
        assert!(emit(&read(&[0x99050000,0x9c050000]),0,&sym,"zero_bad_dynamic").is_err());
        assert!(effects(&Op::DynamicCall{raw:65,ty:Ty::Variant},&sym).is_err());
    }
    #[test]fn direct_call(){
        let i=read(&[0x840f0002,0x840f0007,0xd9050002,0,0x9c050000]);
        let mut sym=Resolution::default();sym.references.insert(8,Reference{kind:Kind::Function,symbol:3,mode:0});
        assert!(emit(&i,0,&sym,"zero_test").unwrap().contains("z_call(ctx,3,&v[0],2,&v[0])"));
    }
    #[test]fn instance_and_numeric_ops(){
        let i=read(&[0xc005ffff,0,0x11050000,0x840f0002,0x09250000,0x9c050000]);
        let mut sym=Resolution::default();
        sym.references.insert(0,Reference{kind:Kind::Variable,symbol:7,mode:0xa0});
        let s=emit(&i,0,&sym,"zero_test").unwrap();
        assert!(s.contains("z_load(ctx,-1,7"));assert!(s.contains("z_neg("));assert!(s.contains("z_div("));
    }
    #[test]fn verified_argument_read(){
        let i=read(&[0xc005fff1,0,0x9c050000]);
        let mut sym=Resolution::default();sym.references.insert(0,Reference{kind:Kind::Variable,symbol:100,mode:0xa0});
        assert!(emit(&i,0,&sym,"zero_test").is_err());
        sym.argument_indices.insert(100,2);
        assert!(emit(&i,0,&sym,"zero_test").unwrap().contains("z_arg(ctx,2"));
    }
    #[test]fn opaque_function_value_and_builtin_count(){
        let i=read(&[0xc0020000,0,0x9c020000]);
        let mut sym=Resolution::default();
        sym.references.insert(0,Reference{kind:Kind::Function,symbol:17,mode:0});
        assert!(emit(&i,0,&sym,"zero_test").unwrap().contains("z_function(UINT32_C(17))"));
        let i=read(&[0xc005fffa,0,0x9c050000]);
        sym.references.insert(0,Reference{kind:Kind::Variable,symbol:9,mode:0xa0});
        assert!(emit(&i,0,&sym,"zero_test").is_err());
        sym.builtin_argument_counts.insert(9);
        assert!(emit(&i,0,&sym,"zero_test").unwrap().contains("ctx->arg_count"));
    }
    #[test]fn numeric_binary_result_stack_width_is_encoded(){
        let i=read(&[0x840f0002,0x840f0007,0x0c220000,0x86020000,0x0c220000,0x9c020000]);
        let s=emit(&i,0,&Resolution::default(),"zero_dup_binary").unwrap();
        assert!(s.contains("v[1]=v[0]"));
        for (top,next,expected) in [(Ty::Int,Ty::Int,4),(Ty::Bool,Ty::Int,4),(Ty::Int,Ty::Real,8),(Ty::Long,Ty::Real,8),(Ty::Int,Ty::Variant,16),(Ty::Variant,Ty::Real,16),(Ty::String,Ty::Int,0)]{
            assert_eq!(produced_width(&Op::Binary{kind:Arithmetic::Add,top,next}),expected);
        }
    }
    #[test]fn binary_result_cannot_be_split_by_dup(){
        let i=read(&[0x840f0002,0xc0000000,0,0x3ff00000,0x0c200000,0x86020000,0x9e020000,0x9c000000]);
        assert!(emit(&i,0,&Resolution::default(),"zero_split_binary").is_err());
    }
    #[test]fn canonical_argument_array_uses_call_frame(){
        let mut sym=Resolution::default();
        sym.references.insert(8,Reference{kind:Kind::Variable,symbol:7,mode:0});
        sym.argument_arrays.insert(7);
        let i=read(&[0x840ffff1,0x840f0001,0xc0050000,0,0x9c050000]);
        assert!(emit(&i,0,&sym,"zero_arg_array").unwrap().contains("z_argument_array_load(ctx,v[0],v[1],&v[0])"));
        let i=read(&[0x840ffff1,0x840f0001,0xc0050000,0,0x9e050000,0x9d000000]);
        assert!(emit(&i,0,&sym,"zero_arg_array_drop").is_ok());
    }
    #[test]fn stacktop_array_consumes_extra_variant_receiver(){
        let mut sym=Resolution::default();
        sym.references.insert(16,Reference{kind:Kind::Variable,symbol:7,mode:0});
        let i=read(&[0x840f0001,0x07520000,0x840ffff7,0x840f0000,0xc0050000,0,0x9c050000]);
        assert!(emit(&i,0,&sym,"zero_stacktop_array").unwrap().contains("z_array_receiver_load(ctx,7,v[0],v[2],&v[0])"));
        assert_eq!(suffix_slots(&[16,STACKTOP_SELECTOR,4],24).unwrap(),3);
        assert!(array_stacktop(&Op::Load{symbol:Reference{kind:Kind::Variable,symbol:7,mode:0},scope:0},&[STACKTOP_SELECTOR,4]).is_err());
    }
    #[test]fn stacktop_array_store_orders(){
        let mut sym=Resolution::default();sym.references.insert(24,Reference{kind:Kind::Variable,symbol:7,mode:0});
        let i=read(&[0x840f0007,0x07520000,0x840f0001,0x07520000,0x840ffff7,0x840f0000,0x45550000,0,0x9d000000]);
        assert!(emit(&i,0,&sym,"zero_stacktop_store").unwrap().contains("z_array_receiver_store(ctx,7,v[1],v[3],v[0])"));
        let i=read(&[0x840f0001,0x07520000,0x840ffff7,0x840f0000,0x840f0007,0x07520000,0x45520000,0,0x9d000000]);
        assert!(emit(&i,0,&sym,"zero_stacktop_compound").unwrap().contains("z_array_receiver_store(ctx,7,v[0],v[2],v[3])"));
    }
    #[test]fn receiver_scalar_reads_and_writes(){
        for (scope,mode) in [(0u32,0x80), (0xfff7,0xa0)]{
            let mut sym=ordinary_builtin_var(7,10);
            sym.references.insert(12,Reference{kind:Kind::Variable,symbol:7,mode});
            let i=read(&[0x840f0001,0x07520000,0x840ffff7,0xc0050000|scope,0,0x9c050000]);
            assert!(emit(&i,0,&sym,"zero_receiver_read").unwrap().contains("z_receiver_load(ctx,7,v[0],&v[0])"));
            sym.symbols[7].variable_id=Some(-6);
            assert!(emit(&i,0,&sym,"zero_unknown_receiver").is_err());
            sym.builtin_state.insert(7,0);
            assert!(emit(&i,0,&sym,"receiver_x").unwrap().contains("z_receiver_field(ctx,0,v[0],&v[0])"));
            sym.builtin_state.insert(7,4);
            assert!(emit(&i,0,&sym,"receiver_room").is_err());
        }
        let mut sym=ordinary_builtin_var(7,10);
        sym.references.insert(20,Reference{kind:Kind::Variable,symbol:7,mode:0x80});
        let i=read(&[0x840f0007,0x07520000,0x840f0001,0x07520000,0x840ffff7,0x45550000,0,0x9d000000]);
        assert!(emit(&i,0,&sym,"zero_receiver_store").unwrap().contains("z_receiver_store(ctx,7,v[1],v[0])"));
        let i=read(&[0x840f0001,0x07520000,0x840f0001,0x07520000,0x840ffff7,0x45450000,0,0x9d000000]);
        let boolean=emit(&i,0,&sym,"receiver_boolean").unwrap();
        assert!(boolean.contains("z_to_bool(v[0],&v[0])"));
        assert!(boolean.contains("z_receiver_store(ctx,7,v[1],v[0])"));
        let i=read(&[0x840f0001,0x07520000,0x840ffff7,0x840f0007,0x07520000,0x45520000,0,0x9d000000]);
        assert!(emit(&i,0,&sym,"zero_receiver_compound").unwrap().contains("z_receiver_store(ctx,7,v[0],v[2])"));
    }
    #[test]fn array_stack_order(){
        let rf=Reference{kind:Kind::Variable,symbol:7,mode:0};
        let mut sym=Resolution::default();sym.references.insert(16,rf);sym.references.insert(32,rf);
        let i=read(&[0x840f0007,0x07520000,0x840fffff,0x840f0000,0x45550000,0,0x840fffff,0x840f0000,0xc0050000,0,0x9c050000]);
        let s=emit(&i,0,&sym,"zero_array").unwrap();
        assert!(s.contains("z_array_store(ctx,7,v[1],v[2],v[0])"));
        assert!(s.contains("z_array_load(ctx,7,v[0],v[1],&v[0])"));
    }
    #[test]fn array_compound_store_order(){
        let mut sym=Resolution::default();sym.references.insert(16,Reference{kind:Kind::Variable,symbol:7,mode:0});
        let i=read(&[0x840fffff,0x840f0000,0x840f0007,0x07520000,0x45520000,0,0x9d000000]);
        assert!(emit(&i,0,&sym,"zero_array_compound").unwrap().contains("z_array_store(ctx,7,v[0],v[1],v[2])"));
    }
    #[test]fn duplicate_complete_slots(){
        let s=emit(&read(&[0x840f0007,0x86020000,0x0c220000,0x9c020000]),0,&Resolution::default(),"zero_dup").unwrap();
        assert!(s.contains("v[1]=v[0]"));
        let s=emit(&read(&[0x840f0002,0x840f0007,0x86020001,0x9e020000,0x9e020000,0x9e020000,0x9c020000]),0,&Resolution::default(),"zero_dup").unwrap();
        assert!(s.contains("v[2]=v[0]")&&s.contains("v[3]=v[1]"));
    }
    #[test]fn rejects_split_and_invalid_flags(){
        for w in [0x86020000,0x86008100]{
            let i=read(&[0xc0000000,0,0,w,0x9e000000,0x9c000000]);
            assert!(emit(&i,0,&Resolution::default(),"zero_test").is_err());
        }
    }
    #[test]fn swaps_complete_ranges(){
        let i=read(&[0x840f0002,0x840f0007,0x86028801,0x0d220000,0x9c020000]);
        let s=emit(&i,0,&Resolution::default(),"zero_swap").unwrap();
        assert!(s.contains("tmp[0]=v[0]")&&s.contains("v[0]=v[1]")&&s.contains("v[1]=tmp[0]"));
        let op=Op::Shuffle{opcode:0x86,raw:0x8802,ty:Ty::Int16};
        assert!(matches!(shuffle_plan(&op,&[16,16,16]).unwrap(),Some(ShufflePlan::Swap{bottom:2,top:1})));
    }
    #[test]fn top_level_clean_stream_end(){
        let i=read(&[0x840f0007,0x9e020000]);
        let (s,count)=emit_at(&i,0,&Resolution::default(),"zero_end",0,&BTreeSet::from([0])).unwrap();
        assert_eq!(count,2);assert!(s.contains("L8:;")&&s.contains("*out=z_undefined();return 1;"));
        let i=read(&[0xb6000001]);
        assert!(emit(&i,0,&Resolution::default(),"zero_end").is_ok());
    }
    #[test]fn rejects_invalid_end_and_nested_fallthrough(){
        for words in [&[0x840f0007u32][..],&[0xb6000002][..],&[0xb6000002,0xc0020000,7][..]]{
            assert!(emit(&read(words),0,&Resolution::default(),"zero_end").is_err());
        }
        let i=read(&[0x9d000000,0x840f0007,0x9e020000]);
        assert!(emit_at(&i,0,&Resolution::default(),"zero_end",4,&BTreeSet::from([0,4])).is_err());
    }
    #[test]fn reject_call(){assert!(emit(&read(&[0xd9050000,0]),0,&Resolution::default(),"zero_test").is_err());}
    #[test]fn reject_underflow(){assert!(emit(&read(&[0x9c050000]),0,&Resolution::default(),"zero_test").is_err());}
}
