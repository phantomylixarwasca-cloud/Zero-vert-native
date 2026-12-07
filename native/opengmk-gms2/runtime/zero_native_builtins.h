/* Restricted native math subset. No coercion of strings, handles or
 * nonfinite values. Returns real values; no claim of full GML parity. */
#ifndef ZERO_NATIVE_BUILTINS_H
#define ZERO_NATIVE_BUILTINS_H
#include "zero_native_runtime.h"
#include <stdio.h>
#include <stdlib.h>
#include <inttypes.h>
#include <time.h>

/* ARM64 Android and the Linux validation host both provide the POSIX
 * reentrant calendar functions, also when compiling callers in C11 mode. */
extern struct tm *localtime_r(const time_t *,struct tm *);
extern struct tm *gmtime_r(const time_t *,struct tm *);
/* Android and the Linux test host keep the device selected by the graphics
 * driver. Neither host sets a Windows GPU preference or requests a relaunch. */
static inline int z_builtin_gpu_pref_default(ZContext *c,const ZValue *args,size_t n,ZValue *out){
    (void)args;
    if(n)return z_fail(c,Z_ERR_CALL);
    *out=z_i32(0);
    return 1;
}
/* The standalone host has no initialized Steam client. Returning false lets
 * the game's own platform selection choose its offline implementation. */
static inline int z_builtin_steam_initialised(ZContext *c,const ZValue *args,size_t n,ZValue *out){
    (void)args;
    if(n)return z_fail(c,Z_ERR_CALL);
    *out=z_bool(0);
    return 1;
}
static inline int z_math_arg(ZValue v,double *x){return z_number(v,x)&&isfinite(*x);}
static inline int z_math_result(ZContext *c,double x,ZValue *out){
    if(!isfinite(x))return z_fail(c,Z_ERR_VALUE);
    *out=(ZValue){.tag=Z_REAL,.v.d=x};return 1;
}
static inline int z_builtin_date_current_datetime(ZContext *c,const ZValue *args,size_t n,ZValue *out){
    (void)args;
    if(n)return z_fail(c,Z_ERR_CALL);
    struct timespec now;
    if(timespec_get(&now,TIME_UTC)!=TIME_UTC)return z_fail(c,Z_ERR_VALUE);
    double seconds=(double)now.tv_sec+(double)now.tv_nsec/1e9;
    *out=(ZValue){.tag=Z_REAL,.v.d=25569.0+seconds/86400.0};
    return 1;
}
static inline int z_builtin_date_datetime_string(ZContext *c,const ZValue *args,size_t n,ZValue *out){
    if(n!=1||!args)return z_fail(c,Z_ERR_CALL);
    double days;
    if(!z_math_arg(args[0],&days)||days<25569.0||days>=2958466.0)return z_fail(c,Z_ERR_VALUE);
    /* Modern GML serial dates count days from 1899-12-30. Round to the
     * millisecond before dropping the fractional second to avoid rounding
     * an exact second down when its binary day fraction is inexact. */
    int64_t millis=llround((days-25569.0)*86400000.0);
    time_t seconds=(time_t)(millis/1000);
    struct tm calendar;
    if(!(c->date_utc?gmtime_r(&seconds,&calendar):localtime_r(&seconds,&calendar)))return z_fail(c,Z_ERR_VALUE);
    char text[Z_STRING_BYTES];
    size_t length=strftime(text,sizeof text,"%c",&calendar);
    if(!length)return z_fail(c,Z_ERR_VALUE);
    return z_string_intern(c,text,length,out);
}
static inline int z_text_open(ZContext *c,const ZValue *a,size_t n,ZValue *out,int append){
    if(n!=1||!a)return z_fail(c,Z_ERR_CALL);
    if(!c->text_files||!c->save_directory)return z_fail(c,Z_ERR_SCOPE);
    ZTextOpen open_file=append?c->text_files->open_append:c->text_files->open_write;
    if(!open_file)return z_fail(c,Z_ERR_SCOPE);
    const char *path;size_t len;
    if(!z_string_view(c,a[0],&path,&len))return 0;
    *out=z_i32(-1);
    for(size_t i=0;i<32;i++)if(!c->text_files->handles[i]){
        FILE *f=open_file(c->save_directory,path,len);
        if(f){c->text_files->handles[i]=f;*out=z_i32((int32_t)i+1);}
        break;
    }
    return 1;
}
static inline int z_builtin_file_exists(ZContext *c,const ZValue *a,size_t n,ZValue *out){
    if(n!=1||!a)return z_fail(c,Z_ERR_CALL);
    if(!c->file_exists||!c->program_directory||!c->save_directory)return z_fail(c,Z_ERR_SCOPE);
    const char *path;size_t length;
    if(!z_string_view(c,a[0],&path,&length))return 0;
    int found=c->file_exists(c->save_directory,path,length);
    if(found==0)found=c->file_exists(c->program_directory,path,length);
    if(found<0)return z_fail(c,Z_ERR_FRAME);
    *out=z_bool(found);return 1;
}
static inline int z_builtin_file_text_open_write(ZContext *c,const ZValue *a,size_t n,ZValue *out){
    return z_text_open(c,a,n,out,0);
}
static inline int z_builtin_file_text_open_append(ZContext *c,const ZValue *a,size_t n,ZValue *out){
    return z_text_open(c,a,n,out,1);
}
static inline FILE **z_text_slot(ZContext *c,ZValue handle){
    double id;
    if(!c->text_files||!z_number(handle,&id)||!isfinite(id)||id<1||id>32||trunc(id)!=id)return NULL;
    return &c->text_files->handles[(size_t)id-1];
}
static inline int z_builtin_file_text_close(ZContext *c,const ZValue *a,size_t n,ZValue *out){
    if(n!=1||!a)return z_fail(c,Z_ERR_CALL);
    FILE **slot=z_text_slot(c,a[0]);
    if(!slot||!*slot)return z_fail(c,Z_ERR_VALUE);
    int ok=fclose(*slot)==0;*slot=NULL;*out=z_bool(ok);return 1;
}
static inline int z_builtin_file_text_write_string(ZContext *c,const ZValue *a,size_t n,ZValue *out){
    if(n!=2||!a)return z_fail(c,Z_ERR_CALL);
    FILE **slot=z_text_slot(c,a[0]);const char *s;size_t len;
    if(!slot||!*slot)return z_fail(c,Z_ERR_VALUE);
    if(!z_string_view(c,a[1],&s,&len))return 0;
    if(fwrite(s,1,len,*slot)!=len)return z_fail(c,Z_ERR_VALUE);
    *out=z_undefined();return 1;
}
static inline int z_builtin_file_text_writeln(ZContext *c,const ZValue *a,size_t n,ZValue *out){
    if(n!=1||!a)return z_fail(c,Z_ERR_CALL);
    FILE **slot=z_text_slot(c,a[0]);
    if(!slot||!*slot||fputc('\n',*slot)==EOF)return z_fail(c,Z_ERR_VALUE);
    *out=z_undefined();return 1;
}
static inline void z_text_cleanup(ZTextFiles *files){
    for(size_t i=0;i<32;i++)if(files->handles[i]){fclose(files->handles[i]);files->handles[i]=NULL;}
}
static inline int z_builtin_parameter_count(ZContext *c,const ZValue *args,size_t n,ZValue *out){
    (void)args;
    if(n)return z_fail(c,Z_ERR_CALL);
    if(!c->launch_argv||!c->launch_argc||c->launch_argc-1>INT32_MAX)return z_fail(c,Z_ERR_SCOPE);
    *out=z_i32((int32_t)(c->launch_argc-1));return 1;
}
static inline int z_builtin_parameter_string(ZContext *c,const ZValue *args,size_t n,ZValue *out){
    if(n!=1||!args)return z_fail(c,Z_ERR_CALL);
    if(!c->launch_argv||!c->launch_argc)return z_fail(c,Z_ERR_SCOPE);
    double index;if(!z_math_arg(args[0],&index))return z_fail(c,Z_ERR_VALUE);
    index=trunc(index);
    const char *value="";
    if(index>=0&&index<=INT32_MAX&&(size_t)index<c->launch_argc)value=c->launch_argv[(size_t)index];
    if(!value)return z_fail(c,Z_ERR_SCOPE);
    return z_string_intern(c,value,strlen(value),out);
}
static inline int z_gui_extent(ZContext *c,size_t n,unsigned axis,ZValue *out){
    if(n)return z_fail(c,Z_ERR_CALL);
    if(!c->gui_size)return z_fail(c,Z_ERR_SCOPE);
    double extent=c->gui_size[axis];
    if(!isfinite(extent)||extent<=0)return z_fail(c,Z_ERR_VALUE);
    *out=(ZValue){.tag=Z_REAL,.v.d=extent};return 1;
}
static inline int z_builtin_gui_width(ZContext *c,const ZValue *args,size_t n,ZValue *out){
    (void)args;return z_gui_extent(c,n,0,out);
}
static inline int z_builtin_gui_height(ZContext *c,const ZValue *args,size_t n,ZValue *out){
    (void)args;return z_gui_extent(c,n,1,out);
}
static inline int z_builtin_abs(ZContext *c,const ZValue *a,size_t n,ZValue *out){
    double x;if(n!=1||!a)return z_fail(c,Z_ERR_CALL);
    if(!z_math_arg(a[0],&x))return z_fail(c,Z_ERR_VALUE);
    return z_math_result(c,x<0?-x:x,out);
}
static inline int z_builtin_sign(ZContext *c,const ZValue *a,size_t n,ZValue *out){
    double x;if(n!=1||!a)return z_fail(c,Z_ERR_CALL);
    if(!z_math_arg(a[0],&x))return z_fail(c,Z_ERR_VALUE);
    return z_math_result(c,(x>0)-(x<0),out);
}
static inline int z_builtin_sqr(ZContext *c,const ZValue *a,size_t n,ZValue *out){
    double x;if(n!=1||!a)return z_fail(c,Z_ERR_CALL);
    if(!z_math_arg(a[0],&x))return z_fail(c,Z_ERR_VALUE);
    return z_math_result(c,x*x,out);
}
static inline int z_math_extreme(ZContext *c,const ZValue *a,size_t n,ZValue *out,int max){
    double x,y;if(!a||n<1||n>64)return z_fail(c,Z_ERR_CALL);
    if(!z_math_arg(a[0],&x))return z_fail(c,Z_ERR_VALUE);
    for(size_t i=1;i<n;i++){if(!z_math_arg(a[i],&y))return z_fail(c,Z_ERR_VALUE);if(max?y>x:y<x)x=y;}
    return z_math_result(c,x,out);
}
static inline int z_builtin_min(ZContext *c,const ZValue *a,size_t n,ZValue *out){return z_math_extreme(c,a,n,out,0);}
static inline int z_builtin_max(ZContext *c,const ZValue *a,size_t n,ZValue *out){return z_math_extreme(c,a,n,out,1);}
static inline int z_builtin_clamp(ZContext *c,const ZValue *a,size_t n,ZValue *out){
    double x,lo,hi;if(n!=3||!a)return z_fail(c,Z_ERR_CALL);
    if(!z_math_arg(a[0],&x)||!z_math_arg(a[1],&lo)||!z_math_arg(a[2],&hi)||lo>hi)return z_fail(c,Z_ERR_VALUE);
    return z_math_result(c,x<lo?lo:x>hi?hi:x,out);
}
static inline int z_builtin_lerp(ZContext *c,const ZValue *a,size_t n,ZValue *out){
    double x,y,t;if(n!=3||!a)return z_fail(c,Z_ERR_CALL);
    if(!z_math_arg(a[0],&x)||!z_math_arg(a[1],&y)||!z_math_arg(a[2],&t))return z_fail(c,Z_ERR_VALUE);
    return z_math_result(c,x+(y-x)*t,out);
}
/* Screen space uses positive Y downward; GML angles use degrees, positive
 * counterclockwise. Only finite inputs and results are accepted. */
