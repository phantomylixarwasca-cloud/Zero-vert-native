//! Private fixture: project admitted room placements and object metadata into a
//! temporary little-endian test stream. No generated game assets are published.
use std::{env,fs::File,io::{self,BufReader,BufWriter,Write}};
use zero_gms2_format::{Form,rooms,objects};
fn words(w:&mut impl Write,values:&[u32])->io::Result<()>{
    for v in values{w.write_all(&v.to_le_bytes())?;}Ok(())
}
fn main()->io::Result<()>{
    let mut args=env::args_os().skip(1);
    let input=args.next().ok_or_else(||io::Error::new(io::ErrorKind::InvalidInput,"missing input"))?;
    let output=args.next().ok_or_else(||io::Error::new(io::ErrorKind::InvalidInput,"missing output"))?;
    let mut r=BufReader::new(File::open(input)?);
    let form=Form::read(&mut r)?;
    let objects=objects::read(&form,&mut r)?.records;
    let rooms=rooms::read(&form,&mut r)?;
    let first=rooms::startup_index(&form,&mut r,rooms.len())?;
    println!("Private startup room: index={first} resources={} placements={}",rooms.len(),rooms[first].instances.len());
    let mut out=BufWriter::new(File::options().write(true).create_new(true).open(output)?);
    words(&mut out,&[0x5a524d31,objects.len() as u32,rooms.len() as u32])?;
    for o in &objects{words(&mut out,&[o.sprite.map_or(u32::MAX,|i|i as u32),o.depth as u32,u32::from(o.visible)])?;}
    let mut total=0usize;let mut rejected=0usize;
    for room in &rooms{
        let status=rooms::admissions(room);
        let admitted=status.iter().filter(|&&s|s==rooms::Admission::Ready).count();
        words(&mut out,&[admitted as u32])?;
        rejected+=room.instances.len()-admitted;total+=admitted;
        for (i,s) in room.instances.iter().zip(status){
            if s!=rooms::Admission::Ready{continue;}
            let object=i.object.ok_or_else(||io::Error::new(io::ErrorKind::InvalidData,"admitted missing object"))?;
            words(&mut out,&[i.id,object as u32,i.x as u32,i.y as u32,i.scale_x.to_bits(),i.scale_y.to_bits(),i.rotation.to_bits(),i.image_speed.to_bits(),i.image_index as u32,i.color])?;
        }
    }
    out.flush()?;
    println!("Private room fixture: rooms={} objects={} admitted={} quarantined={}",rooms.len(),objects.len(),total,rejected);
    Ok(())
}
