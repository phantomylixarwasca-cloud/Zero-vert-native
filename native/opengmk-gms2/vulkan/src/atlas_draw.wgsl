// Exact texel rendering, no scaling, blending or color-space conversion.
struct Region { origin: vec2<u32>, size: vec2<u32> }
@group(0) @binding(0) var atlas: texture_2d<f32>;
@group(0) @binding(1) var<uniform> region: Region;

@vertex
fn vs(@builtin(vertex_index) index: u32) -> @builtin(position) vec4<f32> {
    let p = array<vec2<f32>,3>(vec2(-1.0,-1.0),vec2(3.0,-1.0),vec2(-1.0,3.0));
    return vec4(p[index],0.0,1.0);
}
@fragment
fn fs(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let local = vec2<u32>(pos.xy);
    return textureLoad(atlas,vec2<i32>(region.origin+local),0);
}