#define Z_PI 3.14159265358979323846264338327950288
#define Z_MATH_UNARY(name,expr) static inline int z_builtin_##name(ZContext *c,const ZValue *a,size_t n,ZValue *out){ \
    double x;if(n!=1||!a)return z_fail(c,Z_ERR_CALL); \
    if(!z_math_arg(a[0],&x))return z_fail(c,Z_ERR_VALUE); \
    return z_math_result(c,(expr),out); \
}
Z_MATH_UNARY(floor,floor(x))
Z_MATH_UNARY(ceil,ceil(x))
Z_MATH_UNARY(sqrt,sqrt(x))
Z_MATH_UNARY(sin,sin(x))
Z_MATH_UNARY(cos,cos(x))
Z_MATH_UNARY(dsin,sin(x*(Z_PI/180.0)))
Z_MATH_UNARY(dcos,cos(x*(Z_PI/180.0)))
Z_MATH_UNARY(degtorad,x*(Z_PI/180.0))
Z_MATH_UNARY(radtodeg,x*(180.0/Z_PI))
#undef Z_MATH_UNARY
static inline int z_points(ZContext *c,const ZValue *a,size_t n,double *dx,double *dy){
    double x1,y1,x2,y2;
    if(n!=4||!a)return z_fail(c,Z_ERR_CALL);
    if(!z_math_arg(a[0],&x1)||!z_math_arg(a[1],&y1)||!z_math_arg(a[2],&x2)||!z_math_arg(a[3],&y2))return z_fail(c,Z_ERR_VALUE);
    *dx=x2-x1;*dy=y2-y1;
    if(!isfinite(*dx)||!isfinite(*dy))return z_fail(c,Z_ERR_VALUE);
    return 1;
}
static inline int z_builtin_point_distance(ZContext *c,const ZValue *a,size_t n,ZValue *out){
    double dx,dy;if(!z_points(c,a,n,&dx,&dy))return 0;
    return z_math_result(c,hypot(dx,dy),out);
}
static inline int z_builtin_point_direction(ZContext *c,const ZValue *a,size_t n,ZValue *out){
    double dx,dy;if(!z_points(c,a,n,&dx,&dy))return 0;
    if(dx==0&&dy==0)return z_fail(c,Z_ERR_VALUE); /* degenerate direction not verified */
    double deg=atan2(-dy,dx)*(180.0/Z_PI);
    if(deg<0)deg+=360.0;
    return z_math_result(c,deg>=360.0?0.0:deg,out);
}
static inline int z_lengthdir(ZContext *c,const ZValue *a,size_t n,ZValue *out,int y){
    double length,angle;if(n!=2||!a)return z_fail(c,Z_ERR_CALL);
    if(!z_math_arg(a[0],&length)||!z_math_arg(a[1],&angle))return z_fail(c,Z_ERR_VALUE);
    double rad=fmod(angle,360.0)*(Z_PI/180.0);
    return z_math_result(c,length*(y?-sin(rad):cos(rad)),out);
}
static inline int z_builtin_lengthdir_x(ZContext *c,const ZValue *a,size_t n,ZValue *out){return z_lengthdir(c,a,n,out,0);}
static inline int z_builtin_lengthdir_y(ZContext *c,const ZValue *a,size_t n,ZValue *out){return z_lengthdir(c,a,n,out,1);}
#undef Z_PI
/* Exact tag predicates only. No inference that a symbol ID is a live object.
 * Undefined must be an explicit value; absent variable reads still fail. */
