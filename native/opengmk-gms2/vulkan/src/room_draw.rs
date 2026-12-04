//! Static diagnostic viewport: original trimmed sprite quads, nearest texels,
//! ABGR instance tint and straight-alpha blending. Static layer visibility and depth;
//! static tile layers included; not dynamic offsets, lighting, game logic or gameplay.
use zero_gms2_format::{Form,objects,rooms,sprites,resources,tiles,room_geometry::{self,Quad,Vertex}};
use crate::{texture_cache::ZeroTextureCache,scene_batch::SceneBatch,atlas_draw};
use std::{io::{Read,Seek},path::Path};
pub struct RoomDraw{pipeline:wgpu::RenderPipeline,layout:wgpu::BindGroupLayout}
impl RoomDraw{
    pub fn new(device:&wgpu::Device)->Self{
        let shader=device.create_shader_module(wgpu::ShaderModuleDescriptor{label:Some("ZERO static viewport"),source:wgpu::ShaderSource::Wgsl(include_str!("room_draw.wgsl").into())});
        let layout=device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor{label:None,entries:&[wgpu::BindGroupLayoutEntry{binding:0,visibility:wgpu::ShaderStages::FRAGMENT,ty:wgpu::BindingType::Texture{sample_type:wgpu::TextureSampleType::Float{filterable:false},view_dimension:wgpu::TextureViewDimension::D2,multisampled:false},count:None}]});
        let pl=device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor{label:None,bind_group_layouts:&[Some(&layout)],immediate_size:0});
        let attrs=[
            wgpu::VertexAttribute{format:wgpu::VertexFormat::Float32x2,offset:0,shader_location:0},
            wgpu::VertexAttribute{format:wgpu::VertexFormat::Float32x2,offset:8,shader_location:1},
            wgpu::VertexAttribute{format:wgpu::VertexFormat::Float32x4,offset:16,shader_location:2},
            wgpu::VertexAttribute{format:wgpu::VertexFormat::Float32x4,offset:32,shader_location:3}];
        let pipeline=device.create_render_pipeline(&wgpu::RenderPipelineDescriptor{label:Some("ZERO static room quads"),layout:Some(&pl),
            vertex:wgpu::VertexState{module:&shader,entry_point:Some("vs"),compilation_options:Default::default(),buffers:&[Some(wgpu::VertexBufferLayout{array_stride:48,step_mode:wgpu::VertexStepMode::Vertex,attributes:&attrs})]},
            primitive:wgpu::PrimitiveState{cull_mode:None,..Default::default()},depth_stencil:None,multisample:Default::default(),
            fragment:Some(wgpu::FragmentState{module:&shader,entry_point:Some("fs"),compilation_options:Default::default(),targets:&[Some(wgpu::ColorTargetState{format:wgpu::TextureFormat::Rgba8Unorm,blend:Some(wgpu::BlendState::ALPHA_BLENDING),write_mask:wgpu::ColorWrites::ALL})]}),multiview_mask:None,cache:None});
        Self{pipeline,layout}
    }
    pub fn draw(&self,device:&wgpu::Device,queue:&wgpu::Queue,atlas:&wgpu::Texture,target:&wgpu::Texture,quads:&[&Quad],origin:[f32;2],clear:bool)->Result<(),String>{
        if quads.is_empty()||quads.len()>65536{return Err("invalid room batch".into())}
        let mut bytes=Vec::with_capacity(quads.len()*6*48);
        for q in quads{
            let b=[q.vertices.iter().map(|v|v.texel[0]).fold(f32::INFINITY,f32::min),
                q.vertices.iter().map(|v|v.texel[1]).fold(f32::INFINITY,f32::min),
                q.vertices.iter().map(|v|v.texel[0]).fold(f32::NEG_INFINITY,f32::max),
                q.vertices.iter().map(|v|v.texel[1]).fold(f32::NEG_INFINITY,f32::max)];
            if q.vertices.iter().any(|v|v.texel.iter().any(|n|!n.is_finite())){return Err("nonfinite room texel".into())}
            if !b.iter().all(|n|n.is_finite())||b[0]<0.||b[1]<0.||b[2]>atlas.width() as f32||b[3]>atlas.height() as f32||b[2]<=b[0]||b[3]<=b[1]{return Err("invalid room atlas bounds".into())}
            let tint=q.color.to_le_bytes().map(|c|f32::from(c)/255.);
            for j in [0,1,3,3,1,2]{
                let v=q.vertices[j];
                let x=(v.xy[0]-origin[0])/target.width() as f32*2.-1.;
                let y=1.-(v.xy[1]-origin[1])/target.height() as f32*2.;
                if !x.is_finite()||!y.is_finite(){return Err("invalid viewport position".into())}
                for f in [x,y,v.texel[0],v.texel[1],tint[0],tint[1],tint[2],tint[3],b[0],b[1],b[2],b[3]]{bytes.extend(f.to_le_bytes());}
            }
        }
        let buffer=device.create_buffer(&wgpu::BufferDescriptor{label:None,size:bytes.len() as u64,usage:wgpu::BufferUsages::VERTEX|wgpu::BufferUsages::COPY_DST,mapped_at_creation:false});
        queue.write_buffer(&buffer,0,&bytes);
        let av=atlas.create_view(&Default::default());let tv=target.create_view(&Default::default());
        let bg=device.create_bind_group(&wgpu::BindGroupDescriptor{label:None,layout:&self.layout,entries:&[wgpu::BindGroupEntry{binding:0,resource:wgpu::BindingResource::TextureView(&av)}]});
        let mut enc=device.create_command_encoder(&wgpu::CommandEncoderDescriptor{label:None});
        {
            let mut pass=enc.begin_render_pass(&wgpu::RenderPassDescriptor{label:Some("ZERO room viewport pass"),color_attachments:&[Some(wgpu::RenderPassColorAttachment{view:&tv,depth_slice:None,resolve_target:None,ops:wgpu::Operations{load:if clear{wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT)}else{wgpu::LoadOp::Load},store:wgpu::StoreOp::Store}})],depth_stencil_attachment:None,timestamp_writes:None,occlusion_query_set:None,multiview_mask:None});
            pass.set_pipeline(&self.pipeline);pass.set_bind_group(0,&bg,&[]);pass.set_vertex_buffer(0,buffer.slice(..));pass.draw(0..(quads.len()*6) as u32,0..1);
        }
        queue.submit([enc.finish()]);Ok(())
    }
}
fn synthetic_quad(x:f32,y:f32,w:f32,h:f32,tex:f32,color:u32)->Quad{
    Quad{id:1,page:0,color,depth:0,vertices:[
        Vertex{xy:[x,y],texel:[tex,0.]},Vertex{xy:[x+w,y],texel:[tex+1.,0.]},
        Vertex{xy:[x+w,y+h],texel:[tex+1.,1.]},Vertex{xy:[x,y+h],texel:[tex,1.]}]}
}
fn synthetic(draw:&RoomDraw,device:&wgpu::Device,queue:&wgpu::Queue){
    let extent=wgpu::Extent3d{width:2,height:1,depth_or_array_layers:1};
    let tex=device.create_texture(&wgpu::TextureDescriptor{label:None,size:extent,mip_level_count:1,sample_count:1,dimension:wgpu::TextureDimension::D2,format:wgpu::TextureFormat::Rgba8Unorm,usage:wgpu::TextureUsages::TEXTURE_BINDING|wgpu::TextureUsages::COPY_DST,view_formats:&[]});
    queue.write_texture(tex.as_image_copy(),&[0,0,255,255,255,0,0,128],wgpu::TexelCopyBufferLayout{offset:0,bytes_per_row:Some(8),rows_per_image:Some(1)},extent);
    let target=SceneBatch::target(device,4,4).unwrap();
    let a=synthetic_quad(0.,0.,4.,4.,0.,u32::MAX);
    let b=synthetic_quad(1.,1.,2.,2.,1.,u32::MAX);
    draw.draw(device,queue,&tex,&target,&[&a,&b],[0.,0.],true).unwrap();
    let rgba=atlas_draw::read_rgba(device,queue,&target).unwrap();
    for y in 0..4{for x in 0..4{
        let p=&rgba[(y*4+x)*4..(y*4+x+1)*4];
        let expected=if (1..3).contains(&x)&&(1..3).contains(&y){[128,0,127,255]}else{[0,0,255,255]};
        assert!(p.iter().zip(expected).all(|(&a,b)|a.abs_diff(b)<=1),"alpha composition mismatch: {p:?}");
    }}
    println!("Vulkan static quad alpha fixture: 16/16 pixels matched (one LSB tolerance)");
}
fn intersects(q:&Quad,origin:[f32;2],size:f32)->bool{
    let min_x=q.vertices.iter().map(|v|v.xy[0]).fold(f32::INFINITY,f32::min);
    let max_x=q.vertices.iter().map(|v|v.xy[0]).fold(f32::NEG_INFINITY,f32::max);
    let min_y=q.vertices.iter().map(|v|v.xy[1]).fold(f32::INFINITY,f32::min);
    let max_y=q.vertices.iter().map(|v|v.xy[1]).fold(f32::NEG_INFINITY,f32::max);
    max_x>origin[0]&&max_y>origin[1]&&min_x<origin[0]+size&&min_y<origin[1]+size
}
pub fn render_viewport(device:&wgpu::Device,queue:&wgpu::Queue,path:&Path,form:&Form,r:&mut(impl Read+Seek),budget:u64)->Result<(wgpu::Texture,String),String>{
    let draw=RoomDraw::new(device);
    let atlas=resources::atlas(form,r).map_err(|e|e.to_string())?;let sprites=sprites::read(form,r,&atlas).map_err(|e|e.to_string())?;
    let objects=objects::read(form,r).map_err(|e|e.to_string())?.records;let rooms=rooms::read(form,r).map_err(|e|e.to_string())?;
    let layers=zero_gms2_format::room_layers::read(form,r).map_err(|e|e.to_string())?;
    let sets=tiles::read_sets(form,r,&atlas).map_err(|e|e.to_string())?;
    if layers.rooms.len()!=rooms.len(){return Err("Room layer count mismatch".into())}
    // Deterministic 512x512 viewport at 1:1, sampling the first 16 placement
    // positions per room. Select a populated candidate with <=16 page runs.
    // This bounds repeated decompression on the software Vulkan test runner.
    let mut best:Option<(usize,[f32;2],Vec<Quad>,usize,usize)>=None;
    for (room_index,room) in rooms.iter().enumerate(){
        let p=room_geometry::plan(room,&objects,&sprites,&atlas).map_err(|e|e.to_string())?;
        let mut origins=vec![[0.,0.]];
        origins.extend(p.quads.iter().take(16).map(|q|[q.vertices[0].xy[0].floor()-256.,q.vertices[0].xy[1].floor()-256.]));
        let mut pending=std::collections::BTreeMap::new();
        for q in p.quads{if pending.insert(q.id,q).is_some(){return Err("duplicate sprite quad".into())}}
        let mut indices:Vec<_>=(0..layers.rooms[room_index].len()).collect();
        indices.sort_by_key(|&i|std::cmp::Reverse(layers.rooms[room_index][i].depth));
        let mut mixed=Vec::<(Quad,bool)>::new();
        for i in indices{
            let l=&layers.rooms[room_index][i];
            if l.kind==2{
                for id in &l.instance_ids{
                    let Some(mut q)=pending.remove(id) else{continue};
                    if !l.visible{continue}
                    q.depth=l.depth;
                    for v in &mut q.vertices{v.xy[0]+=l.offset[0];v.xy[1]+=l.offset[1];}
                    mixed.push((q,false));
                }
            }else if l.visible{
                let Some((start,end))=l.tile_data else{continue};
                let g=tiles::read_grid(r,start,end,sets.len()).map_err(|e|e.to_string())?;
                for (n,w) in g.words.into_iter().enumerate(){
                    if w==0||w==u32::MAX{continue}
                    let set=&sets[g.tileset.ok_or("nonempty tile without tileset")?];
                    let a=atlas.get(set.atlas.ok_or("tileset atlas missing")?).ok_or("tileset atlas index")?;
                    let q=tiles::quad(set,a,w,(n%g.width as usize)as u32,(n/g.width as usize)as u32,l.offset).ok_or("unsupported visible tile")?;
                    let vertices=std::array::from_fn(|j|Vertex{xy:q.xy[j],texel:q.uv[j].map(|v|v as f32)});
                    mixed.push((Quad{id:0,page:q.page,color:u32::MAX,depth:l.depth,vertices},true));
                }
            }
        }
        if !pending.is_empty(){return Err("sprite missing layer".into())}
        if mixed.is_empty(){continue}
        if let Some((q,_))=mixed.iter().find(|(_,tile)|*tile){origins.push([q.vertices[0].xy[0].floor()-256.,q.vertices[0].xy[1].floor()-256.]);}
        for origin in origins{
            let mut count=0;let mut tile_count=0;let mut runs=0;let mut last=None;
            for (q,tile) in mixed.iter().filter(|(q,_)|intersects(q,origin,512.)){
                count+=1;tile_count+=usize::from(*tile);if last!=Some(q.page){runs+=1;last=Some(q.page);}
            }
            // Require both terrain and sprites in the selected diagnostic view.
            if tile_count>0&&count>tile_count&&runs<=16&&best.as_ref().is_none_or(|b|count>b.2.len()){
                let selected=mixed.iter().filter(|(q,_)|intersects(q,origin,512.)).map(|(q,_)|Quad{id:q.id,page:q.page,color:q.color,depth:q.depth,vertices:q.vertices}).collect();
                best=Some((room_index,origin,selected,runs,tile_count));
            }
        }
    }
    let (room,origin,quads,runs,tile_count)=best.ok_or("No static viewport candidate")?;
    if quads.len()<2{return Err("Too few room sprites".into())}
    let target=SceneBatch::target(device,512,512)?;
    let mut cache=ZeroTextureCache::open(path,budget).map_err(|e|e.to_string())?;
    let mut first=true;let mut batches=0;
    for group in quads.chunk_by(|a,b|a.page==b.page){
        let tex=cache.get(device,queue,group[0].page as usize).map_err(|e|e.to_string())?;
        let refs:Vec<_>=group.iter().collect();
        draw.draw(device,queue,tex,&target,&refs,origin,first)?;
        first=false;batches+=1;
        // Bound in-flight texture lifetimes during CI; not a runtime FPS test.
        device.poll(wgpu::PollType::Wait{submission_index:None,timeout:Some(std::time::Duration::from_secs(60))}).map_err(|e|format!("{e:?}"))?;
    }
    if runs!=batches{return Err("Room batch count mismatch".into())}
    let rgba=atlas_draw::read_rgba(device,queue,&target)?;
    let nonzero=rgba.chunks_exact(4).filter(|p|p[3]!=0).count();
    if nonzero==0{return Err("Static viewport has no visible pixels".into())}
    let report=format!("Vulkan original static room viewport: room_index={} quads={} batches={} nontransparent_pixels={} size=512x512 native_scale=1 layer_visibility=1 layer_depth=1 tiles={} sprites={}",room,quads.len(),batches,nonzero,tile_count,quads.len()-tile_count);
    Ok((target,report))
}

#[allow(dead_code)]
pub fn smoke(device:&wgpu::Device,queue:&wgpu::Queue,path:&Path,form:&Form,r:&mut(impl Read+Seek),budget:u64){
    let draw=RoomDraw::new(device);synthetic(&draw,device,queue);
    let (_,report)=render_viewport(device,queue,path,form,r,budget).unwrap();
    println!("{report} software_CI_permitted");
}
