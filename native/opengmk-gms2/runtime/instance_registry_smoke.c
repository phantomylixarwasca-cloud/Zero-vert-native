#include "zero_instance_registry.h"
int main(void){
    ZInstanceSlot slots[16];size_t order[16];ZInstanceRegistry r={0};
    int state=42;
    ZInstance a={.id=100001,.object=1,.x=12,.y=-4,.scale_x=1,.scale_y=-1,.state=&state};
    ZInstance b=a;b.id+=16;b.object=2;
    if(z_instances_init(&r,slots,order,15,3))return 1;
    if(!z_instances_init(&r,slots,order,16,3)||r.used||r.alive)return 2;
    if(!z_instances_add(&r,a)||!z_instances_add(&r,b)||r.alive!=2)return 3;
    ZInstance *p=z_instances_find(&r,a.id);
    if(!p||p->x!=12||p->state!=&state||z_instances_find(&r,b.id)->object!=2)return 4;
    if(z_instances_add(&r,a)||r.used!=2)return 5;
    ZInstance bad=a;bad.id=0;if(z_instances_add(&r,bad))return 6;
    bad.id=100003;bad.object=3;if(z_instances_add(&r,bad))return 7;
    size_t snapshot=r.used;
    if(!z_instances_destroy(&r,a.id)||z_instances_find(&r,a.id)||z_instances_at(&r,0)||r.alive!=1)return 8;
    if(z_instances_destroy(&r,a.id)||z_instances_add(&r,a)||r.used!=snapshot)return 9;
    ZInstance d=b;d.id=100004;if(!z_instances_add(&r,d)||z_instances_at(&r,1)->id!=b.id||z_instances_at(&r,snapshot)->id!=d.id)return 10;
    for(uint32_t i=0;i<5;i++){d.id=200000+i;if(!z_instances_add(&r,d))return 11;}
    d.id=200005;if(z_instances_add(&r,d)||r.used!=8||r.alive!=7||z_instances_find(&r,b.id)->object!=2)return 12;
    if(!z_instances_init(&r,slots,order,16,3)||z_instances_find(&r,b.id)||r.used||r.alive)return 13;
    return 0;
}