#define Z_TYPE_PRED(name,kind) static inline int z_builtin_##name(ZContext *c,const ZValue *a,size_t n,ZValue *out){ \
    if(n!=1||!a)return z_fail(c,Z_ERR_CALL); \
    *out=z_bool(a[0].tag==(kind));return 1; \
}
Z_TYPE_PRED(is_undefined,Z_UNDEFINED)
Z_TYPE_PRED(is_string,Z_STRING)
Z_TYPE_PRED(is_bool,Z_BOOL)
Z_TYPE_PRED(is_int32,Z_I32)
Z_TYPE_PRED(is_int64,Z_I64)
#undef Z_TYPE_PRED
/* Numeric-to-string subset. Non-numeric compound values are not serialized. */
static inline void z_map_clear_entries(ZMap *map){
    while(map->entries){
        ZMapEntry *entry=map->entries;
        map->entries=entry->next;free(entry);
    }
}
static inline void z_maps_cleanup(ZMapStore *maps){
    for(size_t i=0;i<128;i++){z_map_clear_entries(&maps->slots[i]);maps->slots[i].live=0;}
}
static inline int z_builtin_ds_map_create(ZContext *c,const ZValue *a,size_t n,ZValue *out){
    (void)a;
    if(n)return z_fail(c,Z_ERR_CALL);
    if(!c->maps)return z_fail(c,Z_ERR_SCOPE);
    for(int i=0;i<128;i++)if(!c->maps->slots[i].live){
        c->maps->slots[i].live=1;*out=z_i32(i);return 1;
    }
    return z_fail(c,Z_ERR_FRAME);
}
static inline ZMap *z_map_get(ZContext *c,ZValue id){
    ZValue index;
    if(!c->maps||!z_to_int(id,&index)||index.v.i<0||index.v.i>=128)return NULL;
    ZMap *map=&c->maps->slots[index.v.i];return map->live?map:NULL;
}
static inline int z_builtin_ds_map_destroy(ZContext *c,const ZValue *a,size_t n,ZValue *out){
    if(n!=1||!a)return z_fail(c,Z_ERR_CALL);
    ZMap *map=z_map_get(c,a[0]);if(!map)return z_fail(c,Z_ERR_VALUE);
    z_map_clear_entries(map);map->live=0;*out=z_undefined();return 1;
}
static inline int z_map_find(ZContext *c,ZMap *map,ZValue key,ZMapEntry **entry){
    if(key.tag!=Z_STRING&&key.tag!=Z_I64){double number;if(!z_math_arg(key,&number))return z_fail(c,Z_ERR_VALUE);}
    for(*entry=map->entries;*entry;*entry=(*entry)->next){
        ZValue other=(*entry)->key,same;
        if((key.tag==Z_STRING)!=(other.tag==Z_STRING))continue;
        if((key.tag==Z_I64)!=(other.tag==Z_I64)){
            ZValue integer=key.tag==Z_I64?key:other,number=key.tag==Z_I64?other:key;
            double value;
            if(!z_number(number,&value)||value < -0x1p63||value >= 0x1p63||trunc(value)!=value)continue;
            same=z_bool(integer.v.l==(int64_t)value);
        }else if(!z_eq_ctx(c,key,other,&same))return z_fail(c,Z_ERR_VALUE);
        if(same.v.i)break;
    }
    return 1;
}
static inline int z_builtin_ds_map_exists(ZContext *c,const ZValue *a,size_t n,ZValue *out){
    if(n!=2||!a)return z_fail(c,Z_ERR_CALL);
    ZMap *map=z_map_get(c,a[0]);if(!map)return z_fail(c,Z_ERR_VALUE);
    ZMapEntry *entry;if(!z_map_find(c,map,a[1],&entry))return 0;
    *out=z_bool(entry!=NULL);return 1;
}
static inline int z_builtin_ds_map_find_value(ZContext *c,const ZValue *a,size_t n,ZValue *out){
    if(n!=2||!a)return z_fail(c,Z_ERR_CALL);
    ZMap *map=z_map_get(c,a[0]);if(!map)return z_fail(c,Z_ERR_VALUE);
    ZMapEntry *entry;if(!z_map_find(c,map,a[1],&entry))return 0;
    *out=entry?entry->value:z_undefined();return 1;
}
static inline int z_builtin_ds_map_set(ZContext *c,const ZValue *a,size_t n,ZValue *out){
    if(n!=3||!a)return z_fail(c,Z_ERR_CALL);
    ZMap *map=z_map_get(c,a[0]);if(!map)return z_fail(c,Z_ERR_VALUE);
    ZMapEntry *entry;if(!z_map_find(c,map,a[1],&entry))return 0;
    if(!entry){
        entry=malloc(sizeof *entry);if(!entry)return z_fail(c,Z_ERR_FRAME);
        entry->key=a[1];entry->next=map->entries;map->entries=entry;
    }
    entry->value=a[2];*out=z_undefined();return 1;
}
static inline int z_builtin_ord(ZContext *c,const ZValue *a,size_t n,ZValue *out){
    if(n!=1||!a)return z_fail(c,Z_ERR_CALL);
    const char *text;size_t length;
    if(!z_string_view(c,a[0],&text,&length))return 0;
    const unsigned char *p=(const unsigned char *)text;
    if(!length||p[0]<128){*out=z_i32(length?p[0]:0);return 1;}
    unsigned lead=p[0],width;uint32_t scalar,min;
    if(lead>=194&&lead<=223){width=2;scalar=lead&31;min=128;}
    else if(lead>=224&&lead<=239){width=3;scalar=lead&15;min=2048;}
    else if(lead>=240&&lead<=244){width=4;scalar=lead&7;min=65536;}
    else return z_fail(c,Z_ERR_VALUE);
    if(length<width)return z_fail(c,Z_ERR_VALUE);
    for(unsigned i=1;i<width;i++){
        if((p[i]&192)!=128)return z_fail(c,Z_ERR_VALUE);
        scalar=scalar*64+(p[i]&63);
    }
    if(scalar<min||scalar>0x10ffff||(scalar>=0xd800&&scalar<=0xdfff))return z_fail(c,Z_ERR_VALUE);
    *out=z_i32((int32_t)scalar);return 1;
}
static inline int z_builtin_string_format(ZContext *c,const ZValue *a,size_t n,ZValue *out){
    if(n!=3||!a)return z_fail(c,Z_ERR_CALL);
    double number;ZValue left,dec;
    if(!z_math_arg(a[0],&number)||!z_to_int(a[1],&left)||!z_to_int(a[2],&dec))return z_fail(c,Z_ERR_VALUE);
    int places=dec.v.i,whole=left.v.i;
    if(whole<0||places<0||whole>=Z_STRING_BYTES||places>=Z_STRING_BYTES)return z_fail(c,Z_ERR_VALUE);
    int width=whole+(places?places+1:0);
    char temp[Z_STRING_BYTES];int len=snprintf(temp,sizeof temp,"%*.*f",width,places,number);
    if(len<0||(size_t)len>=sizeof temp)return z_fail(c,Z_ERR_VALUE);
    return z_string_intern(c,temp,(size_t)len,out);
}
/* Explicit struct toString only; implicit formatting is a separate feature. */
static inline int z_is_to_string_name(ZContext *c,uint32_t name){
    const char *text;size_t len;
    return c->literal_lookup&&c->literal_lookup(c->literal_user,name,&text,&len)&&text&&len==8&&!memcmp(text,"toString",8);
}
static inline int z_string_struct(ZContext *c,ZValue receiver,ZValue *out){
    ZStruct *s=z_struct_get(c,receiver);if(!s)return z_fail(c,Z_ERR_SCOPE);
    ZValue method=z_undefined();int found=0;
    for(size_t i=0;i<s->used;i++)if(s->fields[i].present&&z_is_to_string_name(c,s->fields[i].name)){
        method=s->fields[i].value;found=1;break;
    }
    if(!found&&c->statics&&s->constructor_static_owner&&c->static_names){
        for(size_t i=0;i<c->static_name_count&&!found;i++){
            if(!z_is_to_string_name(c,c->static_names[i].string_id))continue;
            for(size_t j=0;j<c->statics->used;j++){
                ZStaticSlot *slot=&c->statics->slots[j];
                if(slot->owner==s->constructor_static_owner&&slot->slot==c->static_names[i].slot){method=slot->value;found=1;break;}
            }
        }
    }
    if(!found)return z_fail(c,Z_ERR_VALUE);
    if(method.tag==Z_STATIC_METHOD){method.tag=Z_STRUCT_METHOD;method.v.method.receiver=receiver.v.str;}
    else if(method.tag==Z_FUNCTION){method=z_method(method.v.str,receiver.v.str);method.tag=Z_STRUCT_METHOD;}
    if(method.tag!=Z_STRUCT_METHOD&&method.tag!=Z_METHOD)return z_fail(c,Z_ERR_VALUE);
    ZValue result;
    if(!z_invoke_method(c,method,NULL,0,&result))return 0;
    if(result.tag!=Z_STRING)return z_fail(c,Z_ERR_VALUE);
    *out=result;return 1;
}
static inline int z_builtin_string(ZContext *c,const ZValue *a,size_t n,ZValue *out){
    if(n!=1||!a)return z_fail(c,Z_ERR_CALL);
    if(a[0].tag==Z_STRING){*out=a[0];return 1;}
    if(a[0].tag==Z_STRUCT)return z_string_struct(c,a[0],out);
    if(a[0].tag==Z_BOOL)return z_string_intern(c,a[0].v.i?"1":"0",1,out);
    char temp[Z_STRING_BYTES];int len;
    if(a[0].tag==Z_I32)len=snprintf(temp,sizeof temp,"%" PRId32,a[0].v.i);
    else if(a[0].tag==Z_I64)len=snprintf(temp,sizeof temp,"%" PRId64,a[0].v.l);
    else if(a[0].tag==Z_REAL&&isfinite(a[0].v.d)){
        double v=a[0].v.d;
        len=snprintf(temp,sizeof temp,trunc(v)==v?"%.0f":"%.2f",v==0?0.0:v);
    }else return z_fail(c,Z_ERR_VALUE);
    if(len<0||(size_t)len>=sizeof temp)return z_fail(c,Z_ERR_VALUE);
    return z_string_intern(c,temp,(size_t)len,out);
}
static inline int z_builtin_show_debug_message(ZContext *c,const ZValue *args,size_t n,ZValue *out){
    if(n!=1||!args)return z_fail(c,Z_ERR_CALL);
    if(!c->debug_output)return z_fail(c,Z_ERR_SCOPE);
    ZValue message;const char *bytes;size_t length;
    if(!z_builtin_string(c,args,1,&message)||!z_string_view(c,message,&bytes,&length))return 0;
    if(fwrite(bytes,1,length,c->debug_output)!=length||fputc('\n',c->debug_output)==EOF)return z_fail(c,Z_ERR_VALUE);
    *out=z_undefined();return 1;
}
/* Count validated UTF-8 code points, not bytes or grapheme clusters. */
static inline int z_builtin_string_length(ZContext *c,const ZValue *a,size_t n,ZValue *out){
    if(n!=1||!a)return z_fail(c,Z_ERR_CALL);
    const char *s;size_t len;if(!z_string_view(c,a[0],&s,&len))return 0;
    size_t count=0,i=0;
    while(i<len){
        unsigned char lead=(unsigned char)s[i++];unsigned tail;uint32_t cp,min;
        if(lead<0x80){tail=0;cp=lead;min=0;}
        else if(lead>=0xc2&&lead<=0xdf){tail=1;cp=lead&31;min=0x80;}
        else if(lead>=0xe0&&lead<=0xef){tail=2;cp=lead&15;min=0x800;}
        else if(lead>=0xf0&&lead<=0xf4){tail=3;cp=lead&7;min=0x10000;}
        else return z_fail(c,Z_ERR_VALUE);
        if(tail>len-i)return z_fail(c,Z_ERR_VALUE);
        for(unsigned k=0;k<tail;k++){
            unsigned char b=(unsigned char)s[i++];
            if((b&0xc0)!=0x80)return z_fail(c,Z_ERR_VALUE);
            cp=(cp<<6)|(b&63);
        }
        if(cp<min||cp>0x10ffff||(cp>=0xd800&&cp<=0xdfff))return z_fail(c,Z_ERR_VALUE);
        if(++count>INT32_MAX)return z_fail(c,Z_ERR_VALUE);
    }
    *out=z_i32((int32_t)count);return 1;
}
static inline int z_builtin_is_numeric(ZContext *c,const ZValue *a,size_t n,ZValue *out){
    if(n!=1||!a)return z_fail(c,Z_ERR_CALL);
    ZTag tag=a[0].tag;
    *out=z_bool(tag==Z_I32||tag==Z_I64||tag==Z_REAL||tag==Z_BOOL);return 1;
}
/* Bounded arrays: constructors allocate distinct handles in the current
 * arena. No GC, resizing beyond capacity, or copy-on-write is claimed. */
