/* Experimental tagged-value native ABI. Not a complete GML runtime.
 * No opcode dispatch, VM or fallback; each generated operation calls a specific helper.
 * Unsupported value combinations return explicit failure. */
#ifndef ZERO_NATIVE_RUNTIME_H
#define ZERO_NATIVE_RUNTIME_H
#include "zero_instance_registry.h"
#include <stdint.h>
#include <stdlib.h>
#include <stdio.h>
#include <stddef.h>
#include <string.h>
#include <limits.h>
#include <math.h>
typedef enum { Z_UNDEFINED=0,Z_I32,Z_I64,Z_REAL,Z_BOOL,Z_STRING,Z_FUNCTION,Z_RECEIVER,Z_METHOD,Z_ASSET,Z_ARRAY,Z_STRUCT,Z_CONSTRUCTOR_SCOPE,Z_STRUCT_METHOD,Z_STATIC_METHOD } ZTag;
typedef struct { ZTag tag; union { int32_t i; int64_t l; double d; uint32_t str; struct {uint32_t function,receiver;} method; } v; } ZValue;
enum { Z_WITH_DEPTH_CAP=16, Z_WITH_INSTANCE_CAP=512 };
typedef struct {
    uint32_t ids[Z_WITH_INSTANCE_CAP];
    size_t count,index;
    ZValue outer_struct_self,outer_struct_other;
    uint32_t outer_self_id,outer_other_id;
    ZValue *outer_self,*outer_other;
    size_t outer_self_count,outer_other_count;
} ZWithFrame;
typedef struct { ZWithFrame frames[Z_WITH_DEPTH_CAP]; size_t depth; } ZWithRuntime;
typedef struct {uint32_t string_id;size_t slot;} ZGlobalName;
typedef struct {uint32_t string_id;size_t slot;} ZInstanceName;
typedef struct {uint32_t id;ZValue *slots;size_t count;unsigned char *present;size_t present_count;} ZReceiver;
/* Bounded caller-owned array arena for native diagnostics; no GC or COW. */
#define Z_ARRAY_CAP 32
#define Z_ARRAY_LEN 256
typedef struct {size_t length;ZValue items[Z_ARRAY_LEN];} ZArray;
typedef struct {size_t used;ZArray arrays[Z_ARRAY_CAP];} ZArrayArena;
/* Bounded mutable struct arena for native diagnostics. Field names are exact
 * STRG string IDs. No inheritance, methods, static fields, or GC is implied. */
#define Z_STRUCT_CAP 32
#define Z_STRUCT_FIELDS 65536 /* Maximum fields per structure; allocated on demand. */
typedef struct {uint32_t name;ZValue value;unsigned present;} ZStructField;
typedef struct {size_t used,capacity,constructor;const void *constructor_static_owner;unsigned has_constructor;ZStructField *fields;} ZStruct;
typedef struct {size_t used;ZStruct structs[Z_STRUCT_CAP];} ZStructArena;
/* Temporary bounded string storage. High-bit IDs identify owned runtime
 * strings; original STRG indices are resolved by a caller-owned lookup.
 * The arena has no GC and must live as long as its string handles. */
#define Z_STRING_DYNAMIC UINT32_C(0x80000000)
#define Z_STRING_CAP 128
#define Z_STRING_BYTES 1024
typedef struct {size_t length;char bytes[Z_STRING_BYTES];} ZOwnedString;
typedef struct {size_t used;ZOwnedString strings[Z_STRING_CAP];} ZStringArena;
typedef int (*ZLiteralLookup)(void *,uint32_t,const char **,size_t *);
/* Read-only snapshot, keyed by receiver identity. No fabricated defaults. */
typedef struct {uint32_t id,object;double x,y,depth;int32_t sprite;double image_index,image_speed,scale_x,scale_y,angle;unsigned visible,has_visual;} ZBuiltinInstance;
typedef struct {uint32_t id,width,height,speed;} ZBuiltinRoom;
typedef FILE *(*ZTextOpen)(const char *root,const char *path,size_t length);
typedef struct {
    FILE *handles[32];
    ZTextOpen open_write,open_append;
} ZTextFiles;
struct ZEventRuntime;
typedef struct ZContext ZContext;
typedef int (*ZNativeCall)(ZContext *,const ZValue *,size_t,ZValue *);
typedef int (*ZInstanceCreateDepth)(ZContext *,double,double,double,uint32_t,ZValue *);
/* Sparse function-scoped state, owned by a single game session. SIZE_MAX is
 * reserved for the initialization flag; variable slots come from the VARI table. */
