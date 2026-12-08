#include "zero_native_global_init.h"
#include <stdio.h>
static int first(ZContext *c,const ZValue *a,size_t n,ZValue *out){
    if(a||n)return 0;
    *out=z_undefined();return z_store(c,-5,0,z_i32(17));
}
static int second(ZContext *c,const ZValue *a,size_t n,ZValue *out){
    (void)a;(void)n;ZValue v;
    if(!z_load(c,-5,0,&v)||v.tag!=Z_I32||v.v.i!=17)return 0;
    *out=z_undefined();return z_store(c,-5,1,z_i32(42));
}
static int fail_value(ZContext *c,const ZValue *a,size_t n,ZValue *out){
    (void)a;(void)n;(void)out;return z_fail(c,Z_ERR_VALUE);
}
int main(void){
    unsigned err=0;ZValue globals[2]={0};unsigned char present[2]={0};
    ZContext c={.global=globals,.global_count=2,.global_present=present,.global_present_count=2,.error=&err};
    ZGlobalInitStats stats;
    const ZGlobalInit ordered[]={{7,first},{2,second}};
    if(!z_global_init_run(&c,ordered,2,100,&stats)||stats.completed!=2||stats.attempted!=2||err||globals[1].v.i!=42)return 1;
    present[1]=0;globals[1]=z_undefined();
    const ZGlobalInit blocked[]={{7,first},{3,NULL},{2,second}};
    if(z_global_init_run(&c,blocked,3,100,&stats)||stats.completed!=1||stats.attempted!=2||stats.failed_order!=1||stats.failed_code!=3||err!=Z_ERR_CALL||present[1])return 2;
    err=0;const ZGlobalInit failed[]={{9,fail_value},{2,second}};
    if(z_global_init_run(&c,failed,2,100,&stats)||stats.completed||stats.failed_code!=9||err!=Z_ERR_VALUE||present[1])return 3;
    err=0;if(!z_global_init_run(&c,NULL,0,100,&stats)||stats.completed||stats.failed_code!=SIZE_MAX)return 4;
    puts("Ordered global initializer startup: 4/4 passed");return 0;
}