static inline int z_new_array(ZContext *c,size_t n,ZValue *out,ZArray **array){
    if(!c->array_arena)return z_fail(c,Z_ERR_SCOPE);
    if(n>Z_ARRAY_LEN||c->array_arena->used>=Z_ARRAY_CAP)return z_fail(c,Z_ERR_VALUE);
    uint32_t handle=(uint32_t)c->array_arena->used++;
    *array=&c->array_arena->arrays[handle];(*array)->length=n;
    *out=(ZValue){.tag=Z_ARRAY,.v.str=handle};return 1;
}
static inline int z_builtin_new_array(ZContext *c,const ZValue *a,size_t n,ZValue *out){
    if(n>64||(n&&!a))return z_fail(c,Z_ERR_CALL);
    ZArray *arr;ZValue result;if(!z_new_array(c,n,&result,&arr))return 0;
    for(size_t i=0;i<n;i++)arr->items[i]=a[i];
    *out=result;return 1;
}
static inline int z_builtin_array_create(ZContext *c,const ZValue *a,size_t n,ZValue *out){
    if(!a||(n!=1&&n!=2))return z_fail(c,Z_ERR_CALL);
    ZValue length;if(!z_to_int(a[0],&length)||length.v.i<0||length.v.i>Z_ARRAY_LEN)return z_fail(c,Z_ERR_VALUE);
    ZValue fill=n==2?a[1]:z_i32(0),result;ZArray *arr;
    if(!z_new_array(c,(size_t)length.v.i,&result,&arr))return 0;
    for(size_t i=0;i<arr->length;i++)arr->items[i]=fill;
    *out=result;return 1;
}
static inline int z_builtin_array_length(ZContext *c,const ZValue *a,size_t n,ZValue *out){
    if(n!=1||!a)return z_fail(c,Z_ERR_CALL);
    ZArray *arr=z_array_get(c,a[0]);if(!arr)return z_fail(c,Z_ERR_VALUE);
    *out=z_i32((int32_t)arr->length);return 1;
}
static inline int z_builtin_is_array(ZContext *c,const ZValue *a,size_t n,ZValue *out){
    if(n!=1||!a)return z_fail(c,Z_ERR_CALL);
    if(a[0].tag==Z_ARRAY&&!z_array_get(c,a[0]))return z_fail(c,Z_ERR_VALUE);
    *out=z_bool(a[0].tag==Z_ARRAY);return 1;
}
static inline int z_builtin_array_get(ZContext *c,const ZValue *a,size_t n,ZValue *out){
    if(n!=2||!a)return z_fail(c,Z_ERR_CALL);
    ZArray *arr=z_array_get(c,a[0]);ZValue idx;
    if(!arr||!z_to_int(a[1],&idx)||idx.v.i<0||(size_t)idx.v.i>=arr->length)return z_fail(c,Z_ERR_VALUE);
    *out=arr->items[idx.v.i];return 1;
}
/* Only the explicit registry is authoritative for instance identities.
 * Object asset selectors, all, and struct receivers need separate handling. */