typedef struct {const void *owner;size_t slot;ZValue value;} ZStaticSlot;
typedef struct {size_t used;ZStaticSlot slots[1024];} ZStaticStore;
typedef struct ZMapEntry {ZValue key,value;struct ZMapEntry *next;} ZMapEntry;
typedef struct {ZMapEntry *entries;int live;} ZMap;
typedef struct {ZMap slots[128];} ZMapStore;
/* Session-owned frame timer subset; IDs 0 and 1 are built-in roots. */
#define Z_TIMER_CAP 64
typedef struct {ZValue callback,args;uint64_t period,due;int32_t repetitions,remaining;unsigned running;} ZTimeSource;
typedef struct {uint64_t tick;size_t used;ZTimeSource slots[Z_TIMER_CAP];} ZTimeSources;
struct ZContext {
    ZMapStore *maps;
    ZTimeSources *time_sources;
    const size_t *local_aliases; size_t local_alias_count;
    ZStaticStore *statics;const void *static_owner;
    ZValue *local; size_t local_count; ZValue *global; size_t global_count;
    ZValue *self; size_t self_count; ZValue *other; size_t other_count;
    const ZValue *args; size_t arg_count; ZValue *writable_args;
    const ZReceiver *receivers; size_t receiver_count; uint32_t self_id,other_id;
    ZInstanceRegistry *instance_registry; ZWithRuntime *with_runtime;
    ZInstanceCreateDepth create_depth; /* Host-owned allocation and immediate Create dispatch. */
    void *instance_host; /* Optional platform-owned dynamic instance allocator. */
    const int32_t *object_parents; size_t object_count; size_t with_base_depth;
    size_t sprite_count; unsigned sprite_catalog_ready; const uint32_t *sprite_names;
    unsigned *error; /* First failure, shared by nested calls. */
    const ZNativeCall *functions; size_t function_count;
    unsigned call_depth;
    size_t active_function;
    const struct ZEventRuntime *event_runtime;
    size_t *inherited_runs; /* Optional diagnostic counter for completed parent handlers. */
    size_t event_owner; uint32_t event_kind,event_subtype; unsigned event_active;
    const ZBuiltinInstance *builtin_instances;size_t builtin_instance_count;
    const ZBuiltinRoom *builtin_room;
    const char *const *launch_argv; size_t launch_argc; /* argv[0] is the executable. */
    ZValue struct_self,struct_other;
    ZTextFiles *text_files;
    FILE *debug_output;
    unsigned date_utc; /* GML defaults to local time. */
    const double *gui_size; /* Logical GUI width and height supplied by the host. */
    const ZGlobalName *global_names;size_t global_name_count;
    unsigned char *global_present;size_t global_present_count;
    const ZInstanceName *instance_names;size_t instance_name_count;
    const ZInstanceName *static_names;size_t static_name_count;
    ZArrayArena *array_arena;
    ZStructArena *struct_arena;
    ZStringArena *string_arena;
    ZLiteralLookup literal_lookup;void *literal_user;
    int (*file_exists)(const char *,const char *,size_t);
    const char *program_directory; /* Directory containing the imported game files. */
    const char *save_directory;size_t save_directory_length;
    const uint64_t *current_time_ms; /* Host-provided elapsed game time; absent means unsupported. */
    const unsigned *debug_mode; /* Host-provided GameMaker debug-mode flag; absent means unsupported. */
    size_t *fuel; /* Optional shared execution budget for diagnostics. */
};
static inline void z_with_unwind(ZContext *c,size_t base_depth);
enum { Z_ERR_NONE=0,Z_ERR_FUEL,Z_ERR_CALL,Z_ERR_SCOPE,Z_ERR_UNINITIALIZED,Z_ERR_VALUE,Z_ERR_CONDITION,Z_ERR_FRAME,Z_ERR_COUNT };
static inline int z_fail(ZContext *c,unsigned error){if(c->error&&!*c->error)*c->error=error;return 0;}
static inline int z_tick(ZContext *c){if(!c->fuel)return 1;if(!*c->fuel)return z_fail(c,Z_ERR_FUEL);--*c->fuel;return 1;}
/* Native function registry, not an opcode dispatcher. Missing functions fail explicitly.
 * The registered callee owns its local frame; arguments are copied before output aliases stack. */
static inline int z_call(ZContext *c,size_t id,const ZValue *stack,size_t n,ZValue *out){
    if(!c->functions||id>=c->function_count||!c->functions[id]||n>64||c->call_depth>=128)return z_fail(c,Z_ERR_CALL);
    ZValue args[64],result={0};
    for(size_t i=0;i<n;i++)args[i]=stack[n-1-i];
    size_t with_base=c->with_runtime?c->with_runtime->depth:0;
    ZContext child=*c;child.local=NULL;child.local_count=0;child.args=args;child.arg_count=n;child.writable_args=args;child.call_depth++;child.active_function=id;child.with_base_depth=with_base;
    int ok=c->functions[id](&child,args,n,&result);
    z_with_unwind(&child,with_base);
    if(!ok)return z_fail(c,Z_ERR_CALL);
    *out=result;return 1;
}
static inline ZValue z_i32(int32_t x){ZValue v={.tag=Z_I32,.v.i=x};return v;}
static inline ZValue z_i64(int64_t x){ZValue v={.tag=Z_I64,.v.l=x};return v;}
static inline ZValue z_real(uint64_t bits){ZValue v={.tag=Z_REAL};memcpy(&v.v.d,&bits,8);return v;}
static inline int z_string_intern(ZContext *c,const char *bytes,size_t length,ZValue *out){
    if(!c->string_arena)return z_fail(c,Z_ERR_SCOPE);
    if(!bytes||length>=Z_STRING_BYTES||memchr(bytes,0,length))return z_fail(c,Z_ERR_VALUE);
    ZStringArena *arena=c->string_arena;
    for(size_t i=0;i<arena->used;i++){
        if(arena->strings[i].length==length&&!memcmp(arena->strings[i].bytes,bytes,length)){
            *out=(ZValue){.tag=Z_STRING,.v.str=Z_STRING_DYNAMIC|(uint32_t)i};return 1;
        }
    }
    if(arena->used>=Z_STRING_CAP)return z_fail(c,Z_ERR_VALUE);
    size_t i=arena->used++;ZOwnedString *s=&arena->strings[i];
    s->length=length;memcpy(s->bytes,bytes,length);s->bytes[length]=0;
    *out=(ZValue){.tag=Z_STRING,.v.str=Z_STRING_DYNAMIC|(uint32_t)i};return 1;
}
static inline int z_string_view(ZContext *c,ZValue v,const char **bytes,size_t *length){
    if(v.tag!=Z_STRING)return z_fail(c,Z_ERR_VALUE);
    if(v.v.str&Z_STRING_DYNAMIC){
        uint32_t i=v.v.str&~Z_STRING_DYNAMIC;
        if(!c->string_arena||i>=c->string_arena->used||i>=Z_STRING_CAP)return z_fail(c,Z_ERR_SCOPE);
        *bytes=c->string_arena->strings[i].bytes;*length=c->string_arena->strings[i].length;return 1;
    }
    if(!c->literal_lookup||!c->literal_lookup(c->literal_user,v.v.str,bytes,length)||!*bytes)return z_fail(c,Z_ERR_SCOPE);
    return 1;
}
static inline int z_builtin_state(ZContext *c,unsigned field,ZValue *out){
    /* GML undefined is a value constant, not receiver-backed state. */
    if(field==15){*out=(ZValue){0};return 1;}
    if(field==16){
        if(!c->current_time_ms)return z_fail(c,Z_ERR_SCOPE);
        if(*c->current_time_ms>UINT64_C(9007199254740991))return z_fail(c,Z_ERR_VALUE);
        *out=(ZValue){.tag=Z_REAL,.v.d=(double)*c->current_time_ms};return 1;
    }
    if(field==17){
        if(!c->debug_mode)return z_fail(c,Z_ERR_SCOPE);
        *out=(ZValue){.tag=Z_BOOL,.v.i=!!*c->debug_mode};return 1;
    }
    if(field==19){
        if(!c->program_directory)return z_fail(c,Z_ERR_SCOPE);
        return z_string_intern(c,c->program_directory,strlen(c->program_directory),out);
    }
    if(field==18){
        /* Host provides the actual app-private save directory, including its
         * trailing separator. Never synthesize a path or access a file here. */
        if(!c->save_directory||!c->save_directory_length)return z_fail(c,Z_ERR_SCOPE);
        return z_string_intern(c,c->save_directory,c->save_directory_length,out);
    }
    if(field<4||(field>=8&&field<=14)){
        if(!c->self_id||!c->builtin_instances)return z_fail(c,Z_ERR_SCOPE);
        for(size_t j=0;j<c->builtin_instance_count;j++){
            const ZBuiltinInstance *i=&c->builtin_instances[j];if(i->id!=c->self_id)continue;
            if(field<2){double v=field==0?i->x:i->y;if(!isfinite(v))return z_fail(c,Z_ERR_VALUE);*out=(ZValue){.tag=Z_REAL,.v.d=v};return 1;}
            if(field>=8){
                if(!i->has_visual)return z_fail(c,Z_ERR_SCOPE);
                if(field==8){*out=z_i32(i->sprite);return 1;}
                if(field==11){*out=(ZValue){.tag=Z_BOOL,.v.i=!!i->visible};return 1;}
                double v=field==9?i->image_index:field==10?i->image_speed:field==12?i->scale_x:field==13?i->scale_y:i->angle;
                if(!isfinite(v))return z_fail(c,Z_ERR_VALUE);
                *out=(ZValue){.tag=Z_REAL,.v.d=v};return 1;
            }
            uint32_t v=field==2?i->id:i->object;if(v>INT32_MAX)return z_fail(c,Z_ERR_VALUE);
            *out=z_i32((int32_t)v);return 1;
        }
        return z_fail(c,Z_ERR_SCOPE);
    }
    if(field>7||!c->builtin_room)return z_fail(c,Z_ERR_SCOPE);
    const ZBuiltinRoom *r=c->builtin_room;
    uint32_t v=field==4?r->id:field==5?r->width:field==6?r->height:r->speed;
    if(v>INT32_MAX)return z_fail(c,Z_ERR_VALUE);
    *out=z_i32((int32_t)v);return 1;
}
static inline ZValue z_string(uint32_t x){ZValue v={.tag=Z_STRING,.v.str=x};return v;}
/* Function identity is an opaque token, never an address or numeric value.
 * Binding methods and dynamic invocation require separate runtime support. */
