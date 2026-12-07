#include "zero_native_builtins.h"
#include <stdio.h>
static int init_fields(ZContext *c,const ZValue *args,size_t n,ZValue *out){
    if(n!=2||args[0].v.i!=7||args[1].v.i!=9)return 0;
    if(!z_store(c,-1,4,args[0])||!z_store(c,-1,5,args[1]))return 0;
    return z_builtin_this(c,NULL,0,out);
}
int main(void){
    unsigned error=0;ZArrayArena arrays={0};static ZStructArena structs;
    ZContext c={.array_arena=&arrays,.struct_arena=&structs,.error=&error};
    ZValue array={0},out={0},args[4];
    args[0]=z_i32(3);
    if(!z_builtin_array_create(&c,args,1,&array))return 1;
    ZArray *a=z_array_get(&c,array);
    if(!a||a->length!=3||a->items[0].v.i!=0)return 2;
    args[0]=array;args[1]=z_i32(7);args[2]=z_i32(8);
    if(!z_builtin_array_push(&c,args,3,&out)||a->length!=5||a->items[3].v.i!=7||a->items[4].v.i!=8)return 3;
    args[0]=array;if(!z_builtin_array_pop(&c,args,1,&out)||out.tag!=Z_I32||out.v.i!=8||a->length!=4)return 4;
    args[0]=array;args[1]=z_i32(1);args[2]=z_i32(2);
    if(!z_builtin_array_delete(&c,args,3,&out)||a->length!=2||a->items[0].v.i!=0||a->items[1].v.i!=7)return 5;
    args[0]=array;args[1]=z_i32(1);args[2]=z_i32(11);args[3]=z_i32(12);
    if(!z_builtin_array_insert(&c,args,4,&out)||a->length!=4||a->items[1].v.i!=11||a->items[2].v.i!=12)return 6;
    args[0]=array;args[1]=z_i32(6);
    if(!z_builtin_array_resize(&c,args,2,&out)||a->length!=6||a->items[4].v.i!=0||a->items[5].v.i!=0)return 7;
    args[0]=array;args[1]=z_i32(4);args[2]=z_i32(-2);
    if(!z_builtin_array_delete(&c,args,3,&out)||a->length!=4||a->items[3].v.i!=0)return 8;
    args[0]=array;args[1]=z_i32(Z_ARRAY_LEN+1);error=0;
    if(z_builtin_array_resize(&c,args,2,&out)||error!=Z_ERR_VALUE)return 9;

    ZValue st;if(!z_struct_new(&c,&st))return 10;
    args[0]=st;args[1]=z_string(42);
    if(!z_builtin_variable_struct_exists(&c,args,2,&out)||out.tag!=Z_BOOL||out.v.i)return 11;
    if(!z_builtin_variable_struct_get(&c,args,2,&out)||out.tag!=Z_UNDEFINED)return 12;
    args[2]=z_i32(99);
    if(!z_builtin_variable_struct_set(&c,args,3,&out)||out.tag!=Z_UNDEFINED)return 13;
    args[0]=st;args[1]=z_string(42);
    if(!z_builtin_variable_struct_exists(&c,args,2,&out)||!out.v.i)return 14;
    if(!z_builtin_variable_struct_get(&c,args,2,&out)||out.tag!=Z_I32||out.v.i!=99)return 15;
    if(!z_builtin_is_struct(&c,args,1,&out)||out.tag!=Z_BOOL||!out.v.i)return 16;
    args[0]=array;if(!z_builtin_is_struct(&c,args,1,&out)||out.v.i)return 17;
    args[0]=z_string(42);error=0;
    if(z_builtin_variable_struct_get(&c,args,2,&out)||error!=Z_ERR_VALUE)return 18;
    ZInstanceName names[]={{20,4},{21,5}};ZNativeCall functions[]={init_fields};
    c.instance_names=names;c.instance_name_count=2;c.functions=functions;c.function_count=1;
    ZValue constructor_args[]={z_method(0,0),z_i32(7),z_i32(9)},made;
    if(!z_builtin_new_object(&c,constructor_args,3,&made)||made.tag!=Z_STRUCT)return 80;
    if(!z_receiver_load(&c,4,made,&out)||out.v.i!=7)return 81;
    if(!z_receiver_load(&c,5,made,&out)||out.v.i!=9||c.struct_self.tag!=Z_UNDEFINED)return 82;
    ZValue empty;
    if(!z_builtin_new_object(&c,NULL,0,&empty)||empty.tag!=Z_STRUCT||empty.v.str==made.v.str)return 83;
    if(z_struct_get(&c,empty)->used||z_struct_get(&c,empty)->has_constructor)return 84;
    error=0;args[0]=st;args[1]=z_string(43);args[2]=z_i32(77);
    if(!z_builtin_variable_struct_set(&c,args,3,&out))return 85;
    args[1]=z_string(42);
    if(!z_builtin_variable_struct_remove(&c,args,2,&out)||out.tag!=Z_UNDEFINED)return 86;
    if(!z_builtin_variable_struct_exists(&c,args,2,&out)||out.v.i)return 87;
    if(!z_builtin_variable_struct_get(&c,args,2,&out)||out.tag!=Z_UNDEFINED)return 88;
    if(!z_builtin_variable_struct_remove(&c,args,2,&out)||z_struct_get(&c,st)->used!=1)return 89;
    args[1]=z_string(43);
    if(!z_builtin_variable_struct_get(&c,args,2,&out)||out.v.i!=77)return 90;
    args[1]=z_string(42);args[2]=z_i32(21);
    if(!z_builtin_variable_struct_set(&c,args,3,&out)||z_struct_get(&c,st)->used!=2)return 91;
    if(!z_builtin_variable_struct_get(&c,args,2,&out)||out.v.i!=21)return 92;
    error=0;if(z_builtin_variable_struct_remove(&c,args,1,&out)||error!=Z_ERR_CALL)return 93;
    args[0]=array;error=0;
    if(z_builtin_variable_struct_remove(&c,args,2,&out)||error!=Z_ERR_VALUE)return 94;
    error=0;args[0]=empty;
    enum { FIELD_TEST_COUNT=4096 };
    for(uint32_t i=0;i<FIELD_TEST_COUNT;i++){
        args[1]=z_string(1000+i);args[2]=z_i32((int32_t)i);
        if(!z_builtin_variable_struct_set(&c,args,3,&out))return 95;
    }
    if(z_struct_get(&c,empty)->used!=FIELD_TEST_COUNT)return 96;
    args[1]=z_string(1000+FIELD_TEST_COUNT-1);
    if(!z_builtin_variable_struct_get(&c,args,2,&out)||out.v.i!=FIELD_TEST_COUNT-1)return 97;
    args[1]=z_string(1000+FIELD_TEST_COUNT);
    if(z_struct_reserve(z_struct_get(&c,empty),Z_STRUCT_FIELDS+1))return 98;
    error=0;args[1]=z_string(1000+128);
    if(!z_builtin_variable_struct_remove(&c,args,2,&out))return 99;
    args[1]=z_string(1000+FIELD_TEST_COUNT);args[2]=z_i32(55);
    if(!z_builtin_variable_struct_set(&c,args,3,&out)||!z_builtin_variable_struct_get(&c,args,2,&out)||out.v.i!=55)return 100;
    z_structs_cleanup(&structs);
    if(structs.used||structs.structs[0].fields||structs.structs[0].capacity)return 101;
    if(!z_struct_new(&c,&empty)||z_struct_get(&c,empty)->used)return 102;
    z_structs_cleanup(&structs);
    puts("Native struct and mutable array builtins: 41/41 passed");return 0;
}
