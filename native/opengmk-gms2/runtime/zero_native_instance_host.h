/* Bounded dynamic instance host for the diagnostic native runtime.
 * Owns receiver storage and immediately dispatches the new object's Create event.
 * This is a caller-owned host adapter, not a complete GameMaker runner. */
#ifndef ZERO_NATIVE_INSTANCE_HOST_H
#define ZERO_NATIVE_INSTANCE_HOST_H
#include "zero_native_events.h"
#include <string.h>

typedef struct {
    ZInstanceRegistry *registry;
    const ZEventRuntime *events;
    ZReceiver *receivers;
    ZBuiltinInstance *builtin_instances;
    ZValue *state;
    unsigned char *present;
    size_t capacity,slots_per_instance;
    uint32_t next_id;
} ZInstanceHost;

static inline int z_instance_host_create_depth(ZContext *ctx,double x,double y,
                                                double depth,uint32_t object,ZValue *out){
    if(!ctx||!out)return 0;
    if(!ctx->instance_host)return z_fail(ctx,Z_ERR_SCOPE);
    ZInstanceHost *host=(ZInstanceHost *)ctx->instance_host;
    if(!host->registry||ctx->instance_registry!=host->registry||
       !host->events||!host->receivers||!host->builtin_instances||
       !host->state||!host->present||object>=host->events->object_count||
       object>=host->registry->object_count)return z_fail(ctx,Z_ERR_SCOPE);
    if(!isfinite(x)||!isfinite(y)||!isfinite(depth))return z_fail(ctx,Z_ERR_VALUE);

    size_t slot=host->capacity;
    for(size_t i=0;i<host->capacity;i++){
        if(!host->receivers[i].id){slot=i;break;}
    }
    if(slot==host->capacity||host->registry->used>=host->registry->capacity/2||
       !host->next_id||host->next_id>(uint32_t)INT32_MAX)
        return z_fail(ctx,Z_ERR_FRAME);

    uint32_t id=host->next_id++;
    ZValue *values=host->state+slot*host->slots_per_instance;
    unsigned char *flags=host->present+slot*host->slots_per_instance;
    memset(values,0,host->slots_per_instance*sizeof(*values));
    memset(flags,0,host->slots_per_instance);
    host->receivers[slot]=(ZReceiver){
        .id=id,.slots=values,.count=host->slots_per_instance,
        .present=flags,.present_count=host->slots_per_instance
    };
    host->builtin_instances[slot]=(ZBuiltinInstance){
        .id=id,.object=object,.x=x,.y=y,.depth=depth,.sprite=-1,
        .image_index=0,.image_speed=1,.scale_x=1,.scale_y=1,
        .angle=0,.visible=1,.has_visual=1
    };
    ZInstance instance={
        .id=id,.object=object,.x=x,.y=y,.depth=depth,.state=values
    };
    if(!z_instances_add(host->registry,instance)){
        memset(&host->receivers[slot],0,sizeof(host->receivers[slot]));
        memset(&host->builtin_instances[slot],0,sizeof(host->builtin_instances[slot]));
        memset(values,0,host->slots_per_instance*sizeof(*values));
        memset(flags,0,host->slots_per_instance);
        return z_fail(ctx,Z_ERR_FRAME);
    }

    /* The new Create event sees the new instance as self and the caller as other.
     * Reset event_active so this is a root dispatch even when creation is nested. */
    ZContext child=*ctx;
    child.self=values;child.self_count=host->slots_per_instance;child.self_id=id;
    child.other=ctx->self;child.other_count=ctx->self_count;child.other_id=ctx->self_id;
    child.struct_self=(ZValue){0};child.struct_other=(ZValue){0};
    child.local=NULL;child.local_count=0;child.args=NULL;child.arg_count=0;
    child.event_runtime=host->events;child.event_active=0;
    if(!z_event_dispatch(&child,host->events,object,0,0)){
        z_instances_destroy(host->registry,id);
        memset(&host->receivers[slot],0,sizeof(host->receivers[slot]));
        memset(&host->builtin_instances[slot],0,sizeof(host->builtin_instances[slot]));
        memset(values,0,host->slots_per_instance*sizeof(*values));
        memset(flags,0,host->slots_per_instance);
        return 0;
    }
    *out=z_i32((int32_t)id);
    return 1;
}

/* Bind caller-owned arrays. Their capacity is fixed for this room lifetime;
 * receiver_count and builtin_instance_count expose the whole zeroed table so
 * nested event contexts can see instances created by an inner callback. */
static inline int z_instance_host_bind(ZInstanceHost *host,ZContext *ctx,
                                       const ZEventRuntime *events,
                                       ZReceiver *receivers,
                                       ZBuiltinInstance *builtin_instances,
                                       ZValue *state,unsigned char *present,
                                       size_t capacity,size_t slots_per_instance){
    if(!host||!ctx||!events||!receivers||!builtin_instances||!state||!present||
       !ctx->instance_registry||!ctx->object_parents||!capacity||!slots_per_instance||
       capacity>SIZE_MAX/slots_per_instance||
       capacity>SIZE_MAX/slots_per_instance/sizeof(*state)||
       capacity>ctx->instance_registry->capacity/2||
       ctx->instance_registry->object_count!=events->object_count||
       ctx->object_count!=events->object_count)return 0;

    uint32_t max_id=100000;
    for(size_t i=0;i<capacity;i++){
        uint32_t rid=receivers[i].id,bid=builtin_instances[i].id;
        if(!rid&&!bid)continue;
        if(!rid||rid!=bid||!receivers[i].slots||!receivers[i].present||
           receivers[i].count!=slots_per_instance||
           receivers[i].present_count!=slots_per_instance)return 0;
        ZInstance *live=z_instances_find(ctx->instance_registry,rid);
        if(!live||live->object!=builtin_instances[i].object)return 0;
        if(rid>max_id)max_id=rid;
    }
    if(max_id>=(uint32_t)INT32_MAX)return 0;

    *host=(ZInstanceHost){
        .registry=ctx->instance_registry,.events=events,.receivers=receivers,
        .builtin_instances=builtin_instances,.state=state,.present=present,
        .capacity=capacity,.slots_per_instance=slots_per_instance,.next_id=max_id+1
    };
    ctx->receivers=receivers;ctx->receiver_count=capacity;
    ctx->builtin_instances=builtin_instances;ctx->builtin_instance_count=capacity;
    ctx->event_runtime=events;ctx->instance_host=host;
    ctx->create_depth=z_instance_host_create_depth;
    return 1;
}
#endif
