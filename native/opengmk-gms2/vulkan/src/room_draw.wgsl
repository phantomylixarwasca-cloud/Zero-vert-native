@group(0) @binding(0) var atlas: texture_2d<f32>;
struct Out {
    @builtin(position) position: vec4<f32>,
    @location(0) texel: vec2<f32>,
    @location(1) @interpolate(flat) tint: vec4<f32>,
    @location(2) @interpolate(flat) bounds: vec4<f32>,
}
@vertex
fn vs(@location(0) pos:vec2<f32>, @location(1) texel:vec2<f32>,
      @location(2) tint:vec4<f32>, @location(3) bounds:vec4<f32>)->Out{
    var out:Out;
    out.position=vec4(pos,0.,1.);out.texel=texel;out.tint=tint;out.bounds=bounds;
    return out;
}
@fragment
fn fs(in:Out)->@location(0) vec4<f32>{
    let p=clamp(vec2<i32>(floor(in.texel)),vec2<i32>(in.bounds.xy),vec2<i32>(in.bounds.zw)-vec2(1));
    return textureLoad(atlas,p,0)*in.tint;
}
