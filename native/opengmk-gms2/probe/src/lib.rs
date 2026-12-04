//! Physical Android Vulkan diagnostic. No game logic, Windows emulation or libyoyo.
#[path="../../vulkan/src/texture_cache.rs"]mod texture_cache;
#[path="../../vulkan/src/atlas_draw.rs"]mod atlas_draw;
#[path="../../vulkan/src/scene_batch.rs"]mod scene_batch;
#[path="../../vulkan/src/room_draw.rs"]mod room_draw;
mod present;
use jni::{JNIEnv,objects::{JClass,JString,JObject},sys::jintArray};
use std::{fs::File,io::BufReader,path::Path, sync::Mutex};
use zero_gms2_format::{Form,textures,resources};
static REPORT:Mutex<String>=Mutex::new(String::new());
fn block_on<F:std::future::Future>(f:F)->F::Output{
    let mut f=std::pin::pin!(f);let w=std::task::Waker::noop();let mut cx=std::task::Context::from_waker(w);
    loop{match f.as_mut().poll(&mut cx){std::task::Poll::Ready(x)=>return x,std::task::Poll::Pending=>std::thread::yield_now()}}
}
fn render(path:&Path,window:Option<(&present::Window,u32,u32)>,room_mode:bool)->Result<Vec<i32>,String>{
    let mut file=BufReader::new(File::open(path).map_err(|e|e.to_string())?);
    let form=Form::read(&mut file).map_err(|e|e.to_string())?;
    if form.bytecode!=17{return Err("Expected GameMaker bytecode 17".into());}
    let pages=textures::pages(&form,&mut file).map_err(|e|e.to_string())?;
    let atlas=resources::atlas(&form,&mut file).map_err(|e|e.to_string())?;
    let mut desc=wgpu::InstanceDescriptor::new_without_display_handle();desc.backends=wgpu::Backends::VULKAN;
    let instance=wgpu::Instance::new(desc);
    let surface=window.as_ref().map(|(w,_,_)|w.surface(&instance)).transpose()?;
    let adapter=block_on(instance.request_adapter(&wgpu::RequestAdapterOptions{
        power_preference:wgpu::PowerPreference::HighPerformance,force_fallback_adapter:false,compatible_surface:surface.as_ref(),..Default::default()
    })).map_err(|e|format!("Vulkan adapter: {e}"))?;
    let info=adapter.get_info();
    if info.backend!=wgpu::Backend::Vulkan || matches!(info.device_type,wgpu::DeviceType::Cpu|wgpu::DeviceType::VirtualGpu){
        return Err(format!("Physical Vulkan GPU required, got {:?} {:?}",info.backend,info.device_type));
    }
    let (device,queue)=block_on(adapter.request_device(&wgpu::DeviceDescriptor{
        label:Some("ZERO Android Vulkan diagnostic"),required_features:wgpu::Features::empty(),
        required_limits:wgpu::Limits::downlevel_defaults().using_resolution(adapter.limits()),..Default::default()
    })).map_err(|e|e.to_string())?;
    let budget=128*1024*1024u64;
    if room_mode{
        let begin=std::time::Instant::now();
        let (target,details)=room_draw::render_viewport(&device,&queue,path,&form,&mut file,budget)?;
        let actual=atlas_draw::read_rgba(&device,&queue,&target)?;
        let mut report=format!("Backend: {:?}\nGPU: {} ({:?})\n{}\nRender duration: {:.2} s (not FPS)\nStatic terrain and placed sprites; no game logic, dynamic layers or lighting.",info.backend,info.name,info.device_type,details,begin.elapsed().as_secs_f64());
        if let (Some(s),Some((_,w,h)))=(surface.as_ref(),window){
            report.push('\n');report.push_str(&present::show(s,&adapter,&device,&queue,&target,w,h)?);
        }
        *REPORT.lock().map_err(|e|e.to_string())?=report;
        // Alpha blending into a transparent target produces premultiplied RGB.
        // For the bitmap preview composite on opaque black, matching the surface.
        return Ok(actual.chunks_exact(4).map(|p|u32::from_be_bytes([255,p[0],p[1],p[2]]) as i32).collect());
    }
    let mut cache=texture_cache::ZeroTextureCache::open(path,budget).map_err(|e|e.to_string())?;
    let mut groups=std::collections::BTreeMap::<usize,Vec<_>>::new();
    for item in &atlas{
        if let Some(id)=item.texture_page{
            let r=item.source;
            if (2..=128).contains(&r.width)&&(2..=128).contains(&r.height){
                let g=groups.entry(id as usize).or_default();if g.len()<8{g.push(r);}
            }
        }
    }
    let groups:Vec<_>=groups.into_iter().filter(|(_,v)|v.len()==8).take(2).collect();
    if groups.len()!=2{return Err("Need two atlas pages with diagnostic regions".into());}
    let batch=scene_batch::SceneBatch::new(&device);
    let target=scene_batch::SceneBatch::target(&device,512,512)?;
    let mut expected=vec![0u8;512*512*4];let mut count=0usize;
    let begin=std::time::Instant::now();
    for (idx,(id,regions)) in groups.iter().enumerate(){
        let p=pages.iter().find(|p|p.id==*id).ok_or("page missing")?;
        let rgba=textures::decode_page(&mut file,p).map_err(|e|e.to_string())?;
        let mut sprites=Vec::new();
        for &r in regions{
            let x=(count%4)as u32*128;let y=(count/4)as u32*128;
            sprites.push(scene_batch::Sprite{source:r,x,y});
            for dy in 0..u32::from(r.height){
                let src=(((u32::from(r.y)+dy)*p.width+u32::from(r.x))*4)as usize;
                let dst=(((y+dy)*512+x)*4)as usize;let n=usize::from(r.width)*4;
                expected[dst..dst+n].copy_from_slice(&rgba[src..src+n]);
            }
            count+=1;
        }
        drop(rgba);
        let texture=cache.get(&device,&queue,*id).map_err(|e|e.to_string())?;
        batch.draw(&device,&queue,texture,&target,&sprites,idx==0)?;
    }
    let actual=atlas_draw::read_rgba(&device,&queue,&target)?;
    if actual!=expected{return Err("GPU pixel comparison mismatch".into());}
    if !actual.iter().any(|&b|b!=0){return Err("Empty diagnostic scene".into());}
    let mut report=format!("Backend: {:?}\nGPU: {} ({:?})\nDriver: {} {}\nAtlas: {} pages, {} regions\nSprites: {} | Draw calls: {}\nPixel verification: exact RGBA\nCache resident: {} MiB / 128 MiB\nDiagnostic duration: {:.2} s (not FPS)\nNo game logic tested.",
        info.backend,info.name,info.device_type,info.driver,info.driver_info,pages.len(),atlas.len(),count,groups.len(),cache.resident_bytes()/1048576,begin.elapsed().as_secs_f64());
    if let (Some(s),Some((_,w,h)))=(surface.as_ref(),window){
        report.push('\n');report.push_str(&present::show(s,&adapter,&device,&queue,&target,w,h)?);
    }else{report.push_str("\nNo surface presentation tested.");}
    *REPORT.lock().map_err(|e|e.to_string())?=report;
    Ok(actual.chunks_exact(4).map(|p|u32::from_be_bytes([p[3],p[0],p[1],p[2]])as i32).collect())
}
#[no_mangle]
pub extern "system" fn Java_com_zero_vulkan_probe_MainActivity_nativeRender(mut env:JNIEnv,_:JClass,path:JString)->jintArray{
    let result=std::panic::catch_unwind(std::panic::AssertUnwindSafe(||->Result<Vec<i32>,String>{
        let path:String=env.get_string(&path).map_err(|e|e.to_string())?.into();
        render(Path::new(&path),None,false)
    })).unwrap_or_else(|_|Err("Rust diagnostic panic; inspect logcat".into()));
    match result{
        Ok(pixels)=>match env.new_int_array(pixels.len()as i32).and_then(|a|{env.set_int_array_region(&a,0,&pixels)?;Ok(a)}){
            Ok(a)=>a.into_raw(),Err(e)=>{let _=env.throw_new("java/lang/RuntimeException",e.to_string());std::ptr::null_mut()}
        },
        Err(e)=>{let _=env.throw_new("java/lang/RuntimeException",e);std::ptr::null_mut()}
    }
}
#[no_mangle]
pub extern "system" fn Java_com_zero_vulkan_probe_MainActivity_nativeRoom(mut env:JNIEnv,_:JClass,path:JString)->jintArray{
    let result=std::panic::catch_unwind(std::panic::AssertUnwindSafe(||->Result<Vec<i32>,String>{
        let path:String=env.get_string(&path).map_err(|e|e.to_string())?.into();
        render(Path::new(&path),None,true)
    })).unwrap_or_else(|_|Err("Rust diagnostic panic; inspect logcat".into()));
    match result{
        Ok(pixels)=>match env.new_int_array(pixels.len()as i32).and_then(|a|{env.set_int_array_region(&a,0,&pixels)?;Ok(a)}){
            Ok(a)=>a.into_raw(),Err(e)=>{let _=env.throw_new("java/lang/RuntimeException",e.to_string());std::ptr::null_mut()}
        },
        Err(e)=>{let _=env.throw_new("java/lang/RuntimeException",e);std::ptr::null_mut()}
    }
}
#[no_mangle]
pub extern "system" fn Java_com_zero_vulkan_probe_MainActivity_nativeReport(env:JNIEnv,_:JClass)->jni::sys::jstring{
    match REPORT.lock().ok().and_then(|s|env.new_string(&*s).ok()){Some(s)=>s.into_raw(),None=>std::ptr::null_mut()}
}

#[no_mangle]
pub extern "system" fn Java_com_zero_vulkan_probe_MainActivity_nativePresent(mut env:JNIEnv,_:JClass,path:JString,surface:JObject,width:i32,height:i32)->jni::sys::jstring{
    let result=std::panic::catch_unwind(std::panic::AssertUnwindSafe(||->Result<String,String>{
        if width<=0||height<=0{return Err("Surface not ready".into());}
        let path:String=env.get_string(&path).map_err(|e|e.to_string())?.into();
        let window=present::Window::acquire(&env,&surface)?;
        render(Path::new(&path),Some((&window,width as u32,height as u32)),true)?;
        REPORT.lock().map(|s|s.clone()).map_err(|e|e.to_string())
    })).unwrap_or_else(|_|Err("Rust presentation panic; inspect logcat".into()));
    match result{
        Ok(report)=>match env.new_string(report){Ok(s)=>s.into_raw(),Err(_)=>std::ptr::null_mut()},
        Err(e)=>{let _=env.throw_new("java/lang/RuntimeException",e);std::ptr::null_mut()}
    }
}
