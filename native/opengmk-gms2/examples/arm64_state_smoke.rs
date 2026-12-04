use zero_gms2_format::{state_aot::{self,Source},leaf_aot::{self,Binding,Value}};
fn emit(name:&str,w:&[u32]){
    println!(".text\n.p2align 2\n.global {name}\n.type {name}, %function\n{name}:");
    for x in w{println!(".word 0x{x:08x}");}
    println!(".size {name}, .-{name}");
}
fn main(){
    emit("assign_literal",&state_aot::machine(Source::Literal(Value{tag:2,bits:0x1122334455667788})));
    emit("assign_copy",&state_aot::machine(Source::Slot(Binding{scope:-5,symbol:1})));
    emit("read_slot",&leaf_aot::getter_machine());
    println!(".section .note.GNU-stack,\"\",%progbits");
}
