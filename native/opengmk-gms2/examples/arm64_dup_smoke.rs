use zero_gms2_format::{bytecode,native_c,symbols::Resolution};
fn main(){
    let words=[0x840f0007u32,0x86020000,0x0c220000,0x9c020000];
    let bytes:Vec<_>=words.iter().flat_map(|w|w.to_le_bytes()).collect();
    let ins=bytecode::decode(&bytes).unwrap();
    println!("#include \"zero_native_runtime.h\"");
    print!("{}",native_c::emit(&ins,0,&Resolution::default(),"zero_dup_test").unwrap());
    let words=[0x840f0002u32,0x840f0007,0x86028801,0x0d220000,0x9c020000];
    let bytes:Vec<_>=words.iter().flat_map(|w|w.to_le_bytes()).collect();
    print!("{}",native_c::emit(&bytecode::decode(&bytes).unwrap(),0,&Resolution::default(),"zero_swap_test").unwrap());
    let words=[0x840f0007u32,0x9e020000];
    let bytes:Vec<_>=words.iter().flat_map(|w|w.to_le_bytes()).collect();
    print!("{}",native_c::emit(&bytecode::decode(&bytes).unwrap(),0,&Resolution::default(),"zero_end_test").unwrap());
}
