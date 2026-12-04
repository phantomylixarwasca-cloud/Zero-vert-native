/* Execute fixed-format machine code emitted locally from literal-only leaves.
 * Never map imported bytecode as executable. Writable and executable permissions
 * are mutually exclusive; the mapping is destroyed immediately after testing. */
#include <stdint.h>
#include <stddef.h>
#include <string.h>
#include <sys/mman.h>
#include <unistd.h>
#include <errno.h>
typedef struct {uint64_t tag,bits;} Value;
typedef Value (*Leaf)(void);
int zero_execute_leaves(const uint32_t *words,size_t count,Value *out){
    if(!words||!out||count==0||count>65536)return EINVAL;
    size_t n=count*32;
    long page=sysconf(_SC_PAGESIZE);if(page<=0)return EINVAL;
    size_t size=(n+(size_t)page-1)/(size_t)page*(size_t)page;
    void *mem=mmap(NULL,size,PROT_READ|PROT_WRITE,MAP_PRIVATE|MAP_ANONYMOUS,-1,0);
    if(mem==MAP_FAILED)return errno;
    memcpy(mem,words,n);
    __builtin___clear_cache((char*)mem,(char*)mem+n);
    if(mprotect(mem,size,PROT_READ|PROT_EXEC)!=0){int e=errno;munmap(mem,size);return e;}
    for(size_t i=0;i<count;i++){Leaf fn=(Leaf)((char*)mem+i*32);out[i]=fn();}
    munmap(mem,size);return 0;
}
