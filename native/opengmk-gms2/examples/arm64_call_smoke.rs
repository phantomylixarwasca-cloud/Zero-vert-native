use zero_gms2_format::{native_c::emit,bytecode::decode,symbols::{Resolution,Reference,Kind}};
fn main(){
    let words=[0x840f0002u32,0x840f0007,0xd9050002,0,0x9c050000];
    let bytes:Vec<_>=words.iter().flat_map(|v|v.to_le_bytes()).collect();
    let mut sym=Resolution::default();sym.references.insert(8,Reference{kind:Kind::Function,symbol:3,mode:0});
    println!("#include \"zero_native_runtime.h\"");
    print!("{}",emit(&decode(&bytes).unwrap(),0,&sym,"zero_call_test").unwrap());
}
