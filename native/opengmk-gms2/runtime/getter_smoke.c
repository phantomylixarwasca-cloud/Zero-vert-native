#include <stdint.h>
#include <stddef.h>
#include <stdio.h>
#include <string.h>
#include <sys/mman.h>
#include <unistd.h>
typedef struct {uint64_t tag,bits;} Value;
typedef Value(*Getter)(const Value *);
int main(void){
    const uint32_t code[]={0xd503245f,0xa9400400,0xd65f03c0,0xd503201f,0xd503201f,0xd503201f,0xd503201f,0xd503201f};
    long page=sysconf(_SC_PAGESIZE);if(page<=0)return 1;
    void *p=mmap(NULL,(size_t)page,PROT_READ|PROT_WRITE,MAP_PRIVATE|MAP_ANONYMOUS,-1,0);
    if(p==MAP_FAILED)return 2;
    memcpy(p,code,sizeof code);__builtin___clear_cache(p,(char*)p+sizeof code);
    if(mprotect(p,(size_t)page,PROT_READ|PROT_EXEC))return 3;
    Getter f=(Getter)p;Value cases[]={{1,0x13579bdf},{3,0x400921fb54442d18},{5,19}};
    unsigned passed=0;
    for(unsigned i=0;i<3;i++){Value r=f(&cases[i]);if(r.tag==cases[i].tag&&r.bits==cases[i].bits)passed++;}
    munmap(p,(size_t)page);
    printf("ARM64 resolved getter fixture: passed=%u total=3\n",passed);
    return passed!=3;
}
