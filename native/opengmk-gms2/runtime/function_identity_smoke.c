#include "zero_native_runtime.h"
#include <stdio.h>
int main(void){
    ZValue f=z_function(42),v={0};
    if(f.tag!=Z_FUNCTION||f.v.str!=42)return 1;
    if(z_to_int(f,&v)||z_to_bool(f,&v)||z_add(f,z_i32(1),&v))return 2;
    ZValue state[1]={z_undefined()};
    ZContext c={.local=state,.local_count=1};
    if(!z_store(&c,-7,0,f)||!z_load(&c,-7,0,&v)||v.tag!=Z_FUNCTION||v.v.str!=42)return 3;
    puts("ARM64 opaque function identity: 3/3 passed");return 0;
}
