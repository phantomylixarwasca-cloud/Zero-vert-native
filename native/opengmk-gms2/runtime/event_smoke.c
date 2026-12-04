#include "zero_native_events.h"
#include <stdio.h>
static int base(ZContext *c,const ZValue *a,size_t n,ZValue *out){
    (void)a;(void)out;if(n)return 0;
    ZValue x;if(!z_load(c,-1,0,&x))return 0;
    return z_store(c,-1,0,z_i32(x.v.i+10));
}
static int child(ZContext *c,const ZValue *a,size_t n,ZValue *out){
    (void)a;(void)out;if(n||!z_call(c,0,NULL,0,out)||out->tag!=Z_UNDEFINED)return 0;
    ZValue x;if(!z_load(c,-1,0,&x))return 0;
    return z_store(c,-1,0,z_i32(x.v.i+1));
}
int main(void){
    int32_t parents[]={-1,0,1,1};
    ZEvent events[]={{0,3,0,0,1},{2,3,0,1,1},{3,3,0,2,2}};
    ZNativeCall actions[]={base,child,base,NULL};
    ZEventRuntime r={parents,4,events,3,actions,4};
    ZValue self[]={z_i32(0)};unsigned error=0;size_t fuel=100,inherited_runs=0;
    const ZNativeCall funcs[]={z_builtin_event_inherited};
    ZContext c={.self=self,.self_count=1,.error=&error,.fuel=&fuel,.functions=funcs,.function_count=1,.inherited_runs=&inherited_runs};
    if(!z_event_dispatch(&c,&r,2,3,0)||self[0].v.i!=11||c.event_active||inherited_runs!=1)return 1;
    if(!z_event_dispatch(&c,&r,1,3,0)||self[0].v.i!=21)return 2;
    if(!z_event_dispatch(&c,&r,2,8,0)||self[0].v.i!=21)return 3;
    if(z_event_dispatch(&c,&r,3,3,0)||error!=Z_ERR_CALL||self[0].v.i!=21)return 4;
    error=0;if(z_event_inherited(&c)||error!=Z_ERR_SCOPE)return 5;
    error=0;if(z_event_dispatch(&c,&r,4,3,0)||error!=Z_ERR_SCOPE)return 6;
    error=0;ZValue out=z_i32(7);
    if(z_call(&c,0,NULL,0,&out)||error!=Z_ERR_SCOPE||out.v.i!=7)return 7;
    puts("ARM64 native event inheritance through registered builtin: 7/7 passed");return 0;
}
