@group(0) @binding(0) var scene: texture_2d<f32>;
struct Out { @builtin(position) pos: vec4<f32>, @location(0) uv: vec2<f32> }
@vertex fn vs(@builtin(vertex_index) i:u32)->Out{
    let p=array<vec2<f32>,3>(vec2(-1.,-1.),vec2(3.,-1.),vec2(-1.,3.));
    var o:Out;o.pos=vec4(p[i],0.,1.);o.uv=vec2((p[i].x+1.)*0.5,(1.-p[i].y)*0.5);return o;
}
@fragment fn fs(o:Out)->@location(0) vec4<f32>{
    let size=vec2<i32>(textureDimensions(scene));
    let coord=clamp(vec2<i32>(o.uv*vec2<f32>(size)),vec2(0),size-vec2(1));
    let c=textureLoad(scene,coord,0);return vec4(c.rgb*c.a,1.);
}
