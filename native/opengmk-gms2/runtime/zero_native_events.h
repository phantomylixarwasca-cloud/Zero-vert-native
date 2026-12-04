/* Experimental event dispatch: original object and CODE indices, explicit
 * receiver context, no opcode interpretation. Not a complete event scheduler. */
#ifndef ZERO_NATIVE_EVENTS_H
#define ZERO_NATIVE_EVENTS_H
#include "zero_native_runtime.h"
typedef struct {size_t owner;uint32_t kind,subtype;size_t first,count;} ZEvent;
typedef struct ZEventRuntime {
    const int32_t *parents;size_t object_count;
    const ZEvent *events;size_t event_count;
    const ZNativeCall *actions;size_t action_count;
} ZEventRuntime;
static inline const ZEvent *z_event_lookup(const ZEventRuntime *r,size_t owner,uint32_t kind,uint32_t subtype){
    for(size_t hops=0;hops<r->object_count&&owner<r->object_count;hops++){
        for(size_t j=0;j<r->event_count;j++){
            const ZEvent *e=&r->events[j];
            if(e->owner==owner&&e->kind==kind&&e->subtype==subtype&&e->count)return e;
        }
        int32_t parent=r->parents[owner];if(parent<0)return NULL;
        owner=(size_t)parent;
    }return NULL;
}
static inline int z_event_ready(const ZEventRuntime *r,const ZEvent *e){
    if(!e||e->first>r->action_count||e->count>r->action_count-e->first)return 0;
    for(size_t j=0;j<e->count;j++)if(!r->actions[e->first+j])return 0;
    return 1;
}
static inline int z_event_run(ZContext *c,const ZEventRuntime *r,const ZEvent *e){
    if(!z_event_ready(r,e)||c->call_depth>=128)return z_fail(c,Z_ERR_CALL);
    for(size_t j=0;j<e->count;j++){
        if(!z_tick(c))return 0;
        ZContext child=*c;child.event_runtime=r;child.event_owner=e->owner;
        child.event_kind=e->kind;child.event_subtype=e->subtype;child.event_active=1;
        child.call_depth++;child.local=NULL;child.local_count=0;child.args=NULL;child.arg_count=0;
        size_t with_base=child.with_runtime?child.with_runtime->depth:0;child.with_base_depth=with_base;
        ZValue out={0};int ok=r->actions[e->first+j](&child,NULL,0,&out);
        z_with_unwind(&child,with_base);
        if(!ok)return z_fail(c,Z_ERR_CALL);
    }return 1;
}
static inline int z_event_dispatch(ZContext *c,const ZEventRuntime *r,size_t object,uint32_t kind,uint32_t subtype){
    if(!r||object>=r->object_count||!c->self)return z_fail(c,Z_ERR_SCOPE);
    const ZEvent *e=z_event_lookup(r,object,kind,subtype);
    if(!e)return 1; /* No explicit code event. Default draw and other implicit
                      engine behavior are outside this diagnostic dispatcher. */
    if(!z_event_run(c,r,e))return 0;
    if(!c->event_active)z_instances_finish_activation(c->instance_registry);
    return 1;
}
static inline int z_event_inherited(ZContext *c){
    const ZEventRuntime *r=c->event_runtime;
    if(!c->event_active||!r||c->event_owner>=r->object_count)return z_fail(c,Z_ERR_SCOPE);
    int32_t parent=r->parents[c->event_owner];if(parent<0)return 1;
    const ZEvent *e=z_event_lookup(r,(size_t)parent,c->event_kind,c->event_subtype);
    if(!e)return 1;
    if(!z_event_run(c,r,e))return 0;
    if(c->inherited_runs)++*c->inherited_runs;
    return 1;
}
/* Only registered by the context-aware event linker, never as a generic
 * dependency. The active event and receiver come from the dispatcher. */
static inline int z_builtin_event_inherited(ZContext *c,const ZValue *a,size_t n,ZValue *out){
    (void)a;
    if(n!=0)return z_fail(c,Z_ERR_CALL);
    if(!z_event_inherited(c))return 0;
    *out=z_undefined();return 1;
}
#endif
