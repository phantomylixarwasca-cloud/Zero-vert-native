// Native-size instanced atlas quads; diagnostic overwrite composition.
@group(0) @binding(0) var atlas: texture_2d<f32>;
struct Out {
    @builtin(position) position: vec4<f32>,
    @location(0) @interpolate(flat) delta: vec2<i32>,
}
@vertex
fn vs(@builtin(vertex_index) v:u32,@location(0) src:vec4<u32>,@location(1) dst:vec4<u32>)->Out{
    let corners=array<vec2<f32>,6>(vec2(0.,0.),vec2(1.,0.),vec2(0.,1.),vec2(0.,1.),vec2(1.,0.),vec2(1.,1.));
    let p=vec2<f32>(dst.xy)+corners[v]*vec2<f32>(src.zw);
    let ndc=p/vec2<f32>(dst.zw)*2.-vec2(1.,1.);
    var out:Out;
    out.position=vec4(ndc.x,-ndc.y,0.,1.);
    out.delta=vec2<i32>(src.xy)-vec2<i32>(dst.xy);
    return out;
}
@fragment
fn fs(in:Out)->@location(0) vec4<f32>{
    return textureLoad(atlas,vec2<i32>(in.position.xy)+in.delta,0);
}
