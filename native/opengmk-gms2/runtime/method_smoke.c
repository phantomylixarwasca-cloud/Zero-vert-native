#include "zero_native_builtins.h"
#include <stdio.h>
static int read_self(ZContext *c,const ZValue *a,size_t n,ZValue *out){
    (void)a;if(n!=0)return 0;return z_load(c,-1,0,out);
}
static int literal_name(void *user,uint32_t id,const char **bytes,size_t *len){
    (void)user;if(id!=42)return 0;*bytes="toString";*len=8;return 1;
}
static int string_self(ZContext *c,const ZValue *a,size_t n,ZValue *out){
    (void)a;if(n!=0)return 0;return z_load(c,-1,0,out);
}
int main(void){
    ZValue first[1]={z_i32(17)},second[1]={z_i32(42)},a[2],out={0},method={0};
    ZReceiver receivers[2]={{.id=100001,.slots=first,.count=1},{.id=100002,.slots=second,.count=1}};
    const ZNativeCall functions[3]={read_self,NULL,string_self};
    unsigned err=0;
    ZContext ctx={.self=first,.self_count=1,.other=second,.other_count=1,.receivers=receivers,.receiver_count=2,.self_id=100001,.other_id=100002,.functions=functions,.function_count=3,.error=&err};
    a[0]=z_i32(-2);a[1]=z_function(0);
    if(!z_builtin_method(&ctx,a,2,&method)||method.tag!=Z_METHOD||method.v.method.receiver!=100002)return 1;
    if(!z_invoke_method(&ctx,method,NULL,0,&out)||out.tag!=Z_I32||out.v.i!=42||ctx.self!=first)return 2;
    if(!z_builtin_method_get_self(&ctx,&method,1,&out)||out.tag!=Z_RECEIVER||out.v.str!=100002)return 3;
    if(!z_builtin_method_get_index(&ctx,&method,1,&out)||out.tag!=Z_FUNCTION||out.v.str!=0)return 4;
    a[0]=z_undefined();a[1]=method;
    if(!z_builtin_method(&ctx,a,2,&out)||out.v.method.receiver!=100001)return 5;
    if(!z_invoke_method(&ctx,out,NULL,0,&out)||out.v.i!=17)return 6;
    if(!z_builtin_is_method(&ctx,&method,1,&out)||!out.v.i)return 7;
    a[0]=z_i32(999);if(z_builtin_method(&ctx,a,2,&out)||err!=Z_ERR_SCOPE)return 8;
    err=0;ctx.receiver_count=1;
    if(z_invoke_method(&ctx,method,NULL,0,&out)||err!=Z_ERR_SCOPE)return 9;
    err=0;a[0]=z_i32(-1);a[1]=z_function(1);
    if(!z_builtin_method(&ctx,a,2,&method)||z_invoke_method(&ctx,method,NULL,0,&out)||err!=Z_ERR_CALL)return 10;
    ZValue marker,constructor,info;
    if(!z_builtin_null_object(&ctx,NULL,0,&marker))return 60;
    ZValue bind_args[]={marker,z_function(0)};
    if(!z_builtin_method(&ctx,bind_args,2,&constructor)||constructor.tag!=Z_METHOD||constructor.v.method.receiver!=0)return 61;
    if(!z_builtin_method_get_self(&ctx,&constructor,1,&info)||info.tag!=Z_UNDEFINED)return 62;
    static ZStructArena arena;
    ctx.struct_arena=&arena;
    ZInstanceName slot_names[]={{0,0}};
    ctx.instance_names=slot_names;ctx.instance_name_count=1;
    if(!z_struct_new(&ctx,&ctx.struct_self)||!z_store(&ctx,-1,0,z_i32(75)))return 63;
    a[0]=z_i32(-1);a[1]=z_function(0);
    if(!z_builtin_method(&ctx,a,2,&method)||method.tag!=Z_STRUCT_METHOD)return 64;
    if(!z_builtin_method_get_self(&ctx,&method,1,&info)||info.tag!=Z_STRUCT||info.v.str!=ctx.struct_self.v.str)return 65;
    if(!z_call_dynamic(&ctx,ctx.struct_self,method,NULL,0,&out)||out.tag!=Z_I32||out.v.i!=75)return 66;
    if(!z_not(z_i32(0),&out)||out.tag!=Z_BOOL||!out.v.i)return 67;
    if(!z_not(z_i32(1),&out)||out.v.i)return 68;
    /* Shared static methods must not capture the first constructed struct. */
    static ZStaticStore statics;static char owner;
    ZValue first_struct=ctx.struct_self,second_struct,shared;
    a[0]=z_i32(-16);a[1]=z_function(0);err=0;
    if(z_builtin_method(&ctx,a,2,&shared)||err!=Z_ERR_SCOPE)return 69;
    err=0;ctx.statics=&statics;ctx.static_owner=&owner;
    if(!z_builtin_method(&ctx,a,2,&shared)||shared.tag!=Z_STATIC_METHOD)return 70;
    if(!z_store(&ctx,-16,1,shared)||!z_load(&ctx,-16,1,&shared))return 71;
    if(!z_builtin_method_get_self(&ctx,&shared,1,&info)||info.tag!=Z_UNDEFINED)return 72;
    if(!z_builtin_method_get_index(&ctx,&shared,1,&info)||info.tag!=Z_FUNCTION||info.v.str!=0)return 73;
    if(!z_builtin_is_method(&ctx,&shared,1,&info)||!info.v.i)return 74;
    if(!z_struct_new(&ctx,&second_struct))return 75;
    ctx.struct_self=second_struct;if(!z_store(&ctx,-1,0,z_i32(96)))return 76;
    if(!z_call_dynamic(&ctx,first_struct,shared,NULL,0,&out)||out.v.i!=75)return 77;
    if(!z_call_dynamic(&ctx,second_struct,shared,NULL,0,&out)||out.v.i!=96)return 78;
    if(!z_invoke_method(&ctx,shared,NULL,0,&out)||out.v.i!=96)return 79;
    if(!z_call_dynamic(&ctx,z_i32(100001),shared,NULL,0,&out)||out.v.i!=17)return 80;
    err=0;if(z_call_dynamic(&ctx,z_i32(999),shared,NULL,0,&out)||err!=Z_ERR_SCOPE)return 81;
    /* Constructor-local static method lookup must use the requested receiver. */
    ZInstanceName static_names[]={{42,7}};
    ctx.static_names=static_names;ctx.static_name_count=1;ctx.literal_lookup=literal_name;
    ctx.struct_self=first_struct;ctx.call_depth=1;ctx.active_function=0;
    if(!z_ctor_set_static(&ctx)||!z_store(&ctx,-1,0,z_string(101)))return 82;
    ctx.struct_self=second_struct;
    if(!z_ctor_set_static(&ctx)||!z_store(&ctx,-1,0,z_string(102)))return 83;
    a[0]=z_i32(-16);a[1]=z_function(2);err=0;
    if(!z_builtin_method(&ctx,a,2,&shared)||!z_store(&ctx,-16,7,shared))return 84;
    if(!z_builtin_string(&ctx,&first_struct,1,&out)||out.tag!=Z_STRING||out.v.str!=101)return 85;
    if(!z_builtin_string(&ctx,&second_struct,1,&out)||out.v.str!=102)return 86;
    if(!z_call_dynamic(&ctx,first_struct,z_function(2),NULL,0,&out)||out.tag!=Z_STRING||out.v.str!=101)return 87;
    if(!z_call_dynamic(&ctx,z_i32(-1),z_function(2),NULL,0,&out)||out.v.str!=102)return 88;
    ctx.struct_other=first_struct;
    if(!z_call_dynamic(&ctx,z_i32(-2),z_function(2),NULL,0,&out)||out.v.str!=101)return 89;
    err=0;ZValue bad_struct={.tag=Z_STRUCT,.v.str=UINT32_MAX};
    if(z_call_dynamic(&ctx,bad_struct,z_function(2),NULL,0,&out)||err!=Z_ERR_SCOPE)return 90;
    /* Inherited field reads bind methods per struct, preserve shadowing and
       never consult another constructor's static storage. */
    ZInstanceName more_names[]={{0,0},{42,1},{43,2},{44,3}};
    ZInstanceName more_statics[]={{42,7},{43,8},{44,9}};
    ctx.instance_names=more_names;ctx.instance_name_count=4;
    ctx.static_names=more_statics;ctx.static_name_count=3;
    err=0;if(!z_receiver_load(&ctx,1,first_struct,&method)||method.tag!=Z_STRUCT_METHOD||method.v.method.receiver!=first_struct.v.str)return 91;
    if(!z_invoke_method(&ctx,method,NULL,0,&out)||out.v.str!=101)return 92;
    if(!z_receiver_load(&ctx,1,second_struct,&method)||method.v.method.receiver!=second_struct.v.str)return 93;
    if(!z_invoke_method(&ctx,method,NULL,0,&out)||out.v.str!=102)return 94;
    if(!z_store(&ctx,-16,8,z_i32(17))||!z_receiver_load(&ctx,2,first_struct,&out)||out.tag!=Z_I32||out.v.i!=17)return 95;
    if(!z_receiver_store(&ctx,2,first_struct,z_undefined())||!z_receiver_load(&ctx,2,first_struct,&out)||out.tag!=Z_UNDEFINED)return 96;
    if(!z_receiver_load(&ctx,2,second_struct,&out)||out.v.i!=17)return 97;
    static char other_owner;ZValue third_struct;
    ctx.static_owner=&other_owner;
    if(!z_store(&ctx,-16,9,z_i32(99))||!z_struct_new(&ctx,&third_struct))return 98;
    ctx.struct_self=third_struct;if(!z_ctor_set_static(&ctx))return 99;
    if(!z_receiver_load(&ctx,3,third_struct,&out)||out.v.i!=99)return 100;
    if(z_receiver_load(&ctx,3,first_struct,&out)||err!=Z_ERR_UNINITIALIZED)return 101;
    err=0;if(z_receiver_load(&ctx,1,third_struct,&out)||err!=Z_ERR_UNINITIALIZED)return 102;
    puts("Native method, inherited static field, shadowing and owner isolation checks passed");return 0;
}