/* Encoded resource reference retains type and index; no numeric coercion. */
static inline ZValue z_asset(uint32_t id){ZValue v={.tag=Z_ASSET,.v.str=id};return v;}
static inline ZValue z_function(uint32_t id){ZValue v={.tag=Z_FUNCTION,.v.str=id};return v;}
static inline ZValue z_receiver(uint32_t id){ZValue v={.tag=Z_RECEIVER,.v.str=id};return v;}
static inline ZValue z_method(uint32_t function,uint32_t receiver){ZValue v={.tag=Z_METHOD,.v.method={function,receiver}};return v;}
static inline const ZReceiver *z_find_receiver(const ZContext *c,uint32_t id){
    if(!id||!c->receivers)return NULL;
    for(size_t i=0;i<c->receiver_count;i++)if(c->receivers[i].id==id)return &c->receivers[i];
    return NULL;
}
/* GML with-contexts snapshot matching live instance IDs. Destroyed instances
 * are skipped; newly created instances are not appended to an active loop. */
static inline void z_with_restore(ZContext *c,const ZWithFrame *f){
    c->struct_self=f->outer_struct_self;c->struct_other=f->outer_struct_other;
    c->self_id=f->outer_self_id;c->self=f->outer_self;c->self_count=f->outer_self_count;
    c->other_id=f->outer_other_id;c->other=f->outer_other;c->other_count=f->outer_other_count;
}
static inline void z_with_unwind(ZContext *c,size_t base_depth){
    if(!c||!c->with_runtime)return;
    while(c->with_runtime->depth>base_depth){
        ZWithFrame *f=&c->with_runtime->frames[c->with_runtime->depth-1];
        z_with_restore(c,f);c->with_runtime->depth--;
    }
}
static inline int z_with_object_matches(const ZContext *c,uint32_t actual,uint32_t wanted){
    if(actual==wanted)return 1;
    if(!c->object_parents||!c->object_count||actual>=c->object_count)return 0;
    for(size_t hops=0;hops<c->object_count;hops++){
        int32_t parent=c->object_parents[actual];
        if(parent<0)return 0;
        if((uint32_t)parent==wanted)return 1;
        if((uint32_t)parent>=c->object_count)return 0;
        actual=(uint32_t)parent;
    }
    return 0;
}
static inline int z_with_add_id(ZContext *c,ZWithFrame *f,uint32_t id){
    if(!id||!z_instances_find(c->instance_registry,id))return 1;
    const ZReceiver *r=z_find_receiver(c,id);
    if(!r||!r->slots)return z_fail(c,Z_ERR_SCOPE);
    if(f->count>=Z_WITH_INSTANCE_CAP)return z_fail(c,Z_ERR_FRAME);
    f->ids[f->count++]=id;return 1;
}
static inline int z_with_set_current(ZContext *c,const ZWithFrame *f,uint32_t id){
    const ZReceiver *r=z_find_receiver(c,id);
    if(!r||!r->slots)return z_fail(c,Z_ERR_SCOPE);
    c->struct_other=f->outer_struct_self;c->struct_self=(ZValue){0};
    c->self_id=id;c->self=r->slots;c->self_count=r->count;
    c->other_id=f->outer_self_id;c->other=f->outer_self;c->other_count=f->outer_self_count;
    return 1;
}
/* Targets: self/other/all/noone, exact instance IDs, object IDs, or a
 * pushref object asset (asset type 0 in the high byte, index in low 24 bits). */
