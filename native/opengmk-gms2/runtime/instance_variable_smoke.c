#include "zero_native_builtins.h"
#include <stdio.h>
int main(void){
    ZValue first[4]={z_undefined(),z_undefined(),z_undefined(),z_undefined()};
    ZValue second[4]={z_undefined(),z_undefined(),z_undefined(),z_undefined()};
    unsigned char first_present[4]={0},second_present[4]={0};
    const ZInstanceName names[]={{41,1},{42,2},{43,SIZE_MAX}};
    ZReceiver receivers[]={
        {.id=100001,.slots=first,.count=4,.present=first_present,.present_count=4},
        {.id=100002,.slots=second,.count=4,.present=second_present,.present_count=4}
    };
    unsigned error=0;
    ZContext c={.receivers=receivers,.receiver_count=2,.self_id=100001,.other_id=100002,
        .self=first,.self_count=4,.other=second,.other_count=4,
        .instance_names=names,.instance_name_count=3,.error=&error};
    ZValue args[2],out=z_undefined();
    args[0]=z_i32(-1);args[1]=z_string(41);
    if(!z_builtin_variable_instance_exists(&c,args,2,&out)||out.tag!=Z_BOOL||out.v.i)return 1;
    if(!z_store(&c,-1,1,z_i32(77))||!z_builtin_variable_instance_exists(&c,args,2,&out)||!out.v.i)return 2;
    args[0]=z_i32(-2);
    if(!z_builtin_variable_instance_exists(&c,args,2,&out)||out.v.i)return 3;
    if(!z_receiver_store(&c,2,z_receiver(100002),z_undefined()))return 4;
    args[0]=z_receiver(100002);args[1]=z_string(42);
    if(!z_builtin_variable_instance_exists(&c,args,2,&out)||!out.v.i)return 5;
    if(!z_load(&c,-1,1,&out)||out.tag!=Z_I32||out.v.i!=77)return 6;
    if(!z_load(&c,-2,2,&out)||out.tag!=Z_UNDEFINED)return 7;
    args[0]=z_i32(100001);args[1]=z_string(43);
    if(!z_builtin_variable_instance_exists(&c,args,2,&out)||!out.v.i)return 8;
    args[0]=z_i32(100001);args[1]=z_string(99);
    if(!z_builtin_variable_instance_exists(&c,args,2,&out)||out.v.i)return 9;
    args[0]=z_i32(999999);args[1]=z_string(41);
    if(!z_builtin_variable_instance_exists(&c,args,2,&out)||out.v.i)return 10;
    args[0]=z_i32(100001);args[1]=z_i32(41);error=0;
    if(z_builtin_variable_instance_exists(&c,args,2,&out)||error!=Z_ERR_VALUE)return 11;
    puts("ARM64 native instance variable existence and presence tracking: 11/11 passed");
    return 0;
}
