/* Caller-owned, room-scoped instance index. No interpreter or game assets.
 * Stable slots and insertion order; destroyed IDs cannot be reused in this
 * registry lifetime. State payload ownership remains with the caller. */
#ifndef ZERO_INSTANCE_REGISTRY_H
#define ZERO_INSTANCE_REGISTRY_H
#include <stddef.h>
#include <stdint.h>
typedef struct {
    uint32_t id,object;
    double x,y,depth;
    float scale_x,scale_y,rotation,image_speed;
    int32_t image_index;
    uint32_t color;
    void *state;
} ZInstance;
enum { Z_INSTANCE_EMPTY=0,Z_INSTANCE_LIVE=1,Z_INSTANCE_DEAD=2,Z_INSTANCE_INACTIVE=3,Z_INSTANCE_ACTIVATING=4 };
typedef struct { ZInstance value; unsigned status; } ZInstanceSlot;
typedef struct {
    ZInstanceSlot *slots;size_t *order;
    size_t capacity,used,alive,object_count;
} ZInstanceRegistry;
static inline int z_instances_init(ZInstanceRegistry *r,ZInstanceSlot *slots,size_t *order,size_t cap,size_t objects){
    if(!r||!slots||!order||cap<4||(cap&(cap-1))||cap>SIZE_MAX/sizeof(*slots)||!objects)return 0;
    for(size_t i=0;i<cap;i++)slots[i].status=Z_INSTANCE_EMPTY;
    *r=(ZInstanceRegistry){slots,order,cap,0,0,objects};return 1;
}
static inline ZInstanceSlot *z_instances_probe(ZInstanceRegistry *r,uint32_t id){
    if(!r||!r->slots||!r->capacity||!id)return NULL;
    size_t mask=r->capacity-1;
    size_t at=(size_t)(id*UINT32_C(2654435761))&mask;
    for(size_t i=0;i<r->capacity;i++,at=(at+1)&mask){
        ZInstanceSlot *s=&r->slots[at];
        if(s->status==Z_INSTANCE_EMPTY||s->value.id==id)return s;
    }return NULL;
}
static inline int z_instances_add(ZInstanceRegistry *r,ZInstance value){
    if(!r||!value.id||value.object>=r->object_count||r->used>=r->capacity/2)return 0;
    ZInstanceSlot *s=z_instances_probe(r,value.id);
    if(!s||s->status!=Z_INSTANCE_EMPTY)return 0;
    s->value=value;s->status=Z_INSTANCE_LIVE;
    r->order[r->used++]=(size_t)(s-r->slots);r->alive++;return 1;
}
static inline ZInstance *z_instances_find(ZInstanceRegistry *r,uint32_t id){
    ZInstanceSlot *s=z_instances_probe(r,id);
    return s&&s->status==Z_INSTANCE_LIVE?&s->value:NULL;
}
static inline void z_instances_finish_activation(ZInstanceRegistry *r){
    if(!r)return;
    for(size_t i=0;i<r->used;i++){
        ZInstanceSlot *slot=&r->slots[r->order[i]];
        if(slot->status==Z_INSTANCE_ACTIVATING){slot->status=Z_INSTANCE_LIVE;r->alive++;}
    }
}
static inline int z_instances_destroy(ZInstanceRegistry *r,uint32_t id){
    ZInstanceSlot *s=z_instances_probe(r,id);
    if(!s||s->status!=Z_INSTANCE_LIVE)return 0;
    s->status=Z_INSTANCE_DEAD;r->alive--;return 1;
}
/* Snapshot used at event-phase start; later insertions are outside snapshot.
 * Destroyed slots remain indexed but are not returned. */
static inline ZInstance *z_instances_at(ZInstanceRegistry *r,size_t ordinal){
    if(!r||ordinal>=r->used)return NULL;
    ZInstanceSlot *s=&r->slots[r->order[ordinal]];
    return s->status==Z_INSTANCE_LIVE?&s->value:NULL;
}
#endif
