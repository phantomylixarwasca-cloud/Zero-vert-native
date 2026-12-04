use zero_gms2_format::{native_c::emit,bytecode::decode,symbols::{Resolution,Reference,Kind}};
fn main(){
    let words=[0x840f0007u32,0x4555fff9,0,0xc105fff9,0,0x840f0006,0x0c550000,0x9c050000];
    let bytes:Vec<_>=words.iter().flat_map(|v|v.to_le_bytes()).collect();
    let mut sym=Resolution::default();let rf=Reference{kind:Kind::Variable,symbol:2,mode:0xa0};
    sym.references.insert(4,rf);sym.references.insert(12,rf);
    println!("#include \"zero_native_runtime.h\"");
    print!("{}",emit(&decode(&bytes).unwrap(),0,&sym,"zero_tagged_test").unwrap());
}
