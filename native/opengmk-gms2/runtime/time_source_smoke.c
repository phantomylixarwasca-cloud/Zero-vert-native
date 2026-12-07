#include "zero_native_builtins.h"
#include "zero_native_frame.h"
#include <stdio.h>
static unsigned calls;
static int callback(ZContext *c,const ZValue *a,size_t n,ZValue *out){
    if(n!=2||a[0].v.i!=7||a[1].v.i!=9||c->self_id!=100001)return 0;
    ++calls;*out=z_undefined();return 1;
}
int main(void){
    static ZArrayArena arrays;ZTimeSources timers={0};unsigned error=0;
    ZValue state[1]={0};ZReceiver receiver={.id=100001,.slots=state,.count=1};
    ZNativeCall funcs[]={callback};
    ZContext c={.time_sources=&timers,.array_arena=&arrays,.receivers=&receiver,.receiver_count=1,.functions=funcs,.function_count=1,.error=&error};
    ZValue v[7]={z_i32(0),z_i32(2),z_i32(1),z_method(0,100001),z_undefined(),z_i32(2),z_i32(0)},id,out;
    ZValue args[]={z_i32(7),z_i32(9)};
    if(!z_builtin_new_array(&c,args,2,&v[4]))return 1;
    if(!z_builtin_time_source_create(&c,v,7,&id)||id.v.i!=2)return 2;
    if(!z_time_sources_tick(&c)||calls)return 3;
    if(!z_builtin_time_source_start(&c,&id,1,&out)||!z_time_sources_tick(&c)||calls)return 4;
    if(!z_time_sources_tick(&c)||calls!=1||error)return 5;
    if(!z_time_sources_tick(&c)||calls!=1||!z_time_sources_tick(&c)||calls!=2)return 6;
    if(!z_time_sources_tick(&c)||calls!=2||timers.slots[0].running)return 7;
    if(!z_builtin_time_source_start(&c,&id,1,&out)||!z_time_sources_tick(&c)||!z_time_sources_tick(&c)||calls!=3)return 8;
    v[1]=z_i32(1);v[5]=z_i32(-1);
    if(!z_builtin_time_source_create(&c,v,6,&id)||!z_builtin_time_source_start(&c,&id,1,&out))return 9;
    if(!z_time_sources_tick(&c)||calls!=4||!z_time_sources_tick(&c)||calls!=6)return 10;
    v[2]=z_i32(0);error=0;if(z_builtin_time_source_create(&c,v,6,&out)||error!=Z_ERR_VALUE)return 11;
    error=0;id=z_i32(999);if(z_builtin_time_source_start(&c,&id,1,&out)||error!=Z_ERR_VALUE)return 12;
    puts("Native frame time source lifecycle: 12/12 passed");return 0;
}
