#include "camera_cells.h"
#include <vector>
#include <random>
#include <cassert>
#include <cstdio>
int main(){
 std::mt19937 r(64);std::uniform_real_distribution<float> pos(-600,10600),size(0,180);ZsGrid g{0,0,128,80,80};
 std::vector<ZsBox> b;for(int i=0;i<12000;i++){float x=pos(r),y=pos(r);b.push_back({x,y,x+size(r),y+size(r)});}b.push_back({128,128,128,128});b.push_back({-100,-100,12000,12000});
 std::vector<uint32_t> offsets(g.cols*g.rows+1),scratch(g.cols*g.rows),out(b.size());std::vector<uint8_t> marks(b.size());uint32_t count=0;assert(zs_cells_build(g,b.data(),b.size(),offsets.data(),scratch.data(),nullptr,0,&count)==0);std::vector<uint32_t> ids(count);assert(zs_cells_build(g,b.data(),b.size(),offsets.data(),scratch.data(),ids.data(),ids.size(),&count)==0);
 for(int t=0;t<4000;t++){float x=pos(r),y=pos(r);ZsBox c{x,y,x+720,y+420};if(t==0)c={128,128,128,128};if(t==1)c={-1000,-1000,14000,14000};int got=zs_cells_query_sparse(g,b.data(),b.size(),offsets.data(),ids.data(),c,marks.data(),out.data());int expect=0;for(uint32_t i=0;i<b.size();i++)if(b[i].x0<=c.x1&&b[i].x1>=c.x0&&b[i].y0<=c.y1&&b[i].y1>=c.y0){assert(expect<got&&out[expect]==i);++expect;}assert(expect==got);}
 std::vector<uint16_t> indices(16384*6);assert(zs_quad_indices(16384,indices.data(),indices.size())==98304);assert(indices.back()==65535);assert(zs_quad_indices(16385,indices.data(),indices.size())==-1);assert(zs_quad_indices(2,indices.data(),11)==-1);puts("PASS: 4000 camera queries vs brute force; exact original order; 16-bit boundary and capacity checks.");
}
