use zero_gms2_format::{aot::emit_integer_leaf,bytecode::decode};
fn main(){
    // (7 - 2) * 9 = 45. Synthetic only; not extracted game code.
    let words=[0x840f0007u32,0x840f0002,0x0d220000,0xc0020000,9,0x08220000,0x9c020000];
    let bytes:Vec<u8>=words.iter().flat_map(|w|w.to_le_bytes()).collect();
    print!("{}",emit_integer_leaf(&decode(&bytes).unwrap()).unwrap());
}