static inline int z_builtin_this(ZContext *c,const ZValue *a,size_t n,ZValue *out){
    (void)a;
    if(n)return z_fail(c,Z_ERR_CALL);
    if(c->struct_self.tag==Z_STRUCT){*out=c->struct_self;return 1;}
    const ZReceiver *r=z_find_receiver(c,c->self_id);
    if(!r||!r->slots)return z_fail(c,Z_ERR_SCOPE);
    *out=z_receiver(r->id);return 1;
}
/* Query the active room registry, not the receiver storage table. Parent
 * matching uses the original object table; no deactivation API is implemented yet.
 * Insertion order is deterministic but is not claimed to match the original runner. */
static inline int z_query_instances(ZContext *c,ZValue target,size_t ordinal,size_t *count,uint32_t *found){
    if(!c->instance_registry)return z_fail(c,Z_ERR_SCOPE);
    ZInstanceRegistry *r=c->instance_registry;
    *count=0;*found=0;
    int all=0,by_object=0;uint32_t exact=0,object=0;
    if(target.tag==Z_RECEIVER)exact=target.v.str;
    else if(target.tag==Z_ASSET){
        if((target.v.str>>24)!=0)return z_fail(c,Z_ERR_VALUE);
        object=target.v.str&UINT32_C(0x00ffffff);by_object=1;
    }else if(target.tag==Z_I32){
        int32_t v=target.v.i;
        if(v==-4)return 1;
        if(v==-1)exact=c->self_id;
        else if(v==-2)exact=c->other_id;
        else if(v==-3)all=1;
        else if(v>=100000)exact=(uint32_t)v;
        else if(v>=0){object=(uint32_t)v;by_object=1;}
        else return z_fail(c,Z_ERR_VALUE);
    }else return z_fail(c,Z_ERR_VALUE);
    if(by_object&&(object>=r->object_count||!c->object_parents||c->object_count!=r->object_count))return z_fail(c,Z_ERR_SCOPE);
    if(!all&&!by_object){
        if(exact&&z_instances_find(r,exact)){*count=1;if(!ordinal)*found=exact;}
        return 1;
    }
    for(size_t i=0;i<r->used;i++){
        ZInstance *inst=z_instances_at(r,i);
        if(!inst||(!all&&!z_with_object_matches(c,inst->object,object)))continue;
        if(*count==ordinal)*found=inst->id;
        ++*count;
    }
    return 1;
}
/* GameMaker argument order: x, y, depth, object asset. Allocation, receiver
 * storage and immediate Create-event dispatch belong to the platform host. */
static inline int z_builtin_instance_create_depth(ZContext *c,const ZValue *a,size_t n,ZValue *out){
    if(!a||n!=4)return z_fail(c,Z_ERR_CALL);
    if(!c->create_depth)return z_fail(c,Z_ERR_SCOPE);
    if(a[3].tag!=Z_ASSET||(a[3].v.str>>24)!=0)return z_fail(c,Z_ERR_VALUE);
    if(!c->object_parents||!c->object_count)return z_fail(c,Z_ERR_SCOPE);
    uint32_t object=a[3].v.str&UINT32_C(0x00ffffff);
    if(object>=c->object_count)return z_fail(c,Z_ERR_VALUE);
    double x,y,depth;
    if(!z_number(a[0],&x)||!z_number(a[1],&y)||!z_number(a[2],&depth)||
       !isfinite(x)||!isfinite(y)||!isfinite(depth))return z_fail(c,Z_ERR_VALUE);
    return c->create_depth(c,x,y,depth,object,out);
}
static inline int z_builtin_instance_activate_object(ZContext *c,const ZValue *a,size_t n,ZValue *out){
    if(!a||n!=1)return z_fail(c,Z_ERR_CALL);
    ZInstanceRegistry *r=c->instance_registry;
    if(!r||!c->event_active)return z_fail(c,Z_ERR_SCOPE);
    ZValue target=a[0];
    int by_id=target.tag==Z_RECEIVER||(target.tag==Z_I32&&target.v.i>=100000);
    int all=target.tag==Z_I32&&target.v.i==-3;
    uint32_t id;
    if(target.tag==Z_ASSET||target.tag==Z_RECEIVER)id=target.v.str;
    else if(target.tag==Z_I32&&(target.v.i>=0||all))id=(uint32_t)target.v.i;
    else return z_fail(c,Z_ERR_VALUE);
    if(!all&&!by_id&&(id>=r->object_count||!c->object_parents||c->object_count!=r->object_count))return z_fail(c,Z_ERR_SCOPE);
    for(size_t i=0;i<r->used;i++){
        ZInstanceSlot *slot=&r->slots[r->order[i]];
        if(slot->status!=Z_INSTANCE_INACTIVE)continue;
        if(all||(by_id?slot->value.id==id:z_with_object_matches(c,slot->value.object,id)))
            slot->status=Z_INSTANCE_ACTIVATING;
    }
    *out=z_undefined();return 1;
}
static inline int z_builtin_instance_number(ZContext *c,const ZValue *a,size_t n,ZValue *out){
    if(n!=1||!a)return z_fail(c,Z_ERR_CALL);
    size_t count;uint32_t found;
    if(!z_query_instances(c,a[0],0,&count,&found))return 0;
    if(count>INT32_MAX)return z_fail(c,Z_ERR_VALUE);
    *out=z_i32((int32_t)count);return 1;
}
static inline int z_builtin_instance_find(ZContext *c,const ZValue *a,size_t n,ZValue *out){
    if(n!=2||!a)return z_fail(c,Z_ERR_CALL);
    ZValue index;
    if(!z_to_int(a[1],&index))return z_fail(c,Z_ERR_VALUE);
    if(index.v.i<0){*out=z_i32(-4);return 1;}
    size_t count;uint32_t found;
    if(!z_query_instances(c,a[0],(size_t)index.v.i,&count,&found))return 0;
    if(found>INT32_MAX)return z_fail(c,Z_ERR_VALUE);
    *out=z_i32(found?(int32_t)found:-4);return 1;
}
static inline int z_builtin_instance_exists(ZContext *c,const ZValue *a,size_t n,ZValue *out){
    if(n!=1||!a)return z_fail(c,Z_ERR_CALL);
    if(c->instance_registry){
        size_t count;uint32_t found;
        if(!z_query_instances(c,a[0],0,&count,&found))return 0;
        *out=z_bool(count!=0);return 1;
    }
    /* Legacy isolated fixtures with no complete room registry: exact IDs only. */
    if(!c->receivers)return z_fail(c,Z_ERR_SCOPE);
    uint32_t id=0;
    if(a[0].tag==Z_RECEIVER)id=a[0].v.str;
    else if(a[0].tag==Z_I32){
        if(a[0].v.i==-4){*out=z_bool(0);return 1;}
        if(a[0].v.i==-1)id=c->self_id;
        else if(a[0].v.i==-2)id=c->other_id;
        else if(a[0].v.i>=100000)id=(uint32_t)a[0].v.i;
        else return z_fail(c,Z_ERR_SCOPE);
    }else return z_fail(c,Z_ERR_VALUE);
    const ZReceiver *r=z_find_receiver(c,id);
    *out=z_bool(r&&r->slots);return 1;
}
/* Literal instance names are mapped to the same dense slots used by generated
 * self-variable accesses. SIZE_MAX marks an always-present engine instance field. */
