fn main(){
    println!("cargo:rerun-if-changed=src/leaf_exec.c");
    println!("cargo:rustc-link-arg=-Wl,--no-undefined");
    cc::Build::new().file("src/leaf_exec.c").flag("-std=gnu11").compile("zero_leaf_exec");
}