static inline int z_with_enter(ZContext *c,ZValue target,int *entered){
    if(!c||!entered||!c->instance_registry||!c->with_runtime)return z_fail(c,Z_ERR_SCOPE);
    *entered=0;
    if(c->with_runtime->depth>=Z_WITH_DEPTH_CAP)return z_fail(c,Z_ERR_FRAME);
    ZWithFrame *f=&c->with_runtime->frames[c->with_runtime->depth];
    memset(f,0,sizeof *f);
    f->outer_struct_self=c->struct_self;f->outer_struct_other=c->struct_other;
    f->outer_self_id=c->self_id;f->outer_other_id=c->other_id;
    f->outer_self=c->self;f->outer_other=c->other;
    f->outer_self_count=c->self_count;f->outer_other_count=c->other_count;
    /* A struct target enters exactly once, without an instance-registry ID. */
    if(target.tag==Z_I32&&target.v.i==-1&&c->struct_self.tag==Z_STRUCT)target=c->struct_self;
    if(target.tag==Z_I32&&target.v.i==-2&&c->struct_other.tag==Z_STRUCT)target=c->struct_other;
    if(target.tag==Z_STRUCT){
        if(!c->struct_arena||target.v.str>=c->struct_arena->used||target.v.str>=Z_STRUCT_CAP)return z_fail(c,Z_ERR_SCOPE);
        c->struct_other=c->struct_self;c->struct_self=target;
        c->other=c->self;c->other_count=c->self_count;c->other_id=c->self_id;
        c->self=NULL;c->self_count=0;c->self_id=0;
        c->with_runtime->depth++;*entered=1;return 1;
    }
    int all=0,none=0,by_object=0;uint32_t exact=0,object=0;
    if(target.tag==Z_RECEIVER)exact=target.v.str;
    else if(target.tag==Z_I32){
        int32_t value=target.v.i;
        if(value==-1)exact=c->self_id;
        else if(value==-2)exact=c->other_id;
        else if(value==-3)all=1;
        else if(value==-4)none=1;
        else if(value>=100000)exact=(uint32_t)value;
        else if(value>=0&&(uint32_t)value<c->instance_registry->object_count){by_object=1;object=(uint32_t)value;}
        else return z_fail(c,Z_ERR_VALUE);
    }else if(target.tag==Z_ASSET){
        uint32_t type=target.v.str>>24,index=target.v.str&UINT32_C(0x00ffffff);
        if(type!=0||index>=c->instance_registry->object_count)return z_fail(c,Z_ERR_VALUE);
        by_object=1;object=index;
    }else return z_fail(c,Z_ERR_VALUE);
    if(!none){
        if(all||by_object){
            for(size_t i=0;i<c->instance_registry->used;i++){
                ZInstance *inst=z_instances_at(c->instance_registry,i);if(!inst)continue;
                if(all||z_with_object_matches(c,inst->object,object)){
                    if(!z_with_add_id(c,f,inst->id))return 0;
                }
            }
        }else if(exact&&!z_with_add_id(c,f,exact))return 0;
    }
    if(!f->count)return 1;
    f->index=0;c->with_runtime->depth++;
    if(!z_with_set_current(c,f,f->ids[0])){
        c->with_runtime->depth--;z_with_restore(c,f);return 0;
    }
    *entered=1;return 1;
}
static inline int z_with_next(ZContext *c,int *again){
    if(!c||!again||!c->with_runtime||c->with_runtime->depth<=c->with_base_depth)return z_fail(c,Z_ERR_SCOPE);
    *again=0;ZWithFrame *f=&c->with_runtime->frames[c->with_runtime->depth-1];
    while(f->index+1<f->count){
        uint32_t id=f->ids[++f->index];
        if(!z_instances_find(c->instance_registry,id))continue;
        if(!z_with_set_current(c,f,id))return 0;
        *again=1;return 1;
    }
    z_with_restore(c,f);c->with_runtime->depth--;return 1;
}
static inline int z_with_exit(ZContext *c){
    if(!c||!c->with_runtime||c->with_runtime->depth<=c->with_base_depth)return z_fail(c,Z_ERR_SCOPE);
    ZWithFrame *f=&c->with_runtime->frames[c->with_runtime->depth-1];
    z_with_restore(c,f);c->with_runtime->depth--;return 1;
}
/* Invoke only registered, live receiver identities. Caller context stays intact.
 * No bytecode dispatch; unresolved functions and expired identities fail. */
static inline ZStruct *z_struct_get(ZContext *,ZValue);
static inline int z_invoke_method(ZContext *c,ZValue method,const ZValue *stack,size_t n,ZValue *out){
    /* A static method is shared by the constructor, not bound to the first struct. */
    if(method.tag==Z_STATIC_METHOD){
        if(z_struct_get(c,c->struct_self)){
            method.tag=Z_STRUCT_METHOD;method.v.method.receiver=c->struct_self.v.str;
        }else if(z_find_receiver(c,c->self_id)){
            method.tag=Z_METHOD;method.v.method.receiver=c->self_id;
        }else return z_fail(c,Z_ERR_SCOPE);
    }
    if(method.tag==Z_STRUCT_METHOD){
        ZValue target={.tag=Z_STRUCT,.v.str=method.v.method.receiver};
        if(!z_struct_get(c,target))return z_fail(c,Z_ERR_SCOPE);
        ZContext bound=*c;
        bound.struct_other=c->struct_self;bound.struct_self=target;
        bound.other=c->self;bound.other_count=c->self_count;bound.other_id=c->self_id;
        bound.self=NULL;bound.self_count=0;bound.self_id=0;
        return z_call(&bound,method.v.method.function,stack,n,out);
    }
    if(method.tag!=Z_METHOD)return z_fail(c,Z_ERR_VALUE);
    const ZReceiver *r=z_find_receiver(c,method.v.method.receiver);
    if(!r)return z_fail(c,Z_ERR_SCOPE);
    ZContext bound=*c;
    bound.struct_other=c->struct_self;bound.struct_self=(ZValue){0};
    bound.other=c->self;bound.other_count=c->self_count;bound.other_id=c->self_id;
    bound.self=r->slots;bound.self_count=r->count;bound.self_id=r->id;
    return z_call(&bound,method.v.method.function,stack,n,out);
}
static inline ZValue z_bool(int x){ZValue v={.tag=Z_BOOL,.v.i=!!x};return v;}
static inline ZValue z_undefined(void){ZValue v={0};return v;}
/* Undefined is currently the only representable nullish value. A future pointer_null
 * tag must be added explicitly; numeric zero and invalid handles are not nullish. */