static inline int z_builtin_variable_instance_exists(ZContext *c,const ZValue *a,size_t n,ZValue *out){
    if(n!=2||!a)return z_fail(c,Z_ERR_CALL);
    if(a[1].tag!=Z_STRING)return z_fail(c,Z_ERR_VALUE);
    if(a[1].v.str&Z_STRING_DYNAMIC)return z_fail(c,Z_ERR_SCOPE);
    uint32_t id=0;
    if(a[0].tag==Z_RECEIVER)id=a[0].v.str;
    else if(a[0].tag==Z_I32){
        if(a[0].v.i==-1)id=c->self_id;
        else if(a[0].v.i==-2)id=c->other_id;
        else if(a[0].v.i>0)id=(uint32_t)a[0].v.i;
    }else return z_fail(c,Z_ERR_VALUE);
    const ZReceiver *r=z_find_receiver(c,id);
    if(!r||!r->slots){*out=z_bool(0);return 1;}
    if(!c->instance_names)return z_fail(c,Z_ERR_SCOPE);
    const ZInstanceName *name=NULL;
    for(size_t i=0;i<c->instance_name_count;i++){
        if(c->instance_names[i].string_id==a[1].v.str){name=&c->instance_names[i];break;}
    }
    if(!name){*out=z_bool(0);return 1;}
    if(name->slot==SIZE_MAX){*out=z_bool(1);return 1;}
    if(!r->present||name->slot>=r->count||name->slot>=r->present_count)return z_fail(c,Z_ERR_SCOPE);
    *out=z_bool(r->present[name->slot]!=0);return 1;
}
/* Known literal names only, with explicit presence independent of value.
 * Unknown/dynamic names cannot be answered without a real string registry. */
static inline int z_builtin_variable_global_exists(ZContext *c,const ZValue *a,size_t n,ZValue *out){
    if(n!=1||!a)return z_fail(c,Z_ERR_CALL);
    if(a[0].tag!=Z_STRING)return z_fail(c,Z_ERR_VALUE);
    if(!c->global||!c->global_names||!c->global_present)return z_fail(c,Z_ERR_SCOPE);
    for(size_t i=0;i<c->global_name_count;i++){
        if(c->global_names[i].string_id!=a[0].v.str)continue;
        size_t slot=c->global_names[i].slot;
        if(slot>=c->global_count||slot>=c->global_present_count)return z_fail(c,Z_ERR_SCOPE);
        *out=z_bool(c->global_present[slot]!=0);return 1;
    }
    return z_fail(c,Z_ERR_SCOPE);
}
/* GML method(): bind a function identity to a verified live receiver.
 * Undefined and self select current self; other selects current other.
 * A raw positive instance ID must exist in the receiver registry.
 * Unregistered structs, null pointers and arbitrary object indices fail.
 * Construction does not imply that the target function is executable yet. */
