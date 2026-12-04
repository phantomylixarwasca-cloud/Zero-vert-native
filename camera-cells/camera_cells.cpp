#include "camera_cells.h"
#define ZS_API __attribute__((visibility("default")))
namespace {
constexpr uint32_t max_cells=1048576;
bool finite(float a){return a<=3.402823466e38f && a>=-3.402823466e38f;}
bool valid(ZsBox a){return finite(a.x0)&&finite(a.y0)&&finite(a.x1)&&finite(a.y1)&&a.x0<=a.x1&&a.y0<=a.y1;}
bool grid_ok(ZsGrid g){return g.cols&&g.rows&&g.cols<=max_cells/g.rows&&finite(g.x0)&&finite(g.y0)&&finite(g.cell)&&g.cell>0;}
uint32_t idx(float x,float origin,float size,uint32_t cells){double a=(static_cast<double>(x)-origin)/size;if(a<=0)return 0;if(a>=cells)return cells-1;return static_cast<uint32_t>(a);}
struct Range{uint32_t x0,y0,x1,y1;};
Range range(ZsGrid g,ZsBox a){return {idx(a.x0,g.x0,g.cell,g.cols),idx(a.y0,g.y0,g.cell,g.rows),idx(a.x1,g.x0,g.cell,g.cols),idx(a.y1,g.y0,g.cell,g.rows)};}
bool overlap(ZsBox a,ZsBox b){return a.x0<=b.x1&&a.x1>=b.x0&&a.y0<=b.y1&&a.y1>=b.y0;}
void sift(uint32_t* a,uint32_t root,uint32_t n){while(root<n/2){uint32_t child=root*2+1;if(child+1<n&&a[child]<a[child+1])++child;if(a[root]>=a[child])break;uint32_t t=a[root];a[root]=a[child];a[child]=t;root=child;}}
void ordered(uint32_t* a,uint32_t n){for(uint32_t i=n/2;i>0;--i)sift(a,i-1,n);for(uint32_t i=n;i>1;--i){uint32_t t=a[0];a[0]=a[i-1];a[i-1]=t;sift(a,0,i-1);}}
}
extern "C" ZS_API int zs_cells_build(ZsGrid g,const ZsBox* boxes,uint32_t n,uint32_t* offsets,uint32_t* scratch,uint32_t* ids,uint32_t cap,uint32_t* required){
 if(!grid_ok(g)||(!boxes&&n)||!offsets||!scratch||!required||n>0x7fffffffu)return -1;
 uint32_t cells=g.cols*g.rows;for(uint32_t c=0;c<cells;++c)scratch[c]=0;
 for(uint32_t i=0;i<n;++i){if(!valid(boxes[i]))return -1;auto r=range(g,boxes[i]);for(uint32_t y=r.y0;y<=r.y1;++y)for(uint32_t x=r.x0;x<=r.x1;++x)++scratch[y*g.cols+x];}
 uint64_t total=0;for(uint32_t c=0;c<cells;++c){offsets[c]=static_cast<uint32_t>(total);total+=scratch[c];if(total>0xffffffffu)return -2;scratch[c]=offsets[c];}offsets[cells]=static_cast<uint32_t>(total);*required=offsets[cells];
 if(!ids)return 0;if(cap<*required)return -2;
 for(uint32_t i=0;i<n;++i){auto r=range(g,boxes[i]);for(uint32_t y=r.y0;y<=r.y1;++y)for(uint32_t x=r.x0;x<=r.x1;++x)ids[scratch[y*g.cols+x]++]=i;}return 0;
}
extern "C" ZS_API int zs_cells_query_sparse(ZsGrid g,const ZsBox* boxes,uint32_t n,const uint32_t* offsets,const uint32_t* ids,ZsBox camera,uint8_t* marks,uint32_t* out){
 if(!grid_ok(g)||!offsets||(!ids&&offsets[g.cols*g.rows])||(!boxes&&n)||(!marks&&n)||(!out&&n)||!valid(camera)||n>0x7fffffffu)return -1;
 uint32_t k=0;auto r=range(g,camera);
 for(uint32_t y=r.y0;y<=r.y1;++y)for(uint32_t x=r.x0;x<=r.x1;++x){uint32_t c=y*g.cols+x;for(uint32_t j=offsets[c];j<offsets[c+1];++j){uint32_t i=ids[j];if(i>=n){for(uint32_t l=0;l<k;++l)marks[out[l]]=0;return -1;}if(!marks[i]&&overlap(boxes[i],camera)){marks[i]=1;out[k++]=i;}}}
 for(uint32_t i=0;i<k;++i)marks[out[i]]=0;ordered(out,k);return static_cast<int>(k);
}
extern "C" ZS_API int zs_quad_indices(uint32_t n,uint16_t* out,uint32_t cap){
 if(n>16384||cap<n*6||(!out&&n))return -1;for(uint32_t i=0;i<n;++i){uint32_t b=i*4,k=i*6;out[k]=b;out[k+1]=b+1;out[k+2]=b+2;out[k+3]=b;out[k+4]=b+2;out[k+5]=b+3;}return static_cast<int>(n*6);
}