static inline ZValue z_is_nullish(ZValue v){return z_bool(v.tag==Z_UNDEFINED);}
static inline int z_number(ZValue v,double *out){
    if(v.tag==Z_REAL)*out=v.v.d;else if(v.tag==Z_I32)*out=v.v.i;else if(v.tag==Z_BOOL)*out=v.v.i;
    else { return 0; }
    return 1;
}
/* Explicit caller-provided state, not a live game instance registry. */
static inline ZValue *z_slot(ZContext *c,int scope,size_t id){
    if(scope==-7&&id<c->local_alias_count&&c->local_aliases&&c->local_aliases[id])
        id=c->local_aliases[id]-1;
    if(scope==-7&&c->local&&id<c->local_count)return &c->local[id];
    if(scope==-5&&c->global&&id<c->global_count)return &c->global[id];
    if(scope==-1&&c->self&&id<c->self_count)return &c->self[id];
    if(scope==-2&&c->other&&id<c->other_count)return &c->other[id];
    return NULL;
}
static inline int z_struct_slot_access(ZContext *,ZValue,size_t,ZValue *,int);
static inline ZValue *z_static_slot(ZContext *c,size_t id,int create){
    if(!c->statics||!c->static_owner)return NULL;
    ZStaticStore *s=c->statics;
    for(size_t i=0;i<s->used;i++){
        if(s->slots[i].owner==c->static_owner&&s->slots[i].slot==id)return &s->slots[i].value;
    }
    if(!create||s->used==sizeof(s->slots)/sizeof(s->slots[0]))return NULL;
    ZStaticSlot *entry=&s->slots[s->used++];
    *entry=(ZStaticSlot){.owner=c->static_owner,.slot=id};
    return &entry->value;
}
static inline int z_static_initialized(ZContext *c,ZValue *out){
    if(!c->statics||!c->static_owner)return z_fail(c,Z_ERR_SCOPE);
    *out=z_bool(z_static_slot(c,SIZE_MAX,0)!=NULL);
    return 1;
}
static inline int z_load(ZContext *c,int scope,size_t id,ZValue *out){
    if(scope==-16){
        ZValue *p=z_static_slot(c,id,0);
        if(!p)return z_fail(c,Z_ERR_UNINITIALIZED);
        *out=*p;return 1;
    }
    ZValue target=scope==-1?c->struct_self:scope==-2?c->struct_other:(ZValue){0};
    if(target.tag==Z_STRUCT)return z_struct_slot_access(c,target,id,out,0);
    ZValue *p=z_slot(c,scope,id);if(!p)return z_fail(c,Z_ERR_SCOPE);
    if(scope==-5&&c->global_present){
        if(id>=c->global_present_count)return z_fail(c,Z_ERR_SCOPE);
        if(!c->global_present[id])return z_fail(c,Z_ERR_UNINITIALIZED);
    }else if(scope==-1||scope==-2){
        const ZReceiver *r=z_find_receiver(c,scope==-1?c->self_id:c->other_id);
        if(r&&r->present){
            if(id>=r->present_count)return z_fail(c,Z_ERR_SCOPE);
            if(!r->present[id])return z_fail(c,Z_ERR_UNINITIALIZED);
        }else if(p->tag==Z_UNDEFINED)return z_fail(c,Z_ERR_UNINITIALIZED);
    }else if(p->tag==Z_UNDEFINED)return z_fail(c,Z_ERR_UNINITIALIZED);
    *out=*p;return 1;
}
static inline int z_arg(ZContext *c,size_t id,ZValue *out){
    if(!c->args||id>=c->arg_count)return z_fail(c,Z_ERR_SCOPE);
    /* A supplied undefined value is a valid GML argument, unlike a missing slot. */
    *out=c->args[id];return 1;
}
/* Only the owned copy of the current call may be modified. */
static inline int z_arg_store(ZContext *c,size_t id,ZValue v){
    if(!c->writable_args||c->args!=c->writable_args||id>=c->arg_count)return z_fail(c,Z_ERR_SCOPE);
    c->writable_args[id]=v;return 1;
}
static inline int z_store(ZContext *c,int scope,size_t id,ZValue v){
    if(scope==-16){
        ZValue *p=z_static_slot(c,id,1);
        if(!p)return z_fail(c,Z_ERR_SCOPE);
        *p=v;return 1;
    }
    ZValue target=scope==-1?c->struct_self:scope==-2?c->struct_other:(ZValue){0};
    if(target.tag==Z_STRUCT)return z_struct_slot_access(c,target,id,&v,1);
    ZValue *p=z_slot(c,scope,id);if(!p)return z_fail(c,Z_ERR_SCOPE);
    if(scope==-5&&c->global_present){
        if(id>=c->global_present_count)return z_fail(c,Z_ERR_SCOPE);
        c->global_present[id]=1;
    }else if(scope==-1||scope==-2){
        const ZReceiver *r=z_find_receiver(c,scope==-1?c->self_id:c->other_id);
        if(r&&r->present){
            if(id>=r->present_count)return z_fail(c,Z_ERR_SCOPE);
            r->present[id]=1;
        }
    }
    *p=v;return 1;
}
/* Only explicit self/other/global/local integer scopes, and integral indices.
 * Positive object IDs and stacktop dynamic receivers are not resolved here. */
/* The canonical argument array is a view of this call's arguments, not
 * an instance variable or heap allocation. Explicit undefined is valid. */
static inline int z_argument_array_load(ZContext *c,ZValue receiver,ZValue index,ZValue *out){
    if(receiver.tag!=Z_I32||receiver.v.i!=-15)return z_fail(c,Z_ERR_SCOPE);
    if(index.tag!=Z_I32||index.v.i<0||!c->args||(size_t)index.v.i>=c->arg_count)return z_fail(c,Z_ERR_VALUE);
    *out=c->args[index.v.i];return 1;
}
static inline int z_array_address(ZContext *c,ZValue receiver,ZValue index,int *scope,size_t *idx){
    if(receiver.tag!=Z_I32||index.tag!=Z_I32||index.v.i<0||index.v.i>=Z_ARRAY_LEN)return z_fail(c,Z_ERR_VALUE);
    int s=receiver.v.i;
    if(s==-6)s=-1; /* builtin selector used for ordinary self arrays */
    if(s!=-1&&s!=-2&&s!=-5&&s!=-7)return z_fail(c,Z_ERR_SCOPE);
    *scope=s;*idx=(size_t)index.v.i;return 1;
}
static inline ZArray *z_array_get(ZContext *c,ZValue v){
    if(!c->array_arena||v.tag!=Z_ARRAY||v.v.str>=c->array_arena->used||v.v.str>=Z_ARRAY_CAP)return NULL;
    return &c->array_arena->arrays[v.v.str];
}