/* The compiler passes this token to method() when declaring a constructor. */
static inline int z_builtin_new_object(ZContext *c,const ZValue *args,size_t n,ZValue *out){
    if(n==0)return z_struct_new(c,out);
    if(n>64||!args)return z_fail(c,Z_ERR_CALL);
    uint32_t fn;
    if(args[0].tag==Z_FUNCTION)fn=args[0].v.str;
    else if(args[0].tag==Z_METHOD&&!args[0].v.method.receiver)fn=args[0].v.method.function;
    else return z_fail(c,Z_ERR_VALUE);
    fprintf(stdout,"startup constructor: symbol=%u arity=%zu registered=%d\n",fn,n-1,c->functions&&fn<c->function_count&&c->functions[fn]!=NULL);
    if(!c->functions||fn>=c->function_count||!c->functions[fn])return z_fail(c,Z_ERR_CALL);
    ZValue instance;
    if(!z_struct_new(c,&instance))return 0;
    ZContext child=*c;child.struct_other=c->struct_self;child.struct_self=instance;
    child.other=c->self;child.other_count=c->self_count;child.other_id=c->self_id;
    child.self=NULL;child.self_count=0;child.self_id=0;
    ZValue stack[64],ignored;
    for(size_t i=1;i<n;i++)stack[n-1-i]=args[i];
    if(!z_call(&child,fn,stack,n-1,&ignored))return 0;
    *out=instance;return 1;
}
static inline int z_builtin_null_object(ZContext *c,const ZValue *args,size_t n,ZValue *out){
    (void)args;if(n)return z_fail(c,Z_ERR_CALL);
    *out=(ZValue){.tag=Z_CONSTRUCTOR_SCOPE};return 1;
}
static inline int z_builtin_method(ZContext *c,const ZValue *a,size_t n,ZValue *out){
    if(n!=2||!a)return z_fail(c,Z_ERR_CALL);
    uint32_t receiver=0,fn;
    ZValue target=a[0];
    /* BC17 -16 denotes a static method declaration, not an instance ID. */
    int static_method=target.tag==Z_I32&&target.v.i==-16;
    if(static_method&&(!c->statics||!c->static_owner))return z_fail(c,Z_ERR_SCOPE);
    if(target.tag==Z_UNDEFINED||(target.tag==Z_I32&&target.v.i==-1))target=c->struct_self;
    else if(target.tag==Z_I32&&target.v.i==-2)target=c->struct_other;
    if(target.tag==Z_STRUCT){
        if(!z_struct_get(c,target))return z_fail(c,Z_ERR_SCOPE);
        receiver=target.v.str;
    }
    else if(a[0].tag==Z_UNDEFINED)receiver=c->self_id;
    else if(a[0].tag==Z_RECEIVER)receiver=a[0].v.str;
    else if(a[0].tag==Z_I32){
        if(a[0].v.i==-1)receiver=c->self_id;
        else if(a[0].v.i==-2)receiver=c->other_id;
        else if(a[0].v.i>0)receiver=(uint32_t)a[0].v.i;
    }
    if(!static_method&&target.tag!=Z_STRUCT&&a[0].tag!=Z_CONSTRUCTOR_SCOPE&&!z_find_receiver(c,receiver))return z_fail(c,Z_ERR_SCOPE);
    if(a[1].tag==Z_FUNCTION)fn=a[1].v.str;
    else if(a[1].tag==Z_METHOD||a[1].tag==Z_STRUCT_METHOD||a[1].tag==Z_STATIC_METHOD)fn=a[1].v.method.function;
    else return z_fail(c,Z_ERR_VALUE);
    if(fn>=c->function_count)return z_fail(c,Z_ERR_CALL);
    *out=z_method(fn,receiver);
    if(static_method)out->tag=Z_STATIC_METHOD;
    else if(target.tag==Z_STRUCT)out->tag=Z_STRUCT_METHOD;
    return 1;
}
static inline int z_builtin_method_get_self(ZContext *c,const ZValue *a,size_t n,ZValue *out){
    if(n!=1||!a)return z_fail(c,Z_ERR_CALL);
    if(a[0].tag==Z_STRUCT_METHOD){*out=(ZValue){.tag=Z_STRUCT,.v.str=a[0].v.method.receiver};return 1;}
    *out=a[0].tag==Z_METHOD&&a[0].v.method.receiver?z_receiver(a[0].v.method.receiver):z_undefined();return 1;
}
static inline int z_builtin_method_get_index(ZContext *c,const ZValue *a,size_t n,ZValue *out){
    if(n!=1||!a)return z_fail(c,Z_ERR_CALL);
    *out=(a[0].tag==Z_METHOD||a[0].tag==Z_STRUCT_METHOD||a[0].tag==Z_STATIC_METHOD)?z_function(a[0].v.method.function):z_undefined();return 1;
}
static inline int z_builtin_is_method(ZContext *c,const ZValue *a,size_t n,ZValue *out){
    if(n!=1||!a)return z_fail(c,Z_ERR_CALL);
    *out=z_bool(a[0].tag==Z_METHOD||a[0].tag==Z_STRUCT_METHOD||a[0].tag==Z_STATIC_METHOD);return 1;
}

/* Dynamic struct fields are keyed by exact string-table identity. */
static inline int z_struct_args(ZContext *c,const ZValue *a,size_t n,ZStruct **s,uint32_t *name){
    if(n<2||!a)return z_fail(c,Z_ERR_CALL);
    if(a[0].tag!=Z_STRUCT||a[1].tag!=Z_STRING)return z_fail(c,Z_ERR_VALUE);
    if(a[1].v.str&Z_STRING_DYNAMIC)return z_fail(c,Z_ERR_SCOPE);
    *s=z_struct_get(c,a[0]);if(!*s)return z_fail(c,Z_ERR_VALUE);
    *name=a[1].v.str;return 1;
}
static inline int z_builtin_variable_struct_exists(ZContext *c,const ZValue *a,size_t n,ZValue *out){
    ZStruct *s;uint32_t name;if(n!=2||!z_struct_args(c,a,n,&s,&name))return 0;
    *out=z_bool(z_struct_find(s,name)!=SIZE_MAX);return 1;
}
static inline int z_builtin_variable_struct_get(ZContext *c,const ZValue *a,size_t n,ZValue *out){
    ZStruct *s;uint32_t name;if(n!=2||!z_struct_args(c,a,n,&s,&name))return 0;
    size_t at=z_struct_find(s,name);*out=at==SIZE_MAX?z_undefined():s->fields[at].value;return 1;
}
static inline int z_builtin_variable_struct_set(ZContext *c,const ZValue *a,size_t n,ZValue *out){
    ZStruct *s;uint32_t name;if(n!=3||!a)return z_fail(c,Z_ERR_CALL);
    if(!z_struct_args(c,a,n,&s,&name))return 0;
    size_t at=z_struct_find(s,name);
    if(at==SIZE_MAX){
        if(!z_struct_reserve(s,s->used+1))return z_fail(c,Z_ERR_FRAME);
        at=s->used++;s->fields[at].name=name;s->fields[at].present=1;
    }
    s->fields[at].value=a[2];*out=z_undefined();return 1;
}
static inline int z_builtin_variable_struct_remove(ZContext *c,const ZValue *a,size_t n,ZValue *out){
    ZStruct *s;uint32_t name;
    if(n!=2||!a)return z_fail(c,Z_ERR_CALL);
    if(!z_struct_args(c,a,n,&s,&name))return 0;
    size_t at=z_struct_find(s,name);
    if(at!=SIZE_MAX){
        memmove(&s->fields[at],&s->fields[at+1],(s->used-at-1)*sizeof s->fields[0]);
        memset(&s->fields[--s->used],0,sizeof s->fields[0]);
    }
    *out=z_undefined();return 1;
}
/* First supported subset: root-owned frame timers, positive integer period,
 * explicit bound callbacks, optional array args, finite or indefinite reps.
 * Seconds, custom parents and alternate expiry policies fail explicitly. */
static inline int z_builtin_time_source_create(ZContext *c,const ZValue *a,size_t n,ZValue *out){
    if(!a||n<4||n>7)return z_fail(c,Z_ERR_CALL);
    if(!c->time_sources)return z_fail(c,Z_ERR_SCOPE);
    if(a[0].tag!=Z_I32||(a[0].v.i!=0&&a[0].v.i!=1)||a[2].tag!=Z_I32||a[2].v.i!=1)return z_fail(c,Z_ERR_VALUE);
    double period;if(!z_number(a[1],&period)||!isfinite(period)||period<1||period>INT32_MAX||floor(period)!=period)return z_fail(c,Z_ERR_VALUE);
    ZValue callback=a[3],args=n>=5?a[4]:z_undefined();
    if(callback.tag!=Z_METHOD&&callback.tag!=Z_STRUCT_METHOD&&callback.tag!=Z_FUNCTION)return z_fail(c,Z_ERR_VALUE);
    size_t fn=callback.tag==Z_FUNCTION?callback.v.str:callback.v.method.function;
    if(!c->functions||fn>=c->function_count||!c->functions[fn])return z_fail(c,Z_ERR_CALL);
    if(args.tag!=Z_UNDEFINED){ZArray *arr=z_array_get(c,args);if(!arr||arr->length>64)return z_fail(c,Z_ERR_VALUE);}
    int32_t reps=1;if(n>=6){if(a[5].tag!=Z_I32||a[5].v.i==0||a[5].v.i< -1)return z_fail(c,Z_ERR_VALUE);reps=a[5].v.i;}
    /* Both documented expiry modes coincide for exact frame units. */
    if(n==7&&(a[6].tag!=Z_I32||(a[6].v.i!=0&&a[6].v.i!=1)))return z_fail(c,Z_ERR_VALUE);
    ZTimeSources *s=c->time_sources;if(s->used>=Z_TIMER_CAP)return z_fail(c,Z_ERR_SCOPE);
    size_t i=s->used++;s->slots[i]=(ZTimeSource){.callback=callback,.args=args,.period=(uint64_t)period,.repetitions=reps};
    *out=z_i32((int32_t)i+2);return 1;
}
static inline int z_builtin_time_source_start(ZContext *c,const ZValue *a,size_t n,ZValue *out){
    if(n!=1||!a)return z_fail(c,Z_ERR_CALL);
    ZTimeSources *s=c->time_sources;if(!s)return z_fail(c,Z_ERR_SCOPE);
    if(a[0].tag!=Z_I32||a[0].v.i<2||(size_t)(a[0].v.i-2)>=s->used)return z_fail(c,Z_ERR_VALUE);
    ZTimeSource *t=&s->slots[a[0].v.i-2];
    if(t->period>UINT64_MAX-s->tick)return z_fail(c,Z_ERR_FRAME);
    t->due=s->tick+t->period;t->remaining=t->repetitions;t->running=1;
    *out=z_undefined();return 1;
}
/* Numeric indices into the validated original SPRT table.
 * Typed asset references remain unsupported until their tag ABI is verified. */
