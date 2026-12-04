#pragma once
#include <stdint.h>
#ifdef __cplusplus
extern "C" {
#endif
typedef struct { float x0,y0,x1,y1; } ZsBox;
typedef struct { float x0,y0,cell; uint32_t cols,rows; } ZsGrid;
// Caller-owned arrays; offsets has cols*rows+1 entries, scratch cols*rows.
// Call with ids=null to get required size. Bounds must include all visual effects.
int zs_cells_build(ZsGrid g,const ZsBox* boxes,uint32_t n,uint32_t* offsets,uint32_t* scratch,uint32_t* ids,uint32_t capacity,uint32_t* required);
// marks initially zero; restored on return. out has n entries. Grid immutable.
int zs_cells_query_sparse(ZsGrid g,const ZsBox* boxes,uint32_t n,const uint32_t* offsets,const uint32_t* ids,ZsBox camera,uint8_t* marks,uint32_t* out);
// Standard quad winding only; caller must verify original topology.
int zs_quad_indices(uint32_t quads,uint16_t* out,uint32_t capacity);
#ifdef __cplusplus
}
#endif
