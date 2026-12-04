#include "zero_native_frame.h"
#include <stdio.h>
static int step(ZContext *c,const ZValue *a,size_t n,ZValue *out){
    (void)a;(void)out;
    if(n||!c->self_id||!c->event_active||c->event_kind!=3||c->other)return 0;
    ZValue v;if(!z_load(c,-1,0,&v)||v.tag!=Z_I32)return 0;
    int add=c->event_subtype==1?100:c->event_subtype==0?10:1;
    return z_store(c,-1,0,z_i32(v.v.i+add));
}
static int child(ZContext *c,const ZValue *a,size_t n,ZValue *out){
    (void)a;(void)out;
    if(n||!z_event_inherited(c))return 0;
    ZValue v;if(!z_load(c,-1,0,&v))return 0;
    return z_store(c,-1,0,z_i32(v.v.i+2));
}
int main(void){
    ZInstanceSlot slots[16];size_t order[16];ZInstanceRegistry live={0};
    if(!z_instances_init(&live,slots,order,16,3))return 1;
    ZValue av[]={z_i32(0)},bv[]={z_i32(5)};
    ZReceiver receivers[]={{.id=100001,.slots=av,.count=1},{.id=100002,.slots=bv,.count=1}};
    ZInstance a={.id=100001,.object=0},b={.id=100002,.object=1},bad={.id=100003,.object=2};
    if(!z_instances_add(&live,a)||!z_instances_add(&live,b))return 2;
    int32_t parents[]={-1,0,-1};
    ZEvent events[]={{0,3,1,0,1},{0,3,0,0,1},{0,3,2,0,1},{1,3,0,1,1},{2,3,1,2,1}};
    ZNativeCall actions[]={step,child,NULL};
    ZEventRuntime runtime={parents,3,events,5,actions,3};
    unsigned err=0;size_t fuel=100,inherited=0;
    ZContext base={.receivers=receivers,.receiver_count=2,.error=&err,.fuel=&fuel,.inherited_runs=&inherited};
    ZFrameStats stats={0};
    if(!z_frame_step(&live,&runtime,&base,&stats)||av[0].v.i!=111||bv[0].v.i!=118||inherited!=1)return 3;
    if(!z_frame_step(&live,&runtime,&base,&stats)||av[0].v.i!=222||bv[0].v.i!=231||inherited!=2||stats.frames!=2||stats.phases!=6||stats.dispatched!=12)return 4;
    if(!z_instances_destroy(&live,a.id)||!z_frame_step(&live,&runtime,&base,&stats)||av[0].v.i!=222||bv[0].v.i!=344||stats.frames!=3||stats.dispatched!=15)return 5;
    ZValue cv[]={z_i32(0)};ZReceiver more[]={receivers[0],receivers[1],{.id=100003,.slots=cv,.count=1}};
    base.receivers=more;base.receiver_count=3;
    if(!z_instances_add(&live,bad)||z_frame_step(&live,&runtime,&base,&stats)||err!=Z_ERR_CALL||!stats.stopped||stats.failed_id!=bad.id||stats.failed_subtype!=1||stats.frames!=3||bv[0].v.i!=344)return 6;
    if(z_frame_step(&live,&runtime,&base,&stats)||stats.blocked!=1||base.self)return 7;
    puts("ARM64 native persistent instance step scheduler: 7/7 passed; synthetic fixtures only");
    return 0;
}
