/* POSIX host for app-private GameMaker text saves. root is host-owned,
 * absolute and ends in '/'. Traverse directories using descriptors. */
#ifndef ZERO_NATIVE_SAVE_H
#define ZERO_NATIVE_SAVE_H
#include <fcntl.h>
#include <stdlib.h>
#include <stdio.h>
#include <stdint.h>
#include <string.h>
#include <sys/stat.h>
#include <unistd.h>
static inline int z_game_file_exists(const char *root,const char *path,size_t length){
    if(!root||!path||!length||length==SIZE_MAX||memchr(path,0,length))return 0;
    size_t prefix=strlen(root);
    if(!prefix||root[0]!='/'||root[prefix-1]!='/')return 0;
    if(path[0]=='/'){
        if(length<=prefix||memcmp(root,path,prefix))return 0;
        path+=prefix;length-=prefix;
    }
    char *copy=malloc(length+1);
    if(!copy)return -1;
    memcpy(copy,path,length);copy[length]=0;
    int dir=open(root,O_RDONLY|O_DIRECTORY|O_CLOEXEC);
    int found=0;
    for(char *part=copy;dir>=0;){
        char *slash=strchr(part,'/');
        if(slash)*slash=0;
        if(!strcmp(part,".."))break;
        if(!slash){
            struct stat st;
            found=*part&&fstatat(dir,part,&st,AT_SYMLINK_NOFOLLOW)==0&&S_ISREG(st.st_mode);
            break;
        }
        if(*part&&strcmp(part,".")){
            int next=openat(dir,part,O_RDONLY|O_DIRECTORY|O_NOFOLLOW|O_CLOEXEC);
            close(dir);dir=next;
        }
        part=slash+1;
    }
    if(dir>=0)close(dir);
    free(copy);return found;
}
static inline FILE *z_open_save_text_mode(const char *root,const char *path,size_t length,int append){
    if(!root||!path||!length||memchr(path,0,length))return NULL;
    size_t prefix=strlen(root);
    if(!prefix||root[0]!='/'||root[prefix-1]!='/')return NULL;
    if(path[0]=='/'){
        if(length<=prefix||memcmp(path,root,prefix)!=0)return NULL;
        path+=prefix;length-=prefix;
    }
    if(length==SIZE_MAX||!length||path[length-1]=='/')return NULL;
    char *copy=malloc(length+1);
    if(!copy)return NULL;
    memcpy(copy,path,length);copy[length]=0;
    int dir=open(root,O_RDONLY|O_DIRECTORY|O_CLOEXEC);
    FILE *result=NULL;
    for(char *part=copy;dir>=0;){
        char *slash=strchr(part,'/');
        if(slash)*slash=0;
        if(!strcmp(part,".."))break;
        if(!slash){
            if(!*part||!strcmp(part,"."))break;
            int fd=openat(dir,part,O_WRONLY|O_CREAT|O_NOFOLLOW|O_NONBLOCK|O_CLOEXEC|(append?O_APPEND:0),0600);
            if(fd>=0){
                struct stat st;
                if(!fstat(fd,&st)&&S_ISREG(st.st_mode)&&(append||!ftruncate(fd,0)))result=fdopen(fd,append?"a":"w");
                if(!result)close(fd);
            }
            break;
        }
        if(*part&&strcmp(part,".")){
            int next=openat(dir,part,O_RDONLY|O_DIRECTORY|O_NOFOLLOW|O_CLOEXEC);
            close(dir);dir=next;
        }
        part=slash+1;
    }
    if(dir>=0)close(dir);
    free(copy);return result;
}
static inline FILE *z_open_save_text(const char *root,const char *path,size_t length){
    return z_open_save_text_mode(root,path,length,0);
}
static inline FILE *z_append_save_text(const char *root,const char *path,size_t length){
    return z_open_save_text_mode(root,path,length,1);
}
#endif
