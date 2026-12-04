//! Diagnostic multi-sprite batching. Retains original texels and draw order.
use zero_gms2_format::resources::Rect;
#[derive(Clone,Copy,Debug)]
pub struct Sprite {pub source:Rect,pub x:u32,pub y:u32}
pub struct SceneBatch{pipeline:wgpu::RenderPipeline,layout:wgpu::BindGroupLayout}
impl SceneBatch{
    pub fn new(device:&wgpu::Device)->Self{
        let shader=device.create_shader_module(wgpu::ShaderModuleDescriptor{label:Some("ZERO batched sprites"),
            source:wgpu::ShaderSource::Wgsl(include_str!("scene_batch.wgsl").into())});
        let layout=device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor{label:Some("ZERO scene atlas"),
            entries:&[wgpu::BindGroupLayoutEntry{binding:0,visibility:wgpu::ShaderStages::FRAGMENT,
                ty:wgpu::BindingType::Texture{sample_type:wgpu::TextureSampleType::Float{filterable:false},view_dimension:wgpu::TextureViewDimension::D2,multisampled:false},count:None}]});
        let pl=device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor{label:None,bind_group_layouts:&[Some(&layout)],immediate_size:0});
        let attrs=[wgpu::VertexAttribute{format:wgpu::VertexFormat::Uint32x4,offset:0,shader_location:0},
            wgpu::VertexAttribute{format:wgpu::VertexFormat::Uint32x4,offset:16,shader_location:1}];
        let pipeline=device.create_render_pipeline(&wgpu::RenderPipelineDescriptor{label:Some("ZERO batched scene"),layout:Some(&pl),
            vertex:wgpu::VertexState{module:&shader,entry_point:Some("vs"),compilation_options:Default::default(),
                buffers:&[Some(wgpu::VertexBufferLayout{array_stride:32,step_mode:wgpu::VertexStepMode::Instance,attributes:&attrs})]},
            primitive:wgpu::PrimitiveState{cull_mode:None,..Default::default()},depth_stencil:None,multisample:Default::default(),
            fragment:Some(wgpu::FragmentState{module:&shader,entry_point:Some("fs"),compilation_options:Default::default(),
                targets:&[Some(wgpu::ColorTargetState{format:wgpu::TextureFormat::Rgba8Unorm,blend:None,write_mask:wgpu::ColorWrites::ALL})]}),
            multiview_mask:None,cache:None});
        Self{pipeline,layout}
    }
    pub fn target(device:&wgpu::Device,width:u32,height:u32)->Result<wgpu::Texture,String>{
        let limit=device.limits().max_texture_dimension_2d;
        if width==0||height==0||width>limit||height>limit{return Err("scene target size invalid".into());}
        Ok(device.create_texture(&wgpu::TextureDescriptor{label:Some("ZERO scene target"),
            size:wgpu::Extent3d{width,height,depth_or_array_layers:1},mip_level_count:1,sample_count:1,
            dimension:wgpu::TextureDimension::D2,format:wgpu::TextureFormat::Rgba8Unorm,
            usage:wgpu::TextureUsages::RENDER_ATTACHMENT|wgpu::TextureUsages::COPY_SRC|wgpu::TextureUsages::TEXTURE_BINDING,view_formats:&[]}))
    }
    pub fn draw(&self,device:&wgpu::Device,queue:&wgpu::Queue,atlas:&wgpu::Texture,target:&wgpu::Texture,sprites:&[Sprite],clear:bool)->Result<(),String>{
        if sprites.is_empty()||sprites.len()>65536{return Err("invalid sprite batch size".into());}
        let mut bytes=Vec::with_capacity(sprites.len()*32);
        for s in sprites{
            let r=s.source;let w=u32::from(r.width);let h=u32::from(r.height);
            if w==0||h==0||u32::from(r.x)+w>atlas.width()||u32::from(r.y)+h>atlas.height()||
                s.x.checked_add(w).is_none_or(|x|x>target.width())||s.y.checked_add(h).is_none_or(|y|y>target.height()){
                return Err("sprite source or destination outside bounds".into());
            }
            for n in [u32::from(r.x),u32::from(r.y),w,h,s.x,s.y,target.width(),target.height()]{bytes.extend(n.to_le_bytes());}
        }
        let buffer=device.create_buffer(&wgpu::BufferDescriptor{label:Some("ZERO sprite instances"),size:bytes.len()as u64,
            usage:wgpu::BufferUsages::VERTEX|wgpu::BufferUsages::COPY_DST,mapped_at_creation:false});
        queue.write_buffer(&buffer,0,&bytes);
        let av=atlas.create_view(&Default::default());
        let tv=target.create_view(&Default::default());
        let bg=device.create_bind_group(&wgpu::BindGroupDescriptor{label:None,layout:&self.layout,
            entries:&[wgpu::BindGroupEntry{binding:0,resource:wgpu::BindingResource::TextureView(&av)}]});
        let mut enc=device.create_command_encoder(&wgpu::CommandEncoderDescriptor{label:None});
        {
            let mut pass=enc.begin_render_pass(&wgpu::RenderPassDescriptor{label:Some("ZERO instanced scene"),
                color_attachments:&[Some(wgpu::RenderPassColorAttachment{view:&tv,depth_slice:None,resolve_target:None,
                    ops:wgpu::Operations{load:if clear{wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT)}else{wgpu::LoadOp::Load},store:wgpu::StoreOp::Store}})],
                depth_stencil_attachment:None,timestamp_writes:None,occlusion_query_set:None,multiview_mask:None});
            pass.set_pipeline(&self.pipeline);pass.set_bind_group(0,&bg,&[]);pass.set_vertex_buffer(0,buffer.slice(..));
            pass.draw(0..6,0..sprites.len() as u32);
        }
        queue.submit([enc.finish()]);
        Ok(())
    }
}