static inline ZStruct *z_struct_get(ZContext *c,ZValue v){
    if(!c->struct_arena||v.tag!=Z_STRUCT||v.v.str>=c->struct_arena->used||v.v.str>=Z_STRUCT_CAP)return NULL;
    return &c->struct_arena->structs[v.v.str];
}
static inline int z_ctor_set_static(ZContext *c){
    ZStruct *s=z_struct_get(c,c->struct_self);
    if(!s||!c->call_depth)return z_fail(c,Z_ERR_SCOPE);
    s->constructor=c->active_function;s->constructor_static_owner=c->static_owner;s->has_constructor=1;
    return 1;
}
static inline int z_struct_new(ZContext *c,ZValue *out){
    if(!c->struct_arena||c->struct_arena->used>=Z_STRUCT_CAP)return z_fail(c,Z_ERR_SCOPE);
    uint32_t id=(uint32_t)c->struct_arena->used++;
    memset(&c->struct_arena->structs[id],0,sizeof(ZStruct));
    *out=(ZValue){.tag=Z_STRUCT,.v.str=id};return 1;
}
static inline void z_structs_cleanup(ZStructArena *a){
    if(!a)return;
    for(size_t i=0;i<a->used;i++){free(a->structs[i].fields);memset(&a->structs[i],0,sizeof a->structs[i]);}
    a->used=0;
}
static inline int z_struct_reserve(ZStruct *s,size_t needed){
    if(needed>Z_STRUCT_FIELDS)return 0;
    if(needed<=s->capacity)return 1;
    size_t cap=s->capacity?s->capacity:16;
    while(cap<needed)cap*=2;
    ZStructField *fields=realloc(s->fields,cap*sizeof *fields);
    if(!fields)return 0;
    s->fields=fields;s->capacity=cap;return 1;
}
static inline size_t z_struct_find(const ZStruct *s,uint32_t name){
    if(!s)return SIZE_MAX;
    for(size_t i=0;i<s->used;i++)if(s->fields[i].present&&s->fields[i].name==name)return i;
    return SIZE_MAX;
}

static inline int z_struct_slot_access(ZContext *c,ZValue receiver,size_t slot,ZValue *value,int write){
    ZStruct *s=z_struct_get(c,receiver);
    if(!s)return z_fail(c,Z_ERR_SCOPE);
    for(size_t i=0;i<c->instance_name_count;i++){
        if(c->instance_names[i].slot!=slot)continue;
        uint32_t name=c->instance_names[i].string_id;
        size_t field=z_struct_find(s,name);
        if(field==SIZE_MAX){
            if(!write){
                /* Read inherited static members only from the exact constructor. */
                if(s->has_constructor&&s->constructor_static_owner&&c->statics&&c->static_names){
                    ZContext owner=*c;owner.static_owner=s->constructor_static_owner;
                    for(size_t j=0;j<c->static_name_count;j++){
                        if(c->static_names[j].string_id!=name)continue;
                        ZValue *p=z_static_slot(&owner,c->static_names[j].slot,0);
                        if(!p)continue;
                        *value=*p;
                        if(value->tag==Z_STATIC_METHOD){value->tag=Z_STRUCT_METHOD;value->v.method.receiver=receiver.v.str;}
                        return 1;
                    }
                }
                return z_fail(c,Z_ERR_UNINITIALIZED);
            }
            if(!z_struct_reserve(s,s->used+1))return z_fail(c,Z_ERR_FRAME);
            field=s->used++;s->fields[field].name=name;s->fields[field].present=1;
        }
        if(write)s->fields[field].value=*value;else *value=s->fields[field].value;
        return 1;
    }
    return z_fail(c,Z_ERR_SCOPE);
}
/* Advance only after Begin Step. New sources cannot fire in the same tick.
 * Callbacks receive the original argument array contents in GML stack order. */
static inline int z_time_sources_tick(ZContext *c){
    ZTimeSources *s=c->time_sources;if(!s)return 1;
    if(s->tick==UINT64_MAX)return z_fail(c,Z_ERR_FRAME);
    ++s->tick;size_t snapshot=s->used;
    for(size_t i=0;i<snapshot;i++){
        ZTimeSource *t=&s->slots[i];if(!t->running||t->due>s->tick)continue;
        ZArray *a=t->args.tag==Z_UNDEFINED?NULL:z_array_get(c,t->args);
        if(t->args.tag!=Z_UNDEFINED&&!a)return z_fail(c,Z_ERR_SCOPE);
        size_t n=a?a->length:0;if(n>64)return z_fail(c,Z_ERR_CALL);
        ZValue stack[64],out;for(size_t j=0;j<n;j++)stack[j]=a->items[n-1-j];
        ZValue callback=t->callback;
        if(t->remaining>0&&!--t->remaining)t->running=0;
        else{if(t->period>UINT64_MAX-s->tick)return z_fail(c,Z_ERR_FRAME);t->due=s->tick+t->period;}
        if(callback.tag==Z_FUNCTION){if(!z_call(c,callback.v.str,stack,n,&out))return 0;}
        else if(!z_invoke_method(c,callback,stack,n,&out))return 0;
    }
    return 1;
}
static inline int z_array_load(ZContext *c,size_t id,ZValue receiver,ZValue index,ZValue *out){
    int scope;size_t idx;ZValue v;
    if(!z_array_address(c,receiver,index,&scope,&idx)||!z_load(c,scope,id,&v))return 0;
    ZArray *a=z_array_get(c,v);
    if(!a||idx>=a->length)return z_fail(c,Z_ERR_VALUE);
    *out=a->items[idx];return 1;
}
static inline int z_array_store(ZContext *c,size_t id,ZValue receiver,ZValue index,ZValue value){
    int scope;size_t idx;
    if(!z_array_address(c,receiver,index,&scope,&idx))return 0;
    ZValue *slot=z_slot(c,scope,id);
    if(!slot||!c->array_arena)return z_fail(c,Z_ERR_SCOPE);
    int missing=slot->tag==Z_UNDEFINED;
    if(scope==-5&&c->global_present){
        if(id>=c->global_present_count)return z_fail(c,Z_ERR_SCOPE);
        missing=!c->global_present[id];
    }
    ZArray *a=NULL;
    if(missing){
        if(idx!=0||c->array_arena->used>=Z_ARRAY_CAP)return z_fail(c,Z_ERR_VALUE);
        uint32_t handle=(uint32_t)c->array_arena->used;
        ZValue v={.tag=Z_ARRAY,.v.str=handle};
        if(!z_store(c,scope,id,v))return 0;
        a=&c->array_arena->arrays[c->array_arena->used++];a->length=0;
    }else a=z_array_get(c,*slot);
    if(!a||idx>a->length)return z_fail(c,Z_ERR_VALUE);
    a->items[idx]=value;if(idx==a->length)a->length++;
    return 1;
}
/* A StackTop Variant receiver is supported only when its identity resolves
 * to a live registered instance. Structs and unregistered object IDs fail. */
