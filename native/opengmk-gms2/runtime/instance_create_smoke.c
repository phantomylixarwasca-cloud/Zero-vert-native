#include "zero_native_builtins.h"
#include <math.h>

static unsigned calls;
static int host_create_depth(ZContext *ctx,double x,double y,double depth,uint32_t object,ZValue *out){
    (void)ctx;
    if(x!=12.5||y!=-4.0||depth!=100.0||object!=1)return 0;
    calls++;
    *out=z_i32(100001);
    return 1;
}
int main(void){
    const int32_t parents[2]={-1,0};
    ZValue args[4]={{.tag=Z_REAL,.v.d=12.5},{.tag=Z_I32,.v.i=-4},
                    {.tag=Z_REAL,.v.d=100.0},z_asset(1)};
    ZValue out=z_undefined();
    unsigned error=0;
    ZContext c={.object_parents=parents,.object_count=2,.create_depth=host_create_depth,.error=&error};
    if(!z_builtin_instance_create_depth(&c,args,4,&out)||calls!=1||
       out.tag!=Z_I32||out.v.i!=100001||error!=Z_ERR_NONE)return 1;

    ZContext missing={.object_parents=parents,.object_count=2,.error=&error};
    error=0;
    if(z_builtin_instance_create_depth(&missing,args,4,&out)||error!=Z_ERR_SCOPE)return 2;

    error=0;
    if(z_builtin_instance_create_depth(&c,args,3,&out)||error!=Z_ERR_CALL)return 3;

    error=0;args[3]=z_asset(UINT32_C(0x01000001));
    if(z_builtin_instance_create_depth(&c,args,4,&out)||error!=Z_ERR_VALUE)return 4;

    error=0;args[3]=z_asset(1);args[0]=(ZValue){.tag=Z_REAL,.v.d=NAN};
    if(z_builtin_instance_create_depth(&c,args,4,&out)||error!=Z_ERR_VALUE)return 5;

    puts("instance_create_depth: validated arguments, host callback and fail-closed paths passed");
    return 0;
}
