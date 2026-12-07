#include "zero_native_builtins.h"
#include <stdio.h>
#include "zero_native_literals.h"
static int literal_fixture(void *user,uint32_t id,const char **s,size_t *n){
    (void)user;
    if(id==1){*s="slot.dat";*n=8;return 1;}
    if(id==2){*s="\xc3\xa9\xf0\x9f\x98\x80";*n=6;return 1;}
    if(id==3){*s="\xed\xa0\x80";*n=3;return 1;}
    return 0;
}
int main(void){
    unsigned e=0;ZValue v=z_undefined();
    ZBuiltinInstance instances[]={{.id=100001,.object=2,.x=10.5,.y=-4,.sprite=5,.image_index=2,.image_speed=0.5,.scale_x=-1,.scale_y=2,.angle=90,.visible=1,.has_visual=1},{.id=100002,.object=7,.x=99,.y=18}};
    ZBuiltinRoom room={70,1024,768,30};
    unsigned debug_mode=1;
    ZContext c={.self_id=100001,.error=&e,.builtin_instances=instances,.builtin_instance_count=2,.builtin_room=&room,.debug_mode=&debug_mode};
    if(!z_builtin_state(&c,0,&v)||v.tag!=Z_REAL||v.v.d!=10.5)return 1;
    if(!z_builtin_state(&c,1,&v)||v.v.d!=-4)return 2;
    if(!z_builtin_state(&c,2,&v)||v.v.i!=100001)return 3;
    if(!z_builtin_state(&c,3,&v)||v.v.i!=2)return 4;
    c.self_id=100002;if(!z_builtin_state(&c,0,&v)||v.v.d!=99)return 5;
    int expected[]={70,1024,768,30};
    for(unsigned j=4;j<8;j++)if(!z_builtin_state(&c,j,&v)||v.tag!=Z_I32||v.v.i!=expected[j-4])return 6;
    c.self_id=0;if(z_builtin_state(&c,0,&v)||e!=Z_ERR_SCOPE)return 7;
    e=0;c.builtin_room=NULL;if(z_builtin_state(&c,4,&v)||e!=Z_ERR_SCOPE)return 8;
    c.self_id=100001;e=0;
    if(!z_builtin_state(&c,8,&v)||v.tag!=Z_I32||v.v.i!=5)return 9;
    if(!z_builtin_state(&c,9,&v)||v.tag!=Z_REAL||v.v.d!=2)return 10;
    if(!z_builtin_state(&c,10,&v)||v.v.d!=0.5)return 11;
    if(!z_builtin_state(&c,11,&v)||v.tag!=Z_BOOL||!v.v.i)return 12;
    if(!z_builtin_state(&c,12,&v)||v.v.d!=-1)return 13;
    if(!z_builtin_state(&c,13,&v)||v.v.d!=2)return 14;
    if(!z_builtin_state(&c,14,&v)||v.v.d!=90)return 15;
    c.self_id=100002;if(z_builtin_state(&c,8,&v)||e!=Z_ERR_SCOPE)return 16;
    if(!z_builtin_state(&c,15,&v)||v.tag!=Z_UNDEFINED)return 17;
    uint64_t elapsed=1234;e=0;
    if(z_builtin_state(&c,16,&v)||e!=Z_ERR_SCOPE)return 18;
    c.current_time_ms=&elapsed;e=0;
    if(!z_builtin_state(&c,16,&v)||v.tag!=Z_REAL||v.v.d!=1234)return 19;
    elapsed=1250;if(!z_builtin_state(&c,16,&v)||v.v.d!=1250)return 20;
    elapsed=UINT64_MAX;if(z_builtin_state(&c,16,&v)||e!=Z_ERR_VALUE)return 21;
    e=0;if(!z_builtin_state(&c,17,&v)||v.tag!=Z_BOOL||!v.v.i)return 22;
    debug_mode=0;if(!z_builtin_state(&c,17,&v)||v.tag!=Z_BOOL||v.v.i)return 23;
    c.debug_mode=NULL;e=0;if(z_builtin_state(&c,17,&v)||e!=Z_ERR_SCOPE)return 24;
    static ZStringArena strings={0};
    c.string_arena=&strings;c.literal_lookup=literal_fixture;e=0;
    if(z_builtin_state(&c,18,&v)||e!=Z_ERR_SCOPE)return 25;
    c.save_directory="/fixture/saves/";c.save_directory_length=strlen(c.save_directory);e=0;
    if(!z_builtin_state(&c,18,&v)||v.tag!=Z_STRING)return 26;
    ZValue path=v,joined;const char *bytes;size_t length;
    if(!z_add_ctx(&c,path,z_string(1),&joined)||!z_string_view(&c,joined,&bytes,&length)||length!=23||memcmp(bytes,"/fixture/saves/slot.dat",23))return 27;
    if(!z_builtin_state(&c,18,&v)||v.v.str!=path.v.str)return 28;
    ZValue a=z_i64(INT64_MIN);
    if(!z_builtin_string(&c,&a,1,&v)||!z_string_view(&c,v,&bytes,&length)||strcmp(bytes,"-9223372036854775808"))return 29;
    a=(ZValue){.tag=Z_REAL,.v.d=1.25};
    if(!z_builtin_string(&c,&a,1,&v)||!z_string_view(&c,v,&bytes,&length)||strcmp(bytes,"1.25"))return 30;
    a=z_string(2);if(!z_builtin_string_length(&c,&a,1,&v)||v.v.i!=2)return 31;
    a=z_string(3);e=0;if(z_builtin_string_length(&c,&a,1,&v)||e!=Z_ERR_VALUE)return 32;
    e=0;if(!z_string_intern(&c,"slot.dat",8,&v)||!z_eq_ctx(&c,v,z_string(1),&a)||!a.v.i)return 33;
    if(!z_ne_ctx(&c,path,z_string(1),&a)||!a.v.i)return 34;
    c.string_arena=NULL;e=0;if(z_builtin_state(&c,18,&v)||e!=Z_ERR_SCOPE)return 35;
    ZValue slot=z_undefined();
    ZReceiver target={.id=100002,.slots=&slot,.count=1};
    c.self_id=100001;c.receivers=&target;c.receiver_count=1;e=0;
    if(!z_receiver_field(&c,0,z_receiver(100002),&v)||v.tag!=Z_REAL||v.v.d!=99||c.self_id!=100001)return 36;
    if(z_receiver_field(&c,0,z_receiver(100003),&v)||e!=Z_ERR_SCOPE)return 37;
    const double gui[2]={854.5,480};
    c.gui_size=gui;
    if(!z_builtin_gui_width(&c,NULL,0,&v)||v.tag!=Z_REAL||v.v.d!=854.5)return 38;
    if(!z_builtin_gui_height(&c,NULL,0,&v)||v.tag!=Z_REAL||v.v.d!=480)return 39;
    c.gui_size=NULL;e=0;if(z_builtin_gui_width(&c,NULL,0,&v)||e!=Z_ERR_SCOPE)return 40;
    c.string_arena=&strings;c.date_utc=1;e=0;
    ZValue date={.tag=Z_REAL,.v.d=25569.0+1.0/86400.0};
    if(!z_builtin_date_datetime_string(&c,&date,1,&v)||!z_string_view(&c,v,&bytes,&length))return 41;
    struct tm epoch={.tm_year=70,.tm_mon=0,.tm_mday=1,.tm_wday=4,.tm_sec=1};
    char expected_date[128];size_t date_len=strftime(expected_date,sizeof expected_date,"%c",&epoch);
    if(!date_len||date_len!=length||memcmp(bytes,expected_date,length))return 42;
    date.v.d=NAN;if(z_builtin_date_datetime_string(&c,&date,1,&v)||e!=Z_ERR_VALUE)return 43;
    unsigned char strg[]={1,0,0,0,108,0,0,0,3,0,0,0,'a',0,'b',0};
    ZLiteralTable tab={strg,sizeof strg,100};
    if(!z_literal_table_lookup(&tab,0,&bytes,&length)||length!=3||memcmp(bytes,"a\0b",3))return 44;
    if(z_literal_table_lookup(&tab,1,&bytes,&length))return 45;
    strg[4]=104;if(z_literal_table_lookup(&tab,0,&bytes,&length))return 46;
    strg[4]=108;strg[15]=1;if(z_literal_table_lookup(&tab,0,&bytes,&length))return 47;
    strg[15]=0;c.literal_user=&tab;c.literal_lookup=z_literal_table_lookup;
    FILE *debug=tmpfile();if(!debug)return 48;
    c.debug_output=debug;ZValue message=z_string(0);
    if(!z_builtin_show_debug_message(&c,&message,1,&v)||v.tag!=Z_UNDEFINED)return 49;
    rewind(debug);unsigned char line[4];
    if(fread(line,1,4,debug)!=4||memcmp(line,"a\0b\n",4)||fgetc(debug)!=EOF)return 50;
    fclose(debug);c.debug_output=NULL;
    const char *launch[]={"/fixture/game","--test"};
    c.launch_argv=launch;c.launch_argc=2;
    if(!z_builtin_parameter_count(&c,NULL,0,&v)||v.v.i!=1)return 51;
    for(int i=0;i<3;i++){
        ZValue index=z_i32(i);const char *expected_arg=i<2?launch[i]:"";
        if(!z_builtin_parameter_string(&c,&index,1,&v)||!z_string_view(&c,v,&bytes,&length)||strcmp(bytes,expected_arg))return 52+i;
    }
    c.launch_argc=1;if(!z_builtin_parameter_count(&c,NULL,0,&v)||v.v.i)return 55;
    for(int i=0;i<=1;i++){
        ZValue flag=z_bool(i);
        if(!z_builtin_string(&c,&flag,1,&v)||!z_string_view(&c,v,&bytes,&length)||length!=1||bytes[0]!='0'+i)return 56+i;
    }
    time_t before=time(NULL);
    if(!z_builtin_date_current_datetime(&c,NULL,0,&v)||v.tag!=Z_REAL)return 58;
    double seconds=(v.v.d-25569.0)*86400.0;
    if(seconds<(double)before-0.001||seconds>(double)time(NULL)+1.001)return 59;
    if(z_builtin_date_current_datetime(&c,&a,1,&v))return 60;
    ZMapStore maps={0};c.maps=&maps;e=0;
    ZValue map;
    if(!z_builtin_ds_map_create(&c,NULL,0,&map))return 61;
    ZValue pair[3]={map,z_i64(INT64_C(9007199254740993)),z_string(0)};
    if(!z_builtin_ds_map_set(&c,pair,3,&v)||!z_builtin_ds_map_find_value(&c,pair,2,&v)||v.tag!=Z_STRING||v.v.str!=0)return 62;
    pair[1]=z_i64(INT64_C(9007199254740992));
    if(!z_builtin_ds_map_find_value(&c,pair,2,&v)||v.tag!=Z_UNDEFINED)return 63;
    pair[1]=z_i32(7);pair[2]=z_i32(42);
    if(!z_builtin_ds_map_set(&c,pair,3,&v))return 64;
    pair[1]=(ZValue){.tag=Z_REAL,.v.d=7};
    if(!z_builtin_ds_map_find_value(&c,pair,2,&v)||v.tag!=Z_I32||v.v.i!=42)return 65;
    pair[2]=z_undefined();
    if(!z_builtin_ds_map_set(&c,pair,3,&v)||!z_builtin_ds_map_find_value(&c,pair,2,&v)||v.tag!=Z_UNDEFINED)return 66;
    if(!z_builtin_ds_map_exists(&c,pair,2,&v)||!v.v.i)return 67;
    if(!z_builtin_ds_map_destroy(&c,&map,1,&v))return 68;
    e=0;if(z_builtin_ds_map_find_value(&c,pair,2,&v)||e!=Z_ERR_VALUE)return 69;
    e=0;if(z_builtin_ds_map_find_value(&c,pair,1,&v)||e!=Z_ERR_CALL)return 70;
    z_maps_cleanup(&maps);
    c.sprite_catalog_ready=1;c.sprite_count=3;e=0;
    for(int i=-1;i<=3;i++){
        ZValue index=z_i32(i);
        if(!z_builtin_sprite_exists(&c,&index,1,&v)||v.tag!=Z_BOOL||v.v.i!=(i>=0&&i<3))return 71+i+1;
    }
    ZValue sprite=z_i64(2);
    if(!z_builtin_sprite_exists(&c,&sprite,1,&v)||!v.v.i)return 76;
    sprite=z_i64(INT64_MAX);if(!z_builtin_sprite_exists(&c,&sprite,1,&v)||v.v.i)return 79;
    sprite=z_i64(INT64_MIN);if(!z_builtin_sprite_exists(&c,&sprite,1,&v)||v.v.i)return 80;
    sprite=(ZValue){.tag=Z_REAL,.v.d=1.5};
    if(!z_builtin_sprite_exists(&c,&sprite,1,&v)||v.v.i)return 77;
    c.sprite_catalog_ready=0;
    if(z_builtin_sprite_exists(&c,&sprite,1,&v)||e!=Z_ERR_SCOPE)return 78;
    static const uint32_t names[]={17,42,99};
    c.sprite_catalog_ready=1;c.sprite_names=names;e=0;sprite=z_i32(0);
    if(!z_builtin_sprite_get_name(&c,&sprite,1,&v)||v.tag!=Z_STRING||v.v.str!=17)return 81;
    sprite=z_i64(2);
    if(!z_builtin_sprite_get_name(&c,&sprite,1,&v)||v.tag!=Z_STRING||v.v.str!=99)return 82;
    sprite=z_i32(3);
    if(z_builtin_sprite_get_name(&c,&sprite,1,&v)||e!=Z_ERR_VALUE)return 83;
    e=0;c.sprite_names=NULL;
    if(z_builtin_sprite_get_name(&c,&sprite,1,&v)||e!=Z_ERR_SCOPE)return 84;
    puts("Native startup helpers: 84/84 passed");return 0;
}
