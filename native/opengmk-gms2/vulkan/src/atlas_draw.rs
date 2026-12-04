//! Diagnostic exact atlas-region draw. This is not the GameMaker scene renderer.
use zero_gms2_format::resources::Rect;
pub struct AtlasDraw{
    pipeline:wgpu::RenderPipeline,
    layout:wgpu::BindGroupLayout,
}
impl AtlasDraw{
    pub fn new(device:&wgpu::Device)->Self{
        let shader=device.create_shader_module(wgpu::ShaderModuleDescriptor{
            label:Some("ZERO atlas draw"),source:wgpu::ShaderSource::Wgsl(include_str!("atlas_draw.wgsl").into())});
        let layout=device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor{
            label:Some("ZERO atlas bindings"),entries:&[
                wgpu::BindGroupLayoutEntry{binding:0,visibility:wgpu::ShaderStages::FRAGMENT,
                    ty:wgpu::BindingType::Texture{sample_type:wgpu::TextureSampleType::Float{filterable:false},view_dimension:wgpu::TextureViewDimension::D2,multisampled:false},count:None},
                wgpu::BindGroupLayoutEntry{binding:1,visibility:wgpu::ShaderStages::FRAGMENT,
                    ty:wgpu::BindingType::Buffer{ty:wgpu::BufferBindingType::Uniform,has_dynamic_offset:false,min_binding_size:wgpu::BufferSize::new(16)},count:None}
            ]});
        let pl=device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor{
            label:Some("ZERO atlas layout"),bind_group_layouts:&[Some(&layout)],immediate_size:0});
        let pipeline=device.create_render_pipeline(&wgpu::RenderPipelineDescriptor{
            label:Some("ZERO atlas exact pipeline"),layout:Some(&pl),
            vertex:wgpu::VertexState{module:&shader,entry_point:Some("vs"),compilation_options:Default::default(),buffers:&[]},
            primitive:wgpu::PrimitiveState{cull_mode:None,..Default::default()},
            depth_stencil:None,multisample:Default::default(),
            fragment:Some(wgpu::FragmentState{module:&shader,entry_point:Some("fs"),compilation_options:Default::default(),
                targets:&[Some(wgpu::ColorTargetState{format:wgpu::TextureFormat::Rgba8Unorm,blend:None,write_mask:wgpu::ColorWrites::ALL})]}),
            multiview_mask:None,cache:None});
        Self{pipeline,layout}
    }
    pub fn draw(&self,device:&wgpu::Device,queue:&wgpu::Queue,atlas:&wgpu::Texture,r:Rect)->Result<wgpu::Texture,String>{
        let (x,y,w,h)=(u32::from(r.x),u32::from(r.y),u32::from(r.width),u32::from(r.height));
        if w==0||h==0||x+w>atlas.width()||y+h>atlas.height(){return Err("invalid atlas region".into());}
        let uniform=device.create_buffer(&wgpu::BufferDescriptor{label:Some("ZERO atlas coordinates"),
            size:16,usage:wgpu::BufferUsages::UNIFORM|wgpu::BufferUsages::COPY_DST,mapped_at_creation:false});
        let raw:Vec<u8>=[x,y,w,h].iter().flat_map(|v|v.to_le_bytes()).collect();
        queue.write_buffer(&uniform,0,&raw);
        let input=atlas.create_view(&Default::default());
        let bind=device.create_bind_group(&wgpu::BindGroupDescriptor{label:Some("ZERO atlas input"),layout:&self.layout,entries:&[
            wgpu::BindGroupEntry{binding:0,resource:wgpu::BindingResource::TextureView(&input)},
            wgpu::BindGroupEntry{binding:1,resource:uniform.as_entire_binding()}
        ]});
        let output=device.create_texture(&wgpu::TextureDescriptor{label:Some("ZERO exact sprite target"),
            size:wgpu::Extent3d{width:w,height:h,depth_or_array_layers:1},mip_level_count:1,sample_count:1,
            dimension:wgpu::TextureDimension::D2,format:wgpu::TextureFormat::Rgba8Unorm,
            usage:wgpu::TextureUsages::RENDER_ATTACHMENT|wgpu::TextureUsages::COPY_SRC|wgpu::TextureUsages::TEXTURE_BINDING,view_formats:&[]});
        let view=output.create_view(&Default::default());
        let mut encoder=device.create_command_encoder(&wgpu::CommandEncoderDescriptor{label:Some("ZERO sprite encoder")});
        {
            let mut pass=encoder.begin_render_pass(&wgpu::RenderPassDescriptor{
                label:Some("ZERO sprite draw"),color_attachments:&[Some(wgpu::RenderPassColorAttachment{
                    view:&view,depth_slice:None,resolve_target:None,ops:wgpu::Operations{load:wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),store:wgpu::StoreOp::Store}
                })],depth_stencil_attachment:None,timestamp_writes:None,occlusion_query_set:None,multiview_mask:None});
            pass.set_pipeline(&self.pipeline);pass.set_bind_group(0,&bind,&[]);pass.draw(0..3,0..1);
        }
        queue.submit([encoder.finish()]);
        Ok(output)
    }
}
pub fn read_rgba(device:&wgpu::Device,queue:&wgpu::Queue,texture:&wgpu::Texture)->Result<Vec<u8>,String>{
    let w=texture.width();let h=texture.height();
    let row=w*4;let padded=row.div_ceil(256)*256;
    let buffer=device.create_buffer(&wgpu::BufferDescriptor{label:Some("ZERO sprite readback"),
        size:u64::from(padded)*u64::from(h),usage:wgpu::BufferUsages::COPY_DST|wgpu::BufferUsages::MAP_READ,mapped_at_creation:false});
    let mut enc=device.create_command_encoder(&wgpu::CommandEncoderDescriptor{label:None});
    enc.copy_texture_to_buffer(texture.as_image_copy(),wgpu::TexelCopyBufferInfo{buffer:&buffer,
        layout:wgpu::TexelCopyBufferLayout{offset:0,bytes_per_row:Some(padded),rows_per_image:Some(h)}},
        wgpu::Extent3d{width:w,height:h,depth_or_array_layers:1});
    queue.submit([enc.finish()]);
    let slice=buffer.slice(..);let(tx,rx)=std::sync::mpsc::channel();
    slice.map_async(wgpu::MapMode::Read,move|r|{let _=tx.send(r);});
    device.poll(wgpu::PollType::Wait{submission_index:None,timeout:Some(std::time::Duration::from_secs(60))}).map_err(|e|format!("{e:?}"))?;
    rx.recv_timeout(std::time::Duration::from_secs(60)).map_err(|e|e.to_string())?.map_err(|e|e.to_string())?;
    let view=slice.get_mapped_range().map_err(|e|format!("{e:?}"))?;
    let mut out=Vec::with_capacity(row as usize*h as usize);
    for y in 0..h as usize{let start=y*padded as usize;out.extend_from_slice(&view[start..start+row as usize]);}
    drop(view);buffer.unmap();Ok(out)
}