static inline int z_bind_array_receiver(ZContext *c,ZValue receiver,ZContext *bound){
    uint32_t id=0;
    if(receiver.tag==Z_RECEIVER)id=receiver.v.str;
    else if(receiver.tag==Z_I32){
        if(receiver.v.i==-1)id=c->self_id;
        else if(receiver.v.i==-2)id=c->other_id;
        else if(receiver.v.i>0)id=(uint32_t)receiver.v.i;
    }
    const ZReceiver *r=z_find_receiver(c,id);
    if(!r||!r->slots)return z_fail(c,Z_ERR_SCOPE);
    *bound=*c;bound->struct_self=(ZValue){0};bound->self=r->slots;bound->self_count=r->count;bound->self_id=r->id;return 1;
}
/* Conservative native indirect call. Only a registered instance and a
 * known callable are accepted. Bound methods must agree with the supplied
 * receiver; global/struct receivers and unknown callables remain unsupported. */
static inline int z_call_dynamic(ZContext *c,ZValue receiver,ZValue callable,const ZValue *stack,size_t n,ZValue *out){
    /* A bare function can also be invoked with a verified struct as self. */
    if(callable.tag==Z_FUNCTION){
        ZValue target=receiver;
        if(receiver.tag==Z_I32&&receiver.v.i==-1)target=c->struct_self;
        else if(receiver.tag==Z_I32&&receiver.v.i==-2)target=c->struct_other;
        if(target.tag==Z_STRUCT){
            if(!z_struct_get(c,target))return z_fail(c,Z_ERR_SCOPE);
            callable=z_method(callable.v.str,target.v.str);
            callable.tag=Z_STRUCT_METHOD;receiver=target;
        }
    }
    if(callable.tag==Z_STATIC_METHOD){
        ZValue target=receiver;
        if(receiver.tag==Z_I32&&receiver.v.i==-1)target=c->struct_self;
        else if(receiver.tag==Z_I32&&receiver.v.i==-2)target=c->struct_other;
        if(target.tag==Z_STRUCT){
            callable.tag=Z_STRUCT_METHOD;callable.v.method.receiver=target.v.str;
            receiver=target;
        }else{
            ZContext bound;if(!z_bind_array_receiver(c,receiver,&bound))return 0;
            callable.tag=Z_METHOD;callable.v.method.receiver=bound.self_id;
        }
    }
    if(callable.tag==Z_STRUCT_METHOD){
        if(receiver.tag==Z_I32&&receiver.v.i==-1)receiver=c->struct_self;
        if(receiver.tag==Z_I32&&receiver.v.i==-2)receiver=c->struct_other;
        if(receiver.tag!=Z_STRUCT||receiver.v.str!=callable.v.method.receiver)return z_fail(c,Z_ERR_SCOPE);
        return z_invoke_method(c,callable,stack,n,out);
    }
    ZContext bound;
    if(!z_bind_array_receiver(c,receiver,&bound))return 0;
    if(callable.tag==Z_METHOD){
        if(callable.v.method.receiver!=bound.self_id)return z_fail(c,Z_ERR_SCOPE);
        return z_invoke_method(c,callable,stack,n,out);
    }
    if(callable.tag!=Z_FUNCTION)return z_fail(c,Z_ERR_VALUE);
    bound.struct_other=c->struct_self;bound.struct_self=(ZValue){0};
    bound.other=c->self;bound.other_count=c->self_count;bound.other_id=c->self_id;
    return z_call(&bound,callable.v.str,stack,n,out);
}
static inline int z_receiver_field(ZContext *c,unsigned field,ZValue receiver,ZValue *out){
    if(field>3&&(field<8||field>14))return z_fail(c,Z_ERR_SCOPE);
    ZContext bound;
    if(!z_bind_array_receiver(c,receiver,&bound))return 0;
    return z_builtin_state(&bound,field,out);
}
static inline int z_receiver_load(ZContext *c,size_t id,ZValue receiver,ZValue *out){
    if(receiver.tag==Z_STRUCT)return z_struct_slot_access(c,receiver,id,out,0);
    ZContext bound;if(!z_bind_array_receiver(c,receiver,&bound))return 0;
    return z_load(&bound,-1,id,out);
}
static inline int z_receiver_store(ZContext *c,size_t id,ZValue receiver,ZValue value){
    if(receiver.tag==Z_STRUCT)return z_struct_slot_access(c,receiver,id,&value,1);
    ZContext bound;if(!z_bind_array_receiver(c,receiver,&bound))return 0;
    return z_store(&bound,-1,id,value);
}
static inline int z_array_receiver_load(ZContext *c,size_t id,ZValue receiver,ZValue index,ZValue *out){
    ZContext bound;if(!z_bind_array_receiver(c,receiver,&bound))return 0;
    return z_array_load(&bound,id,z_i32(-1),index,out);
}
static inline int z_array_receiver_store(ZContext *c,size_t id,ZValue receiver,ZValue index,ZValue value){
    ZContext bound;if(!z_bind_array_receiver(c,receiver,&bound))return 0;
    return z_array_store(&bound,id,z_i32(-1),index,value);
}
static inline int z_add(ZValue a,ZValue b,ZValue *out){
    if(a.tag==Z_I32&&b.tag==Z_I32){int64_t r=(int64_t)a.v.i+b.v.i;if(r<INT32_MIN||r>INT32_MAX)return 0;*out=z_i32((int32_t)r);return 1;}
    double x,y;if(!z_number(a,&x)||!z_number(b,&y))return 0;*out=(ZValue){.tag=Z_REAL,.v.d=x+y};return 1;
}
static inline int z_sub(ZValue a,ZValue b,ZValue *out){
    if(a.tag==Z_I32&&b.tag==Z_I32){int64_t r=(int64_t)a.v.i-b.v.i;if(r<INT32_MIN||r>INT32_MAX)return 0;*out=z_i32((int32_t)r);return 1;}
    double x,y;if(!z_number(a,&x)||!z_number(b,&y))return 0;*out=(ZValue){.tag=Z_REAL,.v.d=x-y};return 1;
}
static inline int z_mul(ZValue a,ZValue b,ZValue *out){
    if(a.tag==Z_I32&&b.tag==Z_I32){int64_t r=(int64_t)a.v.i*b.v.i;if(r<INT32_MIN||r>INT32_MAX)return 0;*out=z_i32((int32_t)r);return 1;}
    double x,y;if(!z_number(a,&x)||!z_number(b,&y))return 0;*out=(ZValue){.tag=Z_REAL,.v.d=x*y};return 1;
}
/* Numeric subset only. Reject nonfinite input, divide-by-zero and overflow. */
static inline int z_div(ZValue a,ZValue b,ZValue *out){
    double x,y;if(!z_number(a,&x)||!z_number(b,&y)||!isfinite(x)||!isfinite(y)||y==0.0)return 0;
    double r=x/y;if(!isfinite(r))return 0;*out=(ZValue){.tag=Z_REAL,.v.d=r};return 1;
}
static inline int z_neg(ZValue a,ZValue *out){
    if(a.tag==Z_I32){if(a.v.i==INT32_MIN)return 0;*out=z_i32(-a.v.i);return 1;}
    if(a.tag==Z_REAL&&isfinite(a.v.d)){*out=(ZValue){.tag=Z_REAL,.v.d=-a.v.d};return 1;}
    return 0;
}
static inline int z_not(ZValue a,ZValue *out){
    if(a.tag!=Z_BOOL&&(a.tag!=Z_I32||(a.v.i!=0&&a.v.i!=1)))return 0;
    *out=z_bool(!a.v.i);
    return 1;
}
/* Conservative numeric conversions. No string/object coercion and no
 * out-of-range narrowing. Bool uses the GML numeric threshold > 0.5. */
