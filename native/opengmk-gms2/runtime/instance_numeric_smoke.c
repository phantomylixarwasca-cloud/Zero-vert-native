#include "zero_native_runtime.h"
#include <stdio.h>
int main(void){
    ZValue self[1]={z_i32(7)},other[1]={z_i32(2)},out={0};
    unsigned error=0; ZContext ctx={.self=self,.self_count=1,.other=other,.other_count=1,.error=&error};
    if(!z_load(&ctx,-1,0,&out)||out.v.i!=7)return 1;
    if(!z_load(&ctx,-2,0,&out)||out.v.i!=2)return 2;
    if(!z_store(&ctx,-1,0,z_i32(13))||self[0].v.i!=13||other[0].v.i!=2)return 3;
    if(!z_neg(self[0],&out)||out.v.i!=-13)return 4;
    if(!z_div(out,other[0],&out)||out.tag!=Z_REAL||out.v.d!=-6.5)return 5;
    if(z_div(out,z_i32(0),&out)||z_neg(z_i32(INT32_MIN),&out))return 6;
    if(!z_not(z_bool(1),&out)||out.tag!=Z_BOOL||out.v.i!=0)return 7;
    if(z_load(&ctx,-1,1,&out)||error!=Z_ERR_SCOPE)return 8;
    error=0;self[0]=z_undefined();
    if(z_load(&ctx,-1,0,&out)||error!=Z_ERR_UNINITIALIZED)return 9;
    puts("ARM64 instance-slot and numeric runtime: 9/9 passed");return 0;
}
