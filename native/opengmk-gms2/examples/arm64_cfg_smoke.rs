use zero_gms2_format::{aot_cfg::emit,bytecode::decode};
fn main(){
    let w=[0x840f000au32,0x15220100,0xb8000003,0x840f002d,0xb6000002,0x840ffffd,0x9c020000];
    let b:Vec<_>=w.iter().flat_map(|x|x.to_le_bytes()).collect();
    print!("{}",emit(&decode(&b).unwrap(),1).unwrap());
}
