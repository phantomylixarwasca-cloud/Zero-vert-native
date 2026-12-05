#include "zero_native_instance_host.h"
#include "zero_native_builtins.h"
#include <math.h>
#include <stdio.h>

static unsigned create_calls;
static int fail_create;

static int create_action(ZContext *ctx,const ZValue *args,size_t n,ZValue *out){
    (void)args;
    if(n||!ctx||ctx->self_id!=100002+create_calls-1||ctx->other_id!=100001)return 0;
    ZReceiver *receiver=(ZReceiver *)z_find_receiver(ctx,ctx->self_id);
    if(!receiver||!receiver->slots||receiver->count<2)return 0;
    receiver->slots[0]=z_i32(77);
    receiver->slots[1]=(ZValue){.tag=Z_REAL,.v.d=12.5};
    receiver->present[0]=1;
    receiver->present[1]=1;
    create_calls++;
    *out=z_undefined();
    return !fail_create;
}

int main(void){
    enum { CAP=8,SLOTS=2 };
    const int32_t parents[2]={-1,-1};
    ZInstanceSlot registry_slots[16];
    size_t registry_order[16];
    ZInstanceRegistry registry={0};
    if(!z_instances_init(&registry,registry_slots,registry_order,16,2))return 1;

    ZValue state[CAP][SLOTS]={{0}};
    unsigned char present[CAP][SLOTS]={{0}};
    ZReceiver receivers[CAP]={{0}};
    ZBuiltinInstance builtins[CAP]={{0}};
    receivers[0]=(ZReceiver){.id=100001,.slots=state[0],.count=SLOTS,
                             .present=present[0],.present_count=SLOTS};
    builtins[0]=(ZBuiltinInstance){.id=100001,.object=0,.x=1,.y=2,.depth=0,
        .sprite=-1,.image_speed=1,.scale_x=1,.scale_y=1,.visible=1,.has_visual=1};
    if(!z_instances_add(&registry,(ZInstance){.id=100001,.object=0,.x=1,.y=2,
                                              .depth=0,.state=state[0]}))return 2;

    ZNativeCall actions[]={create_action};
    ZEvent create_event={.owner=1,.kind=0,.subtype=0,.first=0,.count=1};
    ZEventRuntime events={.parents=parents,.object_count=2,.events=&create_event,
                          .event_count=1,.actions=actions,.action_count=1};
    ZContext ctx={.self=state[0],.self_count=SLOTS,.self_id=100001,
        .instance_registry=&registry,.object_parents=parents,.object_count=2,
        .receivers=receivers,.receiver_count=1,.builtin_instances=builtins,
        .builtin_instance_count=1,.event_runtime=&events};
    ZInstanceHost host={0};
    if(!z_instance_host_bind(&host,&ctx,&events,receivers,builtins,
                             &state[0][0],&present[0][0],CAP,SLOTS))return 3;

    ZValue args[4]={{.tag=Z_REAL,.v.d=12.5},{.tag=Z_I32,.v.i=-4},
                    {.tag=Z_REAL,.v.d=100.0},z_asset(1)};
    ZValue out=z_undefined();
    unsigned error=0;ctx.error=&error;
    if(!z_builtin_instance_create_depth(&ctx,args,4,&out)||out.tag!=Z_I32||
       out.v.i!=100002||create_calls!=1||registry.alive!=2||error!=Z_ERR_NONE)return 4;

    ZInstance *created=z_instances_find(&registry,100002);
    ZReceiver *receiver=(ZReceiver *)z_find_receiver(&ctx,100002);
    if(!created||created->object!=1||created->x!=12.5||created->y!=-4.0||
       created->depth!=100.0||!receiver||receiver->slots[0].v.i!=77||
       receiver->slots[1].v.d!=12.5||!receiver->present[0]||!receiver->present[1])return 5;
    if(builtins[1].id!=100002||builtins[1].object!=1||builtins[1].depth!=100.0||
       builtins[1].sprite!=-1||builtins[1].image_speed!=1||!builtins[1].visible)return 6;

    ZContext missing=ctx;missing.create_depth=NULL;missing.instance_host=NULL;
    error=0;
    if(z_builtin_instance_create_depth(&missing,args,4,&out)||error!=Z_ERR_SCOPE)return 7;

    error=0;
    if(z_builtin_instance_create_depth(&ctx,args,3,&out)||error!=Z_ERR_CALL)return 8;

    error=0;args[3]=z_asset(UINT32_C(0x01000001));
    if(z_builtin_instance_create_depth(&ctx,args,4,&out)||error!=Z_ERR_VALUE)return 9;

    error=0;args[3]=z_asset(2);
    if(z_builtin_instance_create_depth(&ctx,args,4,&out)||error!=Z_ERR_VALUE)return 10;

    error=0;args[3]=z_asset(1);args[0]=(ZValue){.tag=Z_REAL,.v.d=NAN};
    if(z_builtin_instance_create_depth(&ctx,args,4,&out)||error!=Z_ERR_VALUE)return 11;

    /* A failing Create event must not leave a live registry entry or receiver. */
    error=0;args[0]=(ZValue){.tag=Z_REAL,.v.d=3};fail_create=1;
    if(z_builtin_instance_create_depth(&ctx,args,4,&out)||error!=Z_ERR_CALL)return 12;
    if(z_instances_find(&registry,100003)||registry.alive!=2||
       receivers[2].id||builtins[2].id||create_calls!=2)return 13;

    puts("instance_create_depth: dynamic allocation, receiver state, depth, immediate Create dispatch and rollback passed");
    return 0;
}
