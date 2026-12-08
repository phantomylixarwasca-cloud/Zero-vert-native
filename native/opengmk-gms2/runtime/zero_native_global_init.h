/* Ordered global initializer runner, separate from room event dispatch. */
#ifndef ZERO_NATIVE_GLOBAL_INIT_H
#define ZERO_NATIVE_GLOBAL_INIT_H
#include "zero_native_runtime.h"
typedef struct {size_t code;ZNativeCall call;} ZGlobalInit;
typedef struct {size_t attempted,completed,failed_order,failed_code;} ZGlobalInitStats;
static inline int z_global_init_run(ZContext *base,const ZGlobalInit *entries,size_t count,size_t budget,ZGlobalInitStats *stats){
    if(!base||!stats)return 0;
    *stats=(ZGlobalInitStats){.failed_order=SIZE_MAX,.failed_code=SIZE_MAX};
    if((count&&!entries)||!budget)return z_fail(base,Z_ERR_CALL);
    if(base->error&&*base->error)return 0;
    for(size_t i=0;i<count;i++){
        stats->attempted++;
        ZContext c=*base;size_t fuel=budget;
        c.fuel=&fuel;c.local=NULL;c.local_count=0;c.args=NULL;c.arg_count=0;c.writable_args=NULL;
        c.active_function=SIZE_MAX;c.call_depth=0;
        size_t depth=c.with_runtime?c.with_runtime->depth:0;c.with_base_depth=depth;
        ZValue result=z_undefined();
        int ok=entries[i].call&&entries[i].call(&c,NULL,0,&result);
        z_with_unwind(&c,depth);
        if(!ok||(base->error&&*base->error)){
            stats->failed_order=i;stats->failed_code=entries[i].code;
            return z_fail(base,Z_ERR_CALL);
        }
        stats->completed++;
    }
    return 1;
}
#endif
