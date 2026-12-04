#include "zero_native_runtime.h"
#include <stdio.h>
int main(void){
    ZValue v={0};
    if(!z_to_bool(z_i32(-1),&v)||v.tag!=Z_BOOL||v.v.i!=0)return 1;
    if(!z_to_bool((ZValue){.tag=Z_REAL,.v.d=0.5},&v)||v.v.i!=0)return 2;
    if(!z_to_bool((ZValue){.tag=Z_REAL,.v.d=0.75},&v)||v.v.i!=1)return 3;
    if(!z_to_int(z_i64(12),&v)||v.tag!=Z_I32||v.v.i!=12)return 4;
    if(z_to_int(z_i64(INT64_MAX),&v))return 5;
    if(z_to_int((ZValue){.tag=Z_REAL,.v.d=1.5},&v))return 6;
    if(!z_to_int((ZValue){.tag=Z_REAL,.v.d=-7.0},&v)||v.v.i!=-7)return 7;
    if(!z_to_real(z_i32(-42),&v)||v.tag!=Z_REAL||v.v.d!=-42.0)return 8;
    puts("ARM64 conservative conversion ABI: 8/8 passed");return 0;
}
