#include "zero_native_frame.h"
#include "zero_native_builtins.h"
static int activate(ZContext *ctx,const ZValue *args,size_t n,ZValue *out){
    (void)args;(void)n;
    ZValue parent=z_asset(0);
    if(!z_builtin_instance_activate_object(ctx,&parent,1,out))return 0;
    return !z_instances_find(ctx->instance_registry,100001);
}
int main(void){
    ZInstanceSlot slots[8];size_t order[8];
    ZInstanceRegistry registry;
    if(!z_instances_init(&registry,slots,order,8,3))return 1;
    for(uint32_t i=0;i<3;i++){
        if(!z_instances_add(&registry,(ZInstance){.id=100000+i,.object=i}))return 2;
    }
    slots[order[1]].status=Z_INSTANCE_INACTIVE;
    slots[order[2]].status=Z_INSTANCE_INACTIVE;registry.alive-=2;
    int32_t parents[]={-1,0,-1};
    ZValue state={0};ZContext ctx={.self=&state,.instance_registry=&registry,.object_parents=parents,.object_count=3};
    ZNativeCall actions[]={activate};
    ZEvent event={.owner=0,.kind=0,.subtype=0,.first=0,.count=1};
    ZEventRuntime events={.parents=parents,.object_count=3,.events=&event,.event_count=1,.actions=actions,.action_count=1};
    if(!z_event_dispatch(&ctx,&events,0,0,0))return 3;
    if(registry.alive!=2||!z_instances_find(&registry,100001)||z_instances_find(&registry,100002))return 4;
    return 0;
}
