//! Isolated optional ARM64 diagnostic library.
use jni::{JNIEnv,objects::{JClass,JString}};
use std::{fs::File,io::BufReader};
use zero_gms2_format::Form;
#[no_mangle]
pub extern "system" fn Java_com_zero_vulkan_probe_MainActivity_nativeAot(mut env:JNIEnv,_:JClass,path:JString)->jni::sys::jstring{
    let result=std::panic::catch_unwind(std::panic::AssertUnwindSafe(||->Result<String,String>{
        use zero_gms2_format::leaf_aot::{self,Value};
        extern "C"{fn zero_execute_bound_leaves(words:*const u32,count:usize,inputs:*const Value,cases:usize,out:*mut Value)->i32;}
        let path:String=env.get_string(&path).map_err(|e|e.to_string())?.into();
        let mut r=BufReader::new(File::open(path).map_err(|e|e.to_string())?);
        let form=Form::read(&mut r).map_err(|e|e.to_string())?;
        let start=std::time::Instant::now();
        let (entries,leaves)=leaf_aot::compile_with_getters(&form,&mut r).map_err(|e|e.to_string())?;
        let assignments=zero_gms2_format::state_aot::compile(&form,&mut r).map_err(|e|e.to_string())?;
        let compile=start.elapsed();
        if leaves.is_empty(){return Err("No supported isolated leaves found".into());}
        let words:Vec<u32>=leaves.iter().flat_map(|l|l.machine).collect();
        // Three distinct tagged fixture values per resolved slot. Each leaf gets a
        // caller-owned Value pointer; literals/strict arithmetic ignore it.
        let fixture=[Value{tag:1,bits:0x13579bdf},Value{tag:3,bits:0x400921fb54442d18},Value{tag:5,bits:19}];
        let n=leaves.len();
        let inputs:Vec<Value>=fixture.iter().flat_map(|v|leaves.iter().map(move |_|*v)).collect();
        let mut actual=vec![Value{tag:u64::MAX,bits:u64::MAX};inputs.len()];
        let start=std::time::Instant::now();
        let err=unsafe{zero_execute_bound_leaves(words.as_ptr(),n,inputs.as_ptr(),fixture.len(),actual.as_mut_ptr())};
        if err!=0{return Err(format!("Local ARM64 executable memory unavailable: errno {err}"));}
        let elapsed=start.elapsed();
        let passed:Vec<bool>=leaves.iter().enumerate().map(|(i,l)|(0..fixture.len()).all(|k|actual[k*n+i]==if l.binding.is_some(){inputs[k*n+i]}else{l.expected})).collect();
        let pass=passed.iter().filter(|&&ok|ok).count();
        let literal=leaves.iter().zip(&passed).filter(|(l,ok)|**ok&&l.binding.is_none()&&!l.arithmetic&&l.expected.tag!=0).count();
        let arithmetic=leaves.iter().zip(&passed).filter(|(l,ok)|**ok&&l.arithmetic).count();
        let getters=leaves.iter().zip(&passed).filter(|(l,ok)|**ok&&l.binding.is_some()).count();
        let getter_total=leaves.iter().filter(|l|l.binding.is_some()).count();
        let mut report=format!("Architecture: native Android ARM64\nCode generated locally from imported data\nEntries scanned: {}\nNative isolated leaves: {}\nPassed all 3 cases: {} | Failed: {}\nLiteral returns passed: {}\nArithmetic leaves passed: {}\nResolved variable getters passed: {} / {}\nGetter input cases: {} (integer, real bits, string ID)\nGenerated machine code: {} bytes\nCompile + scan: {:.3} s\nNative test duration (3 cases incl. mapping): {:.6} s\nGetter values are caller-provided fixtures, not live game state. No gameplay, VM or interpreter.",entries,n,pass,n-pass,literal,arithmetic,getters,getter_total,fixture.len(),words.len()*4,compile.as_secs_f64(),elapsed.as_secs_f64());
        use zero_gms2_format::state_aot::Source;
        #[repr(C)]struct StateInput{initial:Value,source:Value,alias:u64,readback:u64}
        #[repr(C)]#[derive(Clone,Copy)]struct StateOutput{dest:Value,source:Value,readback:Value,guard_ok:u64}
        extern "C"{fn zero_execute_state(words:*const u32,count:usize,inputs:*const StateInput,cases:usize,out:*mut StateOutput)->i32;}
        let shared=|b:leaf_aot::Binding|matches!(b.scope,-1|-5|-16);
        let readers:Vec<_>=assignments.iter().map(|a|leaves.iter().find(|l|shared(a.dest)&&l.binding==Some(a.dest))).collect();
        let count=assignments.len();
        if count>0{
            let mut code=Vec::with_capacity(count*20);
            for (a,g) in assignments.iter().zip(&readers){
                code.extend(a.machine);
                code.extend(g.map(|l|l.machine).unwrap_or_else(||leaf_aot::machine(Value{tag:0,bits:0})));
            }
            let fixtures=[Value{tag:1,bits:42},Value{tag:3,bits:0x400921fb54442d18},Value{tag:2,bits:0x1122334455667788}];
            let mut cases=Vec::new();
            let mut expected=Vec::new();
            for (k,src) in fixtures.iter().enumerate(){
                for (i,a) in assignments.iter().enumerate(){
                    let initial=Value{tag:1,bits:900+k as u64};
                    let alias=matches!(a.source,Source::Slot(b) if b==a.dest);
                    let readback=readers[i].is_some();
                    cases.push(StateInput{initial,source:*src,alias:alias as u64,readback:readback as u64});
                    expected.push(match a.source{Source::Literal(v)=>v,Source::Slot(_)=>if alias{initial}else{*src}});
                }
            }
            let empty=Value{tag:u64::MAX,bits:u64::MAX};
            let mut out=vec![StateOutput{dest:empty,source:empty,readback:empty,guard_ok:0};cases.len()];
            let err=unsafe{zero_execute_state(code.as_ptr(),count,cases.as_ptr(),fixtures.len(),out.as_mut_ptr())};
            if err!=0{return Err(format!("Native state mapping failed: errno {err}"));}
            let mut writes=0;let mut pairs=0;
            for i in 0..count{
                let write_ok=(0..fixtures.len()).all(|k|{
                    let j=k*count+i;
                    out[j].dest==expected[j]&&out[j].source==cases[j].source&&out[j].guard_ok==1
                });
                if write_ok{writes+=1;}
                if readers[i].is_some()&&write_ok&&(0..fixtures.len()).all(|k|{let j=k*count+i;out[j].readback==expected[j]}){pairs+=1;}
            }
            report.push_str(&format!("\nState assignments passed: {} / {} (three numeric fixtures)\nOriginal getter readback pairs: {} / {}\nState code: {} bytes\nReadback shares a caller-owned destination slot; not actual game entities.",writes,count,pairs,readers.iter().filter(|g|g.is_some()).count(),code.len()*4));
        }else{report.push_str("\nState assignments found: 0");}
        Ok(report)
    })).unwrap_or_else(|_|Err("Native AOT diagnostic panic".into()));
    match result{
        Ok(report)=>env.new_string(report).map(|s|s.into_raw()).unwrap_or(std::ptr::null_mut()),
        Err(e)=>{let _=env.throw_new("java/lang/RuntimeException",e);std::ptr::null_mut()}
    }
}