static inline int z_builtin_sprite_exists(ZContext *c,const ZValue *a,size_t n,ZValue *out){
    if(n!=1||!a)return z_fail(c,Z_ERR_CALL);
    if(!c->sprite_catalog_ready)return z_fail(c,Z_ERR_SCOPE);
    if(a[0].tag==Z_ASSET)return z_fail(c,Z_ERR_VALUE);
    if(a[0].tag==Z_I64){*out=z_bool(a[0].v.l>=0&&(uint64_t)a[0].v.l<c->sprite_count);return 1;}
    double id;
    if(!z_number(a[0],&id)||!isfinite(id)){*out=z_bool(0);return 1;}
    *out=z_bool(id>=0&&id<(double)c->sprite_count&&floor(id)==id);return 1;
}
/* Return the original string literal ID; never invent a resource name. */
static inline int z_builtin_sprite_get_name(ZContext *c,const ZValue *a,size_t n,ZValue *out){
    if(n!=1||!a)return z_fail(c,Z_ERR_CALL);
    if(!c->sprite_catalog_ready||!c->sprite_names)return z_fail(c,Z_ERR_SCOPE);
    ZValue exists;
    if(!z_builtin_sprite_exists(c,a,n,&exists))return 0;
    if(!exists.v.i)return z_fail(c,Z_ERR_VALUE);
    size_t index;
    if(a[0].tag==Z_I64)index=(size_t)a[0].v.l;
    else{double id;if(!z_number(a[0],&id))return z_fail(c,Z_ERR_VALUE);index=(size_t)id;}
    *out=z_string(c->sprite_names[index]);return 1;
}
static inline int z_builtin_is_struct(ZContext *c,const ZValue *a,size_t n,ZValue *out){
    if(n!=1||!a)return z_fail(c,Z_ERR_CALL);
    if(a[0].tag==Z_STRUCT&&!z_struct_get(c,a[0]))return z_fail(c,Z_ERR_VALUE);
    *out=z_bool(a[0].tag==Z_STRUCT);return 1;
}
/* Mutable bounded array operations. This diagnostic arena does not implement
 * GameMaker copy-on-write, shared nested-array propagation, or GC. */
static inline int z_builtin_array_push(ZContext *c,const ZValue *a,size_t n,ZValue *out){
    if(!a||n<2||n>64)return z_fail(c,Z_ERR_CALL);
    ZArray *arr=z_array_get(c,a[0]);if(!arr)return z_fail(c,Z_ERR_VALUE);
    if(n-1>Z_ARRAY_LEN-arr->length)return z_fail(c,Z_ERR_VALUE);
    for(size_t i=1;i<n;i++)arr->items[arr->length++]=a[i];
    *out=z_undefined();return 1;
}
static inline int z_builtin_array_pop(ZContext *c,const ZValue *a,size_t n,ZValue *out){
    if(n!=1||!a)return z_fail(c,Z_ERR_CALL);
    ZArray *arr=z_array_get(c,a[0]);if(!arr)return z_fail(c,Z_ERR_VALUE);
    if(!arr->length){*out=z_undefined();return 1;}
    *out=arr->items[--arr->length];arr->items[arr->length]=z_undefined();return 1;
}
static inline int z_builtin_array_resize(ZContext *c,const ZValue *a,size_t n,ZValue *out){
    if(n!=2||!a)return z_fail(c,Z_ERR_CALL);
    ZArray *arr=z_array_get(c,a[0]);ZValue size;
    if(!arr||!z_to_int(a[1],&size)||size.v.i<0||size.v.i>Z_ARRAY_LEN)return z_fail(c,Z_ERR_VALUE);
    size_t next=(size_t)size.v.i;
    if(next>arr->length)for(size_t i=arr->length;i<next;i++)arr->items[i]=z_i32(0);
    else for(size_t i=next;i<arr->length;i++)arr->items[i]=z_undefined();
    arr->length=next;*out=z_undefined();return 1;
}
static inline int z_builtin_array_delete(ZContext *c,const ZValue *a,size_t n,ZValue *out){
    if(n!=3||!a)return z_fail(c,Z_ERR_CALL);
    ZArray *arr=z_array_get(c,a[0]);ZValue index,count;
    if(!arr||!z_to_int(a[1],&index)||!z_to_int(a[2],&count)||!count.v.i)return z_fail(c,Z_ERR_VALUE);
    int64_t at=index.v.i;if(at<0)at+=(int64_t)arr->length;
    int64_t amount=count.v.i,start=at;
    if(amount<0){start=at+amount+1;amount=-amount;}
    if(start<0||start>(int64_t)arr->length||amount<0||start+amount>(int64_t)arr->length)return z_fail(c,Z_ERR_VALUE);
    for(size_t i=(size_t)start;i+(size_t)amount<arr->length;i++)arr->items[i]=arr->items[i+(size_t)amount];
    for(size_t i=arr->length-(size_t)amount;i<arr->length;i++)arr->items[i]=z_undefined();
    arr->length-=(size_t)amount;*out=z_undefined();return 1;
}
static inline int z_builtin_array_insert(ZContext *c,const ZValue *a,size_t n,ZValue *out){
    if(!a||n<3||n>64)return z_fail(c,Z_ERR_CALL);
    ZArray *arr=z_array_get(c,a[0]);ZValue index;
    if(!arr||!z_to_int(a[1],&index))return z_fail(c,Z_ERR_VALUE);
    int64_t at=index.v.i;if(at<0)at+=(int64_t)arr->length;
    if(at<0)at=0;
    if(at>(int64_t)Z_ARRAY_LEN||n-2>Z_ARRAY_LEN-(size_t)at)return z_fail(c,Z_ERR_VALUE);
    if((size_t)at>arr->length){
        for(size_t i=arr->length;i<(size_t)at;i++)arr->items[i]=z_i32(0);
        arr->length=(size_t)at;
    }
    size_t count=n-2;
    if(count>Z_ARRAY_LEN-arr->length)return z_fail(c,Z_ERR_VALUE);
    for(size_t i=arr->length;i>(size_t)at;i--)arr->items[i+count-1]=arr->items[i-1];
    for(size_t i=0;i<count;i++)arr->items[(size_t)at+i]=a[i+2];
    arr->length+=count;*out=z_undefined();return 1;
}

#endif
