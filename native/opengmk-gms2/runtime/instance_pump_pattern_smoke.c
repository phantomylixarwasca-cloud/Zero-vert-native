#include "zero_native_instance_host.h"
#include "zero_native_frame.h"
#include "zero_native_builtins.h"
#include <stdio.h>

enum { PARENT_OBJECT=0, PUMP_OBJECT=1091, OBJECT_COUNT=1092, CAP=8, SLOTS=2 };
static unsigned pump_step_begin_calls;

static int parent_create(ZContext *ctx,const ZValue *args,size_t n,ZValue *out){
    (void)args;
    if(n||ctx->self_id!=100001)return 0;
    ZValue create_args[4]={{.tag=Z_REAL,.v.d=0},{.tag=Z_REAL,.v.d=0},
                           {.tag=Z_REAL,.v.d=0},z_asset(PUMP_OBJECT)};
    return z_builtin_instance_create_depth(ctx,create_args,4,out);
}
static int pump_step_begin(ZContext *ctx,const ZValue *args,size_t n,ZValue *out){
    (void)args;
    if(n||ctx->self_id!=100002||ctx->self_id==ctx->other_id)return 0;
    pump_step_begin_calls++;
    *out=z_undefined();
    return 1;
}
int main(void){
    int32_t parents[OBJECT_COUNT];
    for(size_t i=0;i<OBJECT_COUNT;i++)parents[i]=-1;
    ZInstanceSlot slots[16];size_t order[16];ZInstanceRegistry registry={0};
    if(!z_instances_init(&registry,slots,order,16,OBJECT_COUNT))return 1;

    ZValue state[CAP*SLOTS]={0},globals[1]={0};
    unsigned char present[CAP*SLOTS]={0};
    ZReceiver receivers[CAP]={{0}};
    ZBuiltinInstance builtins[CAP]={{0}};
    receivers[0]=(ZReceiver){.id=100001,.slots=state,.count=SLOTS,
                             .present=present,.present_count=SLOTS};
    builtins[0]=(ZBuiltinInstance){.id=100001,.object=PARENT_OBJECT,.x=0,.y=0,
        .depth=0,.sprite=-1,.image_speed=1,.scale_x=1,.scale_y=1,.visible=1,.has_visual=1};
    if(!z_instances_add(&registry,(ZInstance){.id=100001,.object=PARENT_OBJECT,.state=state}))return 2;

    ZNativeCall actions[]={parent_create,pump_step_begin};
    ZEvent events[]={
        {.owner=PARENT_OBJECT,.kind=0,.subtype=0,.first=0,.count=1},
        /* Matches the actual pump object shape: no Create event, Step Begin exists. */
        {.owner=PUMP_OBJECT,.kind=3,.subtype=1,.first=1,.count=1}
    };
    ZEventRuntime runtime={.parents=parents,.object_count=OBJECT_COUNT,.events=events,
                           .event_count=2,.actions=actions,.action_count=2};
    ZWithRuntime with_runtime={0};
    size_t fuel=100000;unsigned error=0;
    ZContext base={.global=globals,.global_count=1,.instance_registry=&registry,
        .with_runtime=&with_runtime,.object_parents=parents,.object_count=OBJECT_COUNT,
        .error=&error,.fuel=&fuel};
    ZInstanceHost host={0};
    if(!z_instance_host_bind(&host,&base,&runtime,receivers,builtins,
                             state,present,CAP,SLOTS))return 3;

    ZFrameStats stats={0};
    if(!z_frame_phase(&registry,&runtime,&base,&stats,0,0))return 4;
    ZInstance *pump=z_instances_find(&registry,100002);
    if(!pump||pump->object!=PUMP_OBJECT||registry.alive!=2||pump_step_begin_calls!=0)return 5;
    if(!z_frame_step(&registry,&runtime,&base,&stats))return 6;
    if(stats.frames!=1||pump_step_begin_calls!=1)return 7;

    puts("platform pump pattern: instance_create_depth created object 1091 without a Create handler; Step Begin ran on the next frame");
    return 0;
}
