/* Diagnostic native frame scheduler, not full GML event semantics.
 * Existing live registry and caller-owned receiver state are reused.
 * No VM or opcode interpretation. Stop on unsupported explicit events.
 * The caller must discard partial state on failure; no transactional rollback.
 * Create/precreate, alarms, collisions, motion and implicit draw are separate. */
#ifndef ZERO_NATIVE_FRAME_H
#define ZERO_NATIVE_FRAME_H
#include "zero_instance_registry.h"
#include "zero_native_events.h"
typedef struct {
    size_t frames,phases,dispatched,implicit,blocked;
    uint32_t failed_id,failed_kind,failed_subtype;
    unsigned stopped;
} ZFrameStats;
static inline int z_frame_stop(ZFrameStats *s,ZContext *c,uint32_t id,uint32_t kind,uint32_t sub,unsigned error){
    s->stopped=1;s->blocked++;s->failed_id=id;s->failed_kind=kind;s->failed_subtype=sub;
    return z_fail(c,error);
}
static inline int z_frame_phase(ZInstanceRegistry *instances,const ZEventRuntime *events,ZContext *base,ZFrameStats *stats,uint32_t kind,uint32_t sub){
    if(!instances||!events||!base||!stats)return 0;
    if(stats->stopped)return 0;
    size_t snapshot=instances->used;
    /* Preflight every explicit event in this phase before running any.
     * This checks callable actions, not the success of nested operations. */
    for(size_t i=0;i<snapshot;i++){
        ZInstance *inst=z_instances_at(instances,i);if(!inst)continue;
        if(inst->object>=events->object_count)return z_frame_stop(stats,base,inst->id,kind,sub,Z_ERR_SCOPE);
        const ZEvent *e=z_event_lookup(events,inst->object,kind,sub);
        if(!e)continue;
        const ZReceiver *receiver=z_find_receiver(base,inst->id);
        if(!receiver||!receiver->slots)return z_frame_stop(stats,base,inst->id,kind,sub,Z_ERR_SCOPE);
        if(!z_event_ready(events,e))return z_frame_stop(stats,base,inst->id,kind,sub,Z_ERR_CALL);
    }
    for(size_t i=0;i<snapshot;i++){
        ZInstance *inst=z_instances_at(instances,i);if(!inst)continue;
        const ZEvent *e=z_event_lookup(events,inst->object,kind,sub);
        if(!e){stats->implicit++;continue;}
        const ZReceiver *receiver=z_find_receiver(base,inst->id);
        if(!receiver||!receiver->slots)return z_frame_stop(stats,base,inst->id,kind,sub,Z_ERR_SCOPE);
        ZContext c=*base;
        c.struct_self=(ZValue){0};c.struct_other=(ZValue){0};
        c.self=receiver->slots;c.self_count=receiver->count;c.self_id=inst->id;
        c.other=NULL;c.other_count=0;c.other_id=0;c.local=NULL;c.local_count=0;c.args=NULL;c.arg_count=0;
        if(!z_event_dispatch(&c,events,inst->object,kind,sub))
            return z_frame_stop(stats,base,inst->id,kind,sub,Z_ERR_CALL);
        stats->dispatched++;
    }
    stats->phases++;return 1;
}
static inline int z_frame_step(ZInstanceRegistry *instances,const ZEventRuntime *events,ZContext *base,ZFrameStats *stats){
    if(!stats||stats->stopped)return 0;
    /* GML step event subtypes: begin=1, normal=0, end=2. */
    if(!z_frame_phase(instances,events,base,stats,3,1))return 0;
    if(!z_time_sources_tick(base))return z_frame_stop(stats,base,0,3,0,Z_ERR_CALL);
    if(!z_frame_phase(instances,events,base,stats,3,0)||
       !z_frame_phase(instances,events,base,stats,3,2))return 0;
    stats->frames++;return 1;
}
#endif
