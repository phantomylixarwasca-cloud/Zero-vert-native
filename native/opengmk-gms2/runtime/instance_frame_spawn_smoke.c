#include "zero_native_instance_host.h"
#include "zero_native_frame.h"
#include "zero_native_builtins.h"
#include <stdio.h>

static unsigned create_calls,step_calls;

static int parent_create(ZContext *ctx,const ZValue *args,size_t n,ZValue *out){
    (void)args;
    if(n||ctx->self_id!=100001)return 0;
    ZValue create_args[4]={{.tag=Z_REAL,.v.d=12.5},{.tag=Z_REAL,.v.d=8.0},
                           {.tag=Z_REAL,.v.d=50.0},z_asset(1)};
    if(!z_builtin_instance_create_depth(ctx,create_args,4,out))return 0;
    ctx->global[0]=*out;
    return 1;
}
static int child_create(ZContext *ctx,const ZValue *args,size_t n,ZValue *out){
    (void)args;
    if(n||ctx->self_id!=100002||ctx->other_id!=100001)return 0;
    ZReceiver *receiver=(ZReceiver *)z_find_receiver(ctx,ctx->self_id);
    if(!receiver||!receiver->slots||!receiver->present)return 0;
    receiver->slots[0]=z_i32(314);
    receiver->present[0]=1;
    create_calls++;
    *out=z_undefined();
    return 1;
}
static int child_step(ZContext *ctx,const ZValue *args,size_t n,ZValue *out){
    (void)args;
    if(n||ctx->self_id!=100002)return 0;
    step_calls++;
    *out=z_undefined();
    return 1;
}
int main(void){
    enum { CAP=8,SLOTS=2 };
    const int32_t parents[2]={-1,-1};
    ZInstanceSlot slots[16];size_t order[16];ZInstanceRegistry registry={0};
    if(!z_instances_init(&registry,slots,order,16,2))return 1;

    ZValue state[CAP*SLOTS]={0},globals[1]={0};
    unsigned char present[CAP*SLOTS]={0};
    ZReceiver receivers[CAP]={{0}};
    ZBuiltinInstance builtins[CAP]={{0}};
    receivers[0]=(ZReceiver){.id=100001,.slots=state,.count=SLOTS,
                             .present=present,.present_count=SLOTS};
    builtins[0]=(ZBuiltinInstance){.id=100001,.object=0,.x=0,.y=0,.depth=0,
        .sprite=-1,.image_speed=1,.scale_x=1,.scale_y=1,.visible=1,.has_visual=1};
    if(!z_instances_add(&registry,(ZInstance){.id=100001,.object=0,.state=state}))return 2;

    ZNativeCall actions[]={parent_create,child_create,child_step};
    ZEvent events[]={
        {.owner=0,.kind=0,.subtype=0,.first=0,.count=1},
        {.owner=1,.kind=0,.subtype=0,.first=1,.count=1},
        {.owner=1,.kind=3,.subtype=0,.first=2,.count=1}
    };
    ZEventRuntime runtime={.parents=parents,.object_count=2,.events=events,
                           .event_count=3,.actions=actions,.action_count=3};
    ZWithRuntime with_runtime={0};
    size_t fuel=100000;unsigned error=0;
    ZContext base={.global=globals,.global_count=1,.instance_registry=&registry,
        .with_runtime=&with_runtime,.object_parents=parents,.object_count=2,
        .error=&error,.fuel=&fuel};
    ZInstanceHost host={0};
    if(!z_instance_host_bind(&host,&base,&runtime,receivers,builtins,
                             state,present,CAP,SLOTS))return 3;

    ZFrameStats stats={0};
    if(!z_frame_phase(&registry,&runtime,&base,&stats,0,0))return 4;
    if(stats.dispatched!=1||registry.used!=2||registry.alive!=2||
       create_calls!=1||globals[0].tag!=Z_I32||globals[0].v.i!=100002)return 5;

    ZInstance *created=z_instances_find(&registry,100002);
    ZReceiver *receiver=(ZReceiver *)z_find_receiver(&base,100002);
    if(!created||created->object!=1||created->x!=12.5||created->y!=8.0||
       created->depth!=50.0||!receiver||receiver->slots[0].v.i!=314||
       !receiver->present[0])return 6;

    if(!z_frame_step(&registry,&runtime,&base,&stats))return 7;
    if(stats.frames!=1||step_calls!=1||create_calls!=1)return 8;

    puts("frame spawn: Create event spawned an instance, dispatched its Create immediately, and included it in the next Step");
    return 0;
}