static inline int z_to_bool(ZValue a,ZValue *out){
    double x;if(!z_number(a,&x)||!isfinite(x))return 0;
    *out=z_bool(x>0.5);return 1;
}
static inline int z_to_int(ZValue a,ZValue *out){
    if(a.tag==Z_I32||a.tag==Z_BOOL){*out=z_i32(a.v.i);return 1;}
    if(a.tag==Z_I64){if(a.v.l<INT32_MIN||a.v.l>INT32_MAX)return 0;*out=z_i32((int32_t)a.v.l);return 1;}
    if(a.tag!=Z_REAL||!isfinite(a.v.d)||a.v.d<INT32_MIN||a.v.d>INT32_MAX)return 0;
    /* Accept only exact integral reals until fractional semantics are verified. */
    int32_t v=(int32_t)a.v.d;if((double)v!=a.v.d)return 0;*out=z_i32(v);return 1;
}
static inline int z_to_real(ZValue a,ZValue *out){
    if(a.tag!=Z_I32)return 0;
    *out=(ZValue){.tag=Z_REAL,.v.d=(double)a.v.i};
    return 1;
}
static inline int z_truth(ZValue a,int *out){
    if(a.tag==Z_BOOL||a.tag==Z_I32){*out=a.v.i!=0;return 1;}return 0;
}
#define Z_COMPARE(name,op) static inline int name(ZValue a,ZValue b,ZValue *out){double x,y;if(!z_number(a,&x)||!z_number(b,&y))return 0;*out=z_bool(x op y);return 1;}
Z_COMPARE(z_lt,<) Z_COMPARE(z_le,<=) Z_COMPARE(z_ge,>=) Z_COMPARE(z_gt,>)
#undef Z_COMPARE
static inline int z_eq(ZValue a,ZValue b,ZValue *out){
    if(a.tag==Z_UNDEFINED||b.tag==Z_UNDEFINED){*out=z_bool(a.tag==b.tag);return 1;}
    if(a.tag==Z_I64&&b.tag==Z_I64){*out=z_bool(a.v.l==b.v.l);return 1;}
    if(a.tag==Z_ASSET&&b.tag==Z_ASSET){*out=z_bool(a.v.str==b.v.str);return 1;}
    double x,y;if(!z_number(a,&x)||!z_number(b,&y))return 0;
    *out=z_bool(x==y);return 1;
}
static inline int z_ne(ZValue a,ZValue b,ZValue *out){
    if(!z_eq(a,b,out))return 0;
    out->v.i=!out->v.i;return 1;
}
/* Generated code uses context-aware addition/equality for actual string data. */
static inline int z_add_ctx(ZContext *c,ZValue a,ZValue b,ZValue *out){
    if(a.tag!=Z_STRING&&b.tag!=Z_STRING)return z_add(a,b,out);
    const char *x,*y;size_t nx,ny;
    if(!z_string_view(c,a,&x,&nx)||!z_string_view(c,b,&y,&ny))return 0;
    if(nx>=Z_STRING_BYTES||ny>=Z_STRING_BYTES-nx)return z_fail(c,Z_ERR_VALUE);
    char temp[Z_STRING_BYTES];memcpy(temp,x,nx);memcpy(temp+nx,y,ny);
    return z_string_intern(c,temp,nx+ny,out);
}
static inline int z_eq_ctx(ZContext *c,ZValue a,ZValue b,ZValue *out){
    if(a.tag==Z_UNDEFINED||b.tag==Z_UNDEFINED||(a.tag!=Z_STRING&&b.tag!=Z_STRING))return z_eq(a,b,out);
    const char *x,*y;size_t nx,ny;
    if(!z_string_view(c,a,&x,&nx)||!z_string_view(c,b,&y,&ny))return 0;
    *out=z_bool(nx==ny&&!memcmp(x,y,nx));return 1;
}
static inline int z_ne_ctx(ZContext *c,ZValue a,ZValue b,ZValue *out){
    if(!z_eq_ctx(c,a,b,out))return 0;
    out->v.i=!out->v.i;return 1;
}
#endif
