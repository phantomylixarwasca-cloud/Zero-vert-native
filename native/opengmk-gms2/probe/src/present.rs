//! Direct Android Vulkan swapchain presentation, not Java bitmap display.
use std::{ffi::c_void,ptr::NonNull};
use raw_window_handle::{AndroidNdkWindowHandle,AndroidDisplayHandle,RawWindowHandle,RawDisplayHandle};
#[link(name="android")]
extern "C" {
    fn ANativeWindow_fromSurface(env:*mut jni::sys::JNIEnv,surface:jni::sys::jobject)->*mut c_void;
    fn ANativeWindow_release(window:*mut c_void);
}
pub struct Window(NonNull<c_void>);
impl Window{
    pub fn acquire(env:&jni::JNIEnv,surface:&jni::objects::JObject)->Result<Self,String>{
        let p=unsafe{ANativeWindow_fromSurface(env.get_raw(),surface.as_raw())};
        NonNull::new(p).map(Self).ok_or_else(||"ANativeWindow unavailable".into())
    }
    pub fn surface(&self,instance:&wgpu::Instance)->Result<wgpu::Surface<'_>,String>{
        let target=wgpu::SurfaceTargetUnsafe::RawHandle{
            raw_display_handle:Some(RawDisplayHandle::Android(AndroidDisplayHandle::new())),
            raw_window_handle:RawWindowHandle::AndroidNdk(AndroidNdkWindowHandle::new(self.0)),
        };
        // The native window reference is held until after the surface is dropped.
        unsafe{instance.create_surface_unsafe(target)}.map_err(|e|e.to_string())
    }
}
impl Drop for Window{fn drop(&mut self){unsafe{ANativeWindow_release(self.0.as_ptr())}}}
pub fn show(surface:&wgpu::Surface,adapter:&wgpu::Adapter,device:&wgpu::Device,queue:&wgpu::Queue,source:&wgpu::Texture,width:u32,height:u32)->Result<String,String>{
    if width==0||height==0{return Err("Invalid surface dimensions".into());}
    let caps=surface.get_capabilities(adapter);
    let format=caps.formats.iter().copied().find(|f|!f.is_srgb()).or_else(||caps.formats.first().copied()).ok_or("Surface has no formats")?;
    let config=wgpu::SurfaceConfiguration{
        usage:wgpu::TextureUsages::RENDER_ATTACHMENT,format,color_space:wgpu::SurfaceColorSpace::Auto,width,height,
        desired_maximum_frame_latency:2,present_mode:wgpu::PresentMode::Fifo,
        alpha_mode:caps.alpha_modes.first().copied().unwrap_or(wgpu::CompositeAlphaMode::Auto),view_formats:vec![],
    };
    surface.configure(device,&config);
    let shader=device.create_shader_module(wgpu::ShaderModuleDescriptor{label:Some("ZERO surface presentation"),source:wgpu::ShaderSource::Wgsl(include_str!("present.wgsl").into())});
    let layout=device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor{label:None,entries:&[
        wgpu::BindGroupLayoutEntry{binding:0,visibility:wgpu::ShaderStages::FRAGMENT,ty:wgpu::BindingType::Texture{sample_type:wgpu::TextureSampleType::Float{filterable:false},view_dimension:wgpu::TextureViewDimension::D2,multisampled:false},count:None}]});
    let pl=device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor{label:None,bind_group_layouts:&[Some(&layout)],immediate_size:0});
    let pipeline=device.create_render_pipeline(&wgpu::RenderPipelineDescriptor{label:Some("ZERO surface pipeline"),layout:Some(&pl),
        vertex:wgpu::VertexState{module:&shader,entry_point:Some("vs"),compilation_options:Default::default(),buffers:&[]},
        primitive:wgpu::PrimitiveState{cull_mode:None,..Default::default()},depth_stencil:None,multisample:Default::default(),
        fragment:Some(wgpu::FragmentState{module:&shader,entry_point:Some("fs"),compilation_options:Default::default(),targets:&[Some(wgpu::ColorTargetState{format,blend:None,write_mask:wgpu::ColorWrites::ALL})]}),
        multiview_mask:None,cache:None});
    let view=source.create_view(&Default::default());
    let bg=device.create_bind_group(&wgpu::BindGroupDescriptor{label:None,layout:&layout,entries:&[wgpu::BindGroupEntry{binding:0,resource:wgpu::BindingResource::TextureView(&view)}]});
    let size=width.min(height)as f32;
    let start=std::time::Instant::now();let mut count=0u32;let mut skipped=0u32;
    for _ in 0..150{
        let frame=match surface.get_current_texture(){
            wgpu::CurrentSurfaceTexture::Success(t)|wgpu::CurrentSurfaceTexture::Suboptimal(t)=>t,
            wgpu::CurrentSurfaceTexture::Timeout|wgpu::CurrentSurfaceTexture::Occluded=>{skipped+=1;continue;},
            wgpu::CurrentSurfaceTexture::Outdated|wgpu::CurrentSurfaceTexture::Lost=>return Err("Android surface changed; retry while visible".into()),
            _=>return Err("Surface acquisition validation failed".into())
        };
        let target=frame.texture.create_view(&Default::default());
        let mut enc=device.create_command_encoder(&wgpu::CommandEncoderDescriptor{label:None});
        {
            let mut pass=enc.begin_render_pass(&wgpu::RenderPassDescriptor{label:Some("ZERO present frame"),
                color_attachments:&[Some(wgpu::RenderPassColorAttachment{view:&target,depth_slice:None,resolve_target:None,
                    ops:wgpu::Operations{load:wgpu::LoadOp::Clear(wgpu::Color::BLACK),store:wgpu::StoreOp::Store}})],
                depth_stencil_attachment:None,timestamp_writes:None,occlusion_query_set:None,multiview_mask:None});
            pass.set_viewport((width as f32-size)*0.5,(height as f32-size)*0.5,size,size,0.,1.);
            pass.set_pipeline(&pipeline);pass.set_bind_group(0,&bg,&[]);pass.draw(0..3,0..1);
        }
        queue.submit([enc.finish()]);queue.present(frame);count+=1;
        if count==120{break;}
    }
    device.poll(wgpu::PollType::Wait{submission_index:None,timeout:Some(std::time::Duration::from_secs(10))}).map_err(|e|format!("{e:?}"))?;
    if count==0{return Err("No frames submitted to Vulkan surface".into());}
    let elapsed=start.elapsed().as_secs_f64();
    Ok(format!("Surface: {}x{} {:?}\nPresent mode: FIFO\nPresent calls: {} | skipped: {}\nPresent loop: {:.2} s ({:.1} calls/s; static scene, not game FPS)",width,height,format,count,skipped,elapsed,count as f64/elapsed.max(0.001)))
}
