#include "zero_native_runtime.h"
#include <stdio.h>
extern int zero_dup_test(ZContext *,ZValue *);
extern int zero_swap_test(ZContext *,ZValue *);
extern int zero_end_test(ZContext *,ZValue *);
int main(void){
    ZContext ctx={0};ZValue out=z_undefined();
    if(!zero_dup_test(&ctx,&out)||out.tag!=Z_I32||out.v.i!=14)return 1;
    if(!zero_swap_test(&ctx,&out)||out.tag!=Z_I32||out.v.i!=5)return 2;
    out=z_i32(123);if(!zero_end_test(&ctx,&out)||out.tag!=Z_UNDEFINED)return 3;
    puts("ARM64 generated duplication, swap and clean stream end: 3/3 passed");return 0;
}
