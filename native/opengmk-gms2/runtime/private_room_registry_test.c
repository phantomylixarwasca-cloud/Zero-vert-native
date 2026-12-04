/* Native room registry test against a private little-endian metadata stream.
 * All placements are materialized and looked up on ARM64. No events executed. */
#include "zero_instance_registry.h"
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <math.h>
typedef struct{uint32_t sprite;int32_t depth;uint32_t visible;} ObjectMeta;
static int read_words(FILE *f,uint32_t *v,size_t n){
    for(size_t i=0;i<n;i++){
        unsigned char b[4];if(fread(b,1,4,f)!=4)return 0;
        v[i]=(uint32_t)b[0]|(uint32_t)b[1]<<8|(uint32_t)b[2]<<16|(uint32_t)b[3]<<24;
    }return 1;
}
static float fl(uint32_t x){float v;memcpy(&v,&x,4);return v;}
static int32_t si(uint32_t x){int32_t v;memcpy(&v,&x,4);return v;}
static int same_float(float a,float b){return memcmp(&a,&b,sizeof a)==0;}
static int same(const ZInstance *a,const ZInstance *b){
    return a&&b&&a->id==b->id&&a->object==b->object&&a->x==b->x&&a->y==b->y&&
        same_float(a->scale_x,b->scale_x)&&same_float(a->scale_y,b->scale_y)&&
        same_float(a->rotation,b->rotation)&&same_float(a->image_speed,b->image_speed)&&
        a->image_index==b->image_index&&a->color==b->color&&a->state==b->state;
}
static int check_room(FILE *f,ObjectMeta *objects,size_t object_count,size_t *total,size_t *visible,size_t *sprites,size_t *largest){
    uint32_t n;if(!read_words(f,&n,1)||n>1000000)return 0;
    size_t cap=4;while(cap<(size_t)n*2)cap*=2;
    ZInstanceSlot *slots=calloc(cap,sizeof *slots);size_t *order=calloc(cap,sizeof *order);
    ZInstance *expected=calloc(n?n:1,sizeof *expected);
    ZInstanceRegistry r={0};int ok=0;
    if(!slots||!order||!expected||!z_instances_init(&r,slots,order,cap,object_count))goto done;
    for(size_t i=0;i<n;i++){
        uint32_t v[10];if(!read_words(f,v,10)||v[1]>=object_count)goto done;
        ZInstance a={.id=v[0],.object=v[1],.x=si(v[2]),.y=si(v[3]),.scale_x=fl(v[4]),.scale_y=fl(v[5]),.rotation=fl(v[6]),.image_speed=fl(v[7]),.image_index=si(v[8]),.color=v[9],.state=&objects[v[1]]};
        if(!isfinite(a.scale_x)||!isfinite(a.scale_y)||!isfinite(a.rotation)||!isfinite(a.image_speed))goto done;
        expected[i]=a;if(!z_instances_add(&r,a))goto done;
    }
    if(r.alive!=n||r.used!=n)goto done;
    for(size_t i=0;i<n;i++){
        ZInstance *a=z_instances_at(&r,i);
        if(!same(a,&expected[i])||z_instances_find(&r,expected[i].id)!=a)goto done;
        ObjectMeta *o=a->state;
        if(o!=&objects[a->object])goto done;
        *visible+=o->visible!=0;
        *sprites+=(o->visible!=0&&o->sprite!=UINT32_MAX);
    }
    for(size_t i=0;i<n;i++){
        uint32_t id=expected[i].id;
        if(!z_instances_destroy(&r,id)||z_instances_find(&r,id)||z_instances_at(&r,i))goto done;
    }
    if(r.alive!=0)goto done;
    *total+=n;if(n>*largest)*largest=n;ok=1;
done:
    free(expected);free(order);free(slots);return ok;
}
int main(int argc,char **argv){
    if(argc!=2)return 1;
    FILE *f=fopen(argv[1],"rb");if(!f)return 2;
    uint32_t h[3];
    if(!read_words(f,h,3)||h[0]!=0x5a524d31||!h[1]||h[1]>1000000||h[2]>1000000){fclose(f);return 3;}
    ObjectMeta *objects=calloc(h[1],sizeof *objects);if(!objects){fclose(f);return 4;}
    int ok=1;size_t total=0,visible=0,sprites=0,largest=0;
    for(size_t i=0;i<h[1];i++){
        uint32_t v[3];if(!read_words(f,v,3)||v[2]>1){ok=0;break;}
        objects[i]=(ObjectMeta){v[0],si(v[1]),v[2]};
    }
    for(size_t i=0;ok&&i<h[2];i++)if(!check_room(f,objects,h[1],&total,&visible,&sprites,&largest)){fprintf(stderr,"Registry validation failed at room index %zu\n",i);ok=0;}
    if(fgetc(f)!=EOF||ferror(f))ok=0;
    if(ok)printf("Private ARM64 live registry fixture: rooms=%u objects=%u admitted=%zu visible=%zu visible_with_sprite=%zu max_live=%zu all_destroyed=1\n",h[2],h[1],total,visible,sprites,largest);
    free(objects);fclose(f);return ok?0:5;
}
