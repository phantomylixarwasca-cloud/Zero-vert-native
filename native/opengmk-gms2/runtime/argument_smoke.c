#include "zero_native_runtime.h"
#include <stdio.h>
static int callee(ZContext *ctx,const ZValue *args,size_t n,ZValue *out){
    ZValue a,b;
    if(n!=2||args!=ctx->args||!z_arg(ctx,0,&a)||!z_arg(ctx,1,&b))return 0;
    return z_sub(a,b,out);
}
static int mutate(ZContext *ctx,const ZValue *args,size_t n,ZValue *out){
    if(n!=1||args!=ctx->args)return 0;
    return z_arg_store(ctx,0,z_i32(42))&&z_arg(ctx,0,out);
}
int main(void){
    const ZNativeCall functions[2]={callee,mutate};
    unsigned err=0;ZValue stack[2]={z_i32(2),z_i32(7)},out={0};
    ZValue parent_arg=z_i32(99);
    ZContext ctx={.functions=functions,.function_count=2,.args=&parent_arg,.arg_count=1,.error=&err};
    if(!z_call(&ctx,0,stack,2,&out)||out.tag!=Z_I32||out.v.i!=5||err)return 1;
    if(!z_arg(&ctx,0,&out)||out.v.i!=99)return 2;
    if(z_arg(&ctx,1,&out)||err!=Z_ERR_SCOPE)return 3;
    err=0;if(z_call(&ctx,0,stack,1,&out)||err!=Z_ERR_CALL)return 4;
    err=0;parent_arg=z_undefined();
    if(!z_arg(&ctx,0,&out)||out.tag!=Z_UNDEFINED||err)return 5;
    if(z_arg(&ctx,1,&out)||err!=Z_ERR_SCOPE)return 6;
    err=0;ZValue input=z_i32(9);
    if(!z_call(&ctx,1,&input,1,&out)||out.tag!=Z_I32||out.v.i!=42||input.v.i!=9||err)return 7;
    if(z_arg_store(&ctx,0,z_i32(8))||err!=Z_ERR_SCOPE||parent_arg.tag!=Z_UNDEFINED)return 8;
    if(!z_is_nullish(z_undefined()).v.i||z_is_nullish(z_i32(0)).v.i||z_is_nullish(z_bool(0)).v.i)return 9;
    puts("Native positional argument and nullish ABI: 9/9 passed");return 0;
}
