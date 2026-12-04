mod room_draw;
mod texture_cache;
mod atlas_draw;
mod scene_batch;
use std::{fs::File,io::BufReader,path::Path};
use zero_gms2_format::{Form,textures};
use texture_cache::ZeroTextureCache;
fn block_on<F:std::future::Future>(f:F)->F::Output{
    let mut f=std::pin::pin!(f);let w=std::task::Waker::noop();let mut cx=std::task::Context::from_waker(w);
    loop{match f.as_mut().poll(&mut cx){std::task::Poll::Ready(x)=>return x,std::task::Poll::Pending=>std::thread::yield_now()}}
}
fn main(){
    let arg=std::env::args().nth(1).expect("path to locally available data.win");
    let path=Path::new(&arg);
    let mut file=BufReader::new(File::open(path).unwrap());
    let form=Form::read(&mut file).unwrap();
    let pages=textures::pages(&form,&mut file).unwrap();
    assert!(pages.len()>=2);
    let mut desc=wgpu::InstanceDescriptor::new_without_display_handle();
    desc.backends=wgpu::Backends::VULKAN;
    let instance=wgpu::Instance::new(desc);
    let adapter=block_on(instance.request_adapter(&wgpu::RequestAdapterOptions{
        power_preference:wgpu::PowerPreference::HighPerformance,force_fallback_adapter:false,compatible_surface:None,..Default::default()
    })).expect("Vulkan adapter required");
    let info=adapter.get_info();
    assert_eq!(info.backend,wgpu::Backend::Vulkan);
    println!("Vulkan adapter={} device_type={:?}",info.name,info.device_type);
    let (device,queue)=block_on(adapter.request_device(&wgpu::DeviceDescriptor{
        label:Some("ZERO Vulkan smoke"),required_features:wgpu::Features::empty(),
        required_limits:wgpu::Limits::downlevel_defaults().using_resolution(adapter.limits()),..Default::default()
    })).unwrap();
    let budget=pages.iter().map(|p|u64::from(p.width)*u64::from(p.height)*4).max().unwrap();
    let mut cache=ZeroTextureCache::open(path,budget).unwrap();
    assert_eq!(cache.page_ids().len(),pages.len());
    let atlas=zero_gms2_format::resources::atlas(&form,&mut file).unwrap();
    let drawer=atlas_draw::AtlasDraw::new(&device);
    let mut drawn=0usize;
    let mut drawn_bytes=0usize;
    let mut checked=0u64;
    // Verify every row of two original pages, not just a synthetic texture.
    for p in pages.iter().take(2){
        let expected=textures::decode_page(&mut file,p).unwrap();
        let t=cache.get(&device,&queue,p.id).unwrap();
        let row=p.width*4;let padded=row.div_ceil(256)*256;
        let buffer=device.create_buffer(&wgpu::BufferDescriptor{
            label:Some("ZERO readback"),size:u64::from(padded)*u64::from(p.height),
            usage:wgpu::BufferUsages::COPY_DST|wgpu::BufferUsages::MAP_READ,mapped_at_creation:false,
        });
        let mut enc=device.create_command_encoder(&wgpu::CommandEncoderDescriptor{label:None});
        enc.copy_texture_to_buffer(t.as_image_copy(),wgpu::TexelCopyBufferInfo{
            buffer:&buffer,layout:wgpu::TexelCopyBufferLayout{offset:0,bytes_per_row:Some(padded),rows_per_image:Some(p.height)}
        },wgpu::Extent3d{width:p.width,height:p.height,depth_or_array_layers:1});
        queue.submit([enc.finish()]);
        let slice=buffer.slice(..);let(tx,rx)=std::sync::mpsc::channel();
        slice.map_async(wgpu::MapMode::Read,move|x|{let _=tx.send(x);});
        device.poll(wgpu::PollType::Wait{submission_index:None,timeout:Some(std::time::Duration::from_secs(60))}).unwrap();
        rx.recv_timeout(std::time::Duration::from_secs(60)).unwrap().unwrap();
        let view=slice.get_mapped_range().unwrap();
        for y in 0..p.height as usize{
            assert_eq!(&view[y*padded as usize..y*padded as usize+row as usize],&expected[y*row as usize..(y+1)*row as usize],"page {} row {}",p.id,y);
        }
        drop(view);buffer.unmap();
        // Draw actual atlas entries from this page with a render pass, not a texture copy.
        for item in atlas.iter().filter(|a|a.texture_page==Some(p.id as u16)&&a.source.width>=2&&a.source.height>=2).take(4){
            let r=item.source;
            let rendered=drawer.draw(&device,&queue,t,r).unwrap();
            let actual=atlas_draw::read_rgba(&device,&queue,&rendered).unwrap();
            let mut crop=Vec::new();
            for y in u32::from(r.y)..u32::from(r.y)+u32::from(r.height){
                let start=((y*p.width+u32::from(r.x))*4) as usize;
                crop.extend_from_slice(&expected[start..start+usize::from(r.width)*4]);
            }
            assert_eq!(actual,crop,"atlas item address {}",item.address);
            drawn+=1;drawn_bytes+=actual.len();
            println!("atlas render page={} item={} {}x{} exact RGBA",p.id,item.address,r.width,r.height);
        }
        checked+=expected.len()as u64;
        assert!(cache.resident_bytes()<=budget);
        println!("page {} {}x{} exact RGBA readback; cache_bytes={} residents={}",p.id,p.width,p.height,cache.resident_bytes(),cache.resident_count());
    }
    // Compose two batches from distinct original pages, one draw call per page.
    let mut groups=std::collections::BTreeMap::<usize,Vec<_>>::new();
    for item in &atlas{
        if let Some(id)=item.texture_page{
            let r=item.source;
            if (2..=128).contains(&r.width)&&(2..=128).contains(&r.height){
                let g=groups.entry(id as usize).or_default();
                if g.len()<8{g.push(r);}
            }
        }
    }
    let groups:Vec<_>=groups.into_iter().filter(|(_,v)|v.len()==8).take(2).collect();
    assert_eq!(groups.len(),2,"need two atlas pages with small original sprites");
    let batch=scene_batch::SceneBatch::new(&device);
    let target=scene_batch::SceneBatch::target(&device,512,512).unwrap();
    let mut expected_scene=vec![0u8;512*512*4];
    let mut sprite_count=0usize;
    for (idx,(id,regions)) in groups.iter().enumerate(){
        let p=pages.iter().find(|p|p.id==*id).unwrap();
        let rgba=textures::decode_page(&mut file,p).unwrap();
        let mut sprites=Vec::new();
        for &r in regions{
            let x=(sprite_count%4)as u32*128;let y=(sprite_count/4)as u32*128;
            sprites.push(scene_batch::Sprite{source:r,x,y});
            for dy in 0..u32::from(r.height){
                let src=(((u32::from(r.y)+dy)*p.width+u32::from(r.x))*4)as usize;
                let dst=(((y+dy)*512+x)*4)as usize;
                let n=usize::from(r.width)*4;
                expected_scene[dst..dst+n].copy_from_slice(&rgba[src..src+n]);
            }
            sprite_count+=1;
        }
        let texture=cache.get(&device,&queue,*id).unwrap();
        batch.draw(&device,&queue,texture,&target,&sprites,idx==0).unwrap();
        println!("scene batch page={} sprites={} draw_calls=1",id,sprites.len());
    }
    let actual=atlas_draw::read_rgba(&device,&queue,&target).unwrap();
    assert!(expected_scene.iter().any(|&b|b!=0),"empty reference scene");
    assert_eq!(actual,expected_scene,"batched scene RGBA mismatch");
    println!("Vulkan scene exact RGBA: sprites={} batches={} pixels={}",sprite_count,groups.len(),512*512);
    assert!(drawn>=1,"no atlas regions rendered");
    println!("Vulkan atlas draw: {} regions, {} exact RGBA bytes",drawn,drawn_bytes);
    println!("Vulkan exact readback: {} bytes; budget={}",checked,budget);
    room_draw::smoke(&device,&queue,path,&form,&mut file,budget);
}
