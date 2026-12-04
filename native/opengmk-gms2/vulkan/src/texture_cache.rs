//! Original-resolution modern texture cache. No GML execution or scene rendering.
use std::{collections::BTreeMap,fs::File,io::{self,BufReader},path::Path};
use zero_gms2_format::{Form,textures::{self,Page}};
fn invalid(s:&str)->io::Error{io::Error::new(io::ErrorKind::InvalidData,s)}
struct Resident {texture:wgpu::Texture,bytes:u64,last_use:u64}
pub struct ZeroTextureCache{
    file:BufReader<File>,pages:BTreeMap<usize,Page>,resident:BTreeMap<usize,Resident>,
    budget:u64,used:u64,clock:u64,
}
impl ZeroTextureCache{
    pub fn open(path:&Path,budget:u64)->io::Result<Self>{
        if budget==0{return Err(invalid("texture budget must be positive"));}
        let mut file=BufReader::new(File::open(path)?);
        let form=Form::read(&mut file)?;
        let pages=textures::pages(&form,&mut file)?.into_iter().map(|p|(p.id,p)).collect();
        Ok(Self{file,pages,resident:BTreeMap::new(),budget,used:0,clock:0})
    }
    pub fn resident_bytes(&self)->u64{self.used}
    pub fn resident_count(&self)->usize{self.resident.len()}
    pub fn page_ids(&self)->Vec<usize>{self.pages.keys().copied().collect()}
    pub fn get(&mut self,device:&wgpu::Device,queue:&wgpu::Queue,id:usize)->io::Result<&wgpu::Texture>{
        self.clock=self.clock.checked_add(1).ok_or_else(||invalid("texture cache clock overflow"))?;
        if self.resident.contains_key(&id){
            let p=self.resident.get_mut(&id).unwrap();p.last_use=self.clock;
            return Ok(&p.texture);
        }
        let p=self.pages.get(&id).ok_or_else(||invalid("unknown texture page"))?.clone();
        let bytes=u64::from(p.width)*u64::from(p.height)*4;
        if bytes>self.budget{return Err(invalid("page exceeds cache budget; no downscaling"));}
        let max=device.limits().max_texture_dimension_2d;
        if p.width>max||p.height>max{return Err(invalid("page exceeds Vulkan device dimension limit"));}
        let rgba=textures::decode_page(&mut self.file,&p)?;
        if rgba.len() as u64!=bytes{return Err(invalid("unexpected RGBA size"));}
        while self.used>self.budget-bytes{
            let victim=self.resident.iter().min_by_key(|(_,v)|v.last_use).map(|(id,_)|*id).ok_or_else(||invalid("cache accounting inconsistent"))?;
            self.used-=self.resident.remove(&victim).unwrap().bytes;
        }
        let size=wgpu::Extent3d{width:p.width,height:p.height,depth_or_array_layers:1};
        let texture=device.create_texture(&wgpu::TextureDescriptor{
            label:Some("ZERO original texture page"),size,mip_level_count:1,sample_count:1,
            dimension:wgpu::TextureDimension::D2,format:wgpu::TextureFormat::Rgba8Unorm,
            usage:wgpu::TextureUsages::TEXTURE_BINDING|wgpu::TextureUsages::COPY_DST|wgpu::TextureUsages::COPY_SRC,view_formats:&[],
        });
        queue.write_texture(texture.as_image_copy(),&rgba,wgpu::TexelCopyBufferLayout{
            offset:0,bytes_per_row:Some(p.width*4),rows_per_image:Some(p.height)},size);
        self.used+=bytes;
        self.resident.insert(id,Resident{texture,bytes,last_use:self.clock});
        Ok(&self.resident.get(&id).unwrap().texture)
    }
}
