/* Bounded lookup into the original GameMaker STRG chunk. Returned views
 * stay valid for the lifetime of the loaded, immutable chunk. */
#ifndef ZERO_NATIVE_LITERALS_H
#define ZERO_NATIVE_LITERALS_H
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <limits.h>
typedef struct { unsigned char *bytes; size_t size; uint64_t offset; } ZLiteralTable;

static inline uint32_t z_literal_word(const unsigned char *p){
    return (uint32_t)p[0]|(uint32_t)p[1]<<8|(uint32_t)p[2]<<16|(uint32_t)p[3]<<24;
}
static inline int z_literal_table_lookup(void *user,uint32_t id,const char **text,size_t *len){
    const ZLiteralTable *t=user;
    if(!t||!t->bytes||t->size<4||!text||!len)return 0;
    size_t count=z_literal_word(t->bytes);
    if(count>(t->size-4)/4||id>=count)return 0;
    uint64_t absolute=z_literal_word(t->bytes+4+(size_t)id*4);
    if(absolute<t->offset||absolute-t->offset>t->size-4)return 0;
    size_t record=(size_t)(absolute-t->offset);
    if(record<4+count*4)return 0;
    size_t length=z_literal_word(t->bytes+record);
    size_t available=t->size-record-4;
    if(length>=available||t->bytes[record+4+length]!=0)return 0;
    *text=(const char *)(t->bytes+record+4);*len=length;return 1;
}
static inline int z_literal_table_open(ZLiteralTable *out,const char *path,uint64_t offset,uint32_t size){
    if(!out||out->bytes||!path||offset>LONG_MAX||size<4)return 0;
    FILE *file=fopen(path,"rb");
    if(!file)return 0;
    long end=-1;
    if(fseek(file,0,SEEK_END)==0)end=ftell(file);
    if(end<0||offset>(uint64_t)end||size>(uint64_t)end-offset||fseek(file,(long)offset,SEEK_SET)!=0){
        fclose(file);return 0;
    }
    unsigned char *bytes=malloc(size);
    int ok=bytes&&fread(bytes,1,size,file)==size;
    fclose(file);
    if(!ok||z_literal_word(bytes)>(size-4)/4){free(bytes);return 0;}
    *out=(ZLiteralTable){.bytes=bytes,.size=size,.offset=offset};return 1;
}
static inline void z_literal_table_close(ZLiteralTable *t){
    if(t){free(t->bytes);*t=(ZLiteralTable){0};}
}
#endif
