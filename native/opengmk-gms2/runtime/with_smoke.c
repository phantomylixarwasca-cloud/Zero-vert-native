#include "zero_native_frame.h"
#include "zero_native_builtins.h"
#include <stdio.h>
int main(void){
    ZValue state[4][4];
    unsigned char present[4][4];
    ZReceiver receivers[4];
    for(size_t i=0;i<4;i++){
        for(size_t j=0;j<4;j++){state[i][j]=z_undefined();present[i][j]=0;}
        receivers[i]=(ZReceiver){.id=100001u+(uint32_t)i,.slots=state[i],.count=4,.present=present[i],.present_count=4};
    }
    const int32_t parents[]={-1,0,-1,-1};
    ZInstanceSlot slots[16];size_t order[16];ZInstanceRegistry registry={0};
    if(!z_instances_init(&registry,slots,order,16,4))return 1;
    const ZInstance instances[]={
        {.id=100001,.object=1},{.id=100002,.object=1},
        {.id=100003,.object=2},{.id=100004,.object=0}
    };
    for(size_t i=0;i<4;i++)if(!z_instances_add(&registry,instances[i]))return 2;
    ZWithRuntime with_runtime={0};unsigned error=0;
    ZContext c={.receivers=receivers,.receiver_count=4,.self_id=100004,.self=state[3],.self_count=4,
        .other_id=100003,.other=state[2],.other_count=4,.instance_registry=&registry,.with_runtime=&with_runtime,
        .object_parents=parents,.object_count=4,.error=&error};
    int entered=0,again=0;
    if(!z_with_enter(&c,z_i32(1),&entered)||!entered||c.self_id!=100001||c.other_id!=100004||with_runtime.depth!=1)return 3;
    if(!z_with_next(&c,&again)||!again||c.self_id!=100002||c.other_id!=100004)return 4;
    if(!z_with_next(&c,&again)||again||c.self_id!=100004||c.other_id!=100003||with_runtime.depth)return 5;
    if(!z_with_enter(&c,z_i32(0),&entered)||!entered)return 6;
    size_t inherited=0;
    do{inherited++;if(!z_with_next(&c,&again))return 7;}while(again);
    if(inherited!=3||c.self_id!=100004)return 8;
    if(!z_with_enter(&c,z_i32(-3),&entered)||!entered)return 9;
    size_t all=0;
    do{all++;if(!z_with_next(&c,&again))return 10;}while(again);
    if(all!=4)return 11;
    if(!z_with_enter(&c,z_receiver(100003),&entered)||!entered||c.self_id!=100003)return 12;
    if(!z_with_exit(&c)||c.self_id!=100004||c.other_id!=100003)return 13;
    if(!z_with_enter(&c,z_asset(1),&entered)||!entered)return 14;
    size_t asset_count=1;
    while(1){if(!z_with_next(&c,&again))return 15;if(!again)break;asset_count++;}
    if(asset_count!=2)return 16;
    if(!z_with_enter(&c,z_i32(-4),&entered)||entered||with_runtime.depth)return 17;
    if(!z_with_enter(&c,z_i32(1),&entered)||!entered||c.self_id!=100001)return 18;
    if(!z_with_enter(&c,z_i32(2),&entered)||!entered||c.self_id!=100003||c.other_id!=100001)return 19;
    if(!z_with_exit(&c)||c.self_id!=100001||c.other_id!=100004)return 20;
    if(!z_with_next(&c,&again)||!again||c.self_id!=100002)return 21;
    if(!z_with_next(&c,&again)||again||c.self_id!=100004||c.other_id!=100003)return 22;
    if(!z_with_enter(&c,z_i32(-3),&entered)||!entered||c.self_id!=100001)return 23;
    if(!z_instances_destroy(&registry,100002))return 24;
    if(!z_with_next(&c,&again)||!again||c.self_id!=100003)return 25;
    if(!z_with_next(&c,&again)||!again||c.self_id!=100004)return 26;
    if(!z_with_next(&c,&again)||again||c.self_id!=100004)return 27;
    if(!z_with_enter(&c,z_i32(1),&entered)||!entered)return 28;
    ZContext child=c;child.with_base_depth=with_runtime.depth;
    if(!z_with_enter(&child,z_i32(-3),&entered)||!entered||with_runtime.depth!=2)return 29;
    z_with_unwind(&child,child.with_base_depth);
    if(with_runtime.depth!=1||child.self_id!=100001||c.self_id!=100001)return 30;
    if(!z_with_exit(&c)||with_runtime.depth||c.self_id!=100004)return 31;
    error=0;if(z_with_enter(&c,z_asset(UINT32_C(0x01000001)),&entered)||error!=Z_ERR_VALUE)return 32;
    error=0;ZContext no_registry=c;no_registry.instance_registry=NULL;
    if(z_with_enter(&no_registry,z_i32(-3),&entered)||error!=Z_ERR_SCOPE)return 33;
    ZValue a[2]={z_asset(0),z_i32(1)},out;error=0;
    if(!z_builtin_instance_number(&c,a,1,&out)||out.v.i!=2)return 34;
    if(!z_builtin_instance_find(&c,a,2,&out)||out.v.i!=100004)return 35;
    a[1]=z_i32(2);if(!z_builtin_instance_find(&c,a,2,&out)||out.v.i!=-4)return 36;
    a[0]=z_receiver(100002);if(!z_builtin_instance_exists(&c,a,1,&out)||out.v.i)return 37;
    a[0]=z_i32(-3);if(!z_builtin_instance_number(&c,a,1,&out)||out.v.i!=3)return 38;
    a[0]=z_i32(-1);if(!z_builtin_instance_exists(&c,a,1,&out)||!out.v.i)return 39;
    a[0]=z_i32(3);if(!z_builtin_instance_exists(&c,a,1,&out)||out.v.i)return 40;
    a[0]=z_asset(UINT32_C(0x01000001));error=0;
    if(z_builtin_instance_number(&c,a,1,&out)||error!=Z_ERR_VALUE)return 41;
    a[0]=z_i64(INT64_MAX);error=0;
    if(!z_builtin_is_numeric(&c,a,1,&out)||!out.v.i)return 42;
    a[0]=z_bool(1);if(!z_builtin_is_numeric(&c,a,1,&out)||!out.v.i)return 43;
    a[0]=z_string(1);if(!z_builtin_is_numeric(&c,a,1,&out)||out.v.i)return 44;
    a[0]=z_asset(0);if(!z_builtin_is_numeric(&c,a,1,&out)||out.v.i)return 45;
    a[0]=z_undefined();if(!z_builtin_is_numeric(&c,a,1,&out)||out.v.i)return 46;
    static ZStructArena arena; c.struct_arena=&arena;
    ZInstanceName names[]={{42,0}};c.instance_names=names;c.instance_name_count=1;
    ZValue first,second;
    if(!z_struct_new(&c,&first)||!z_struct_new(&c,&second))return 47;
    if(!z_with_enter(&c,first,&entered)||!entered||c.struct_self.v.str!=first.v.str||c.self_id||c.other_id!=100004)return 48;
    if(!z_store(&c,-1,0,z_i32(77))||!z_with_enter(&c,second,&entered)||!entered)return 49;
    if(c.struct_other.tag!=Z_STRUCT||c.struct_other.v.str!=first.v.str||!z_load(&c,-2,0,&out)||out.v.i!=77)return 50;
    if(!z_with_next(&c,&again)||again||c.struct_self.v.str!=first.v.str||with_runtime.depth!=1)return 51;
    if(!z_with_enter(&c,z_i32(-1),&entered)||!entered||!z_with_exit(&c))return 52;
    if(!z_with_exit(&c)||with_runtime.depth||c.self_id!=100004||c.self_count!=4||c.other_count!=4)return 53;
    if(c.struct_self.tag!=Z_UNDEFINED||!z_with_enter(&c,first,&entered)||!z_load(&c,-1,0,&out)||out.v.i!=77)return 54;
    if(!z_with_next(&c,&again)||again||c.self_id!=100004)return 55;
    error=0;ZValue invalid={.tag=Z_STRUCT,.v.str=UINT32_MAX};
    if(z_with_enter(&c,invalid,&entered)||error!=Z_ERR_SCOPE||with_runtime.depth)return 56;
    puts("Native with-context iteration, struct targets and numeric predicates: 56/56 passed");
    return 0;
}
