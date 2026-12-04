//! Static placed-sprite geometry, before Create events and room-layer ordering.
//! Pixel-space atlas coordinates retain original resolution and trimming.
//! No renderer, camera, tile layers, custom Draw or lighting simulation.
use crate::{Form,invalid,resources::{self,AtlasItem},rooms::{self,Room,Instance,Admission},sprites::{self,Sprite},objects::{self,Object}};
use std::io::{self,Read,Seek};
#[derive(Clone,Copy,Debug,PartialEq)]
pub struct Vertex{pub xy:[f32;2],pub texel:[f32;2]}
#[derive(Debug)]
pub struct Quad{pub id:u32,pub page:u16,pub color:u32,pub depth:i32,pub vertices:[Vertex;4]}
pub fn quad(i:&Instance,s:&Sprite,a:&AtlasItem,depth:i32)->Option<Quad>{
    let page=a.texture_page?;
    if a.source.width==0||a.source.height==0||a.target.width==0||a.target.height==0{return None}
    if u32::from(a.target.x)+u32::from(a.target.width)>u32::from(a.bounding_width)||
       u32::from(a.target.y)+u32::from(a.target.height)>u32::from(a.bounding_height){return None}
    // Sprite-space target rectangle is distinct from stored atlas dimensions.
    // Transform about the original sprite origin, with positive GML rotation
    // counterclockwise in screen coordinates (positive y points downward).
    let angle=f64::from(i.rotation).to_radians();
    let (sin,cos)=angle.sin_cos();
    let mut vertices=[Vertex{xy:[0.0;2],texel:[0.0;2]};4];
    for (v,(u,w)) in vertices.iter_mut().zip([(0.0,0.0),(1.0,0.0),(1.0,1.0),(0.0,1.0)]){
        let x=(f64::from(a.target.x)+u*f64::from(a.target.width)-f64::from(s.origin_x))*f64::from(i.scale_x);
        let y=(f64::from(a.target.y)+w*f64::from(a.target.height)-f64::from(s.origin_y))*f64::from(i.scale_y);
        v.xy=[(f64::from(i.x)+x*cos+y*sin) as f32,(f64::from(i.y)-x*sin+y*cos) as f32];
        v.texel=[(f64::from(a.source.x)+u*f64::from(a.source.width)) as f32,(f64::from(a.source.y)+w*f64::from(a.source.height)) as f32];
        if !v.xy.iter().all(|x|x.is_finite()){return None}
    }
    Some(Quad{id:i.id,page,color:i.color,depth,vertices})
}
#[derive(Default,Debug)]
pub struct Plan{pub quads:Vec<Quad>,pub eligible:usize,pub rejected:usize}
pub fn plan(room:&Room,objects:&[Object],sprites:&[Sprite],atlas:&[AtlasItem])->io::Result<Plan>{
    let mut p=Plan::default();
    for (i,status) in room.instances.iter().zip(rooms::admissions(room)){
        if status!=Admission::Ready{continue}
        let obj=i.object.ok_or_else(||invalid("missing admitted object"))?;
        let o=objects.get(obj).ok_or_else(||invalid("object index"))?;
        if !o.visible{continue}
        let Some(sid)=o.sprite else{continue};
        if o.events.get(&(8,0)).is_some_and(|v|!v.is_empty())||objects::inherited(objects,obj,(8,0)).is_some(){continue}
        let s=sprites.get(sid).ok_or_else(||invalid("sprite index"))?;
        p.eligible+=1;
        let q=if s.kind==0{
            usize::try_from(i.image_index).ok().and_then(|n|s.frames.get(n)).and_then(|f|*f)
                .and_then(|n|atlas.get(n)).and_then(|a|quad(i,s,a,o.depth))
        }else{None};
        if let Some(q)=q{p.quads.push(q)}else{p.rejected+=1}
    }
    // Preserve serialized placement order. Object depth is retained, not used
    // as a substitute for unparsed GMS2 room-layer depth and ordering.
    Ok(p)
}
#[derive(Default,Debug)]
pub struct Audit{pub rooms:usize,pub rooms_with_quads:usize,pub eligible:usize,pub quads:usize,pub rejected:usize,pub largest:usize,pub consecutive_page_runs:usize,pub degenerate:usize}
pub fn audit(form:&Form,r:&mut(impl Read+Seek))->io::Result<Audit>{
    let atlas=resources::atlas(form,r)?;let sprites=sprites::read(form,r,&atlas)?;
    let objects=objects::read(form,r)?.records;let rooms=rooms::read(form,r)?;
    let mut a=Audit{rooms:rooms.len(),..Default::default()};
    for room in &rooms{
        let p=plan(room,&objects,&sprites,&atlas)?;
        a.eligible+=p.eligible;a.rejected+=p.rejected;a.quads+=p.quads.len();
        a.rooms_with_quads+=usize::from(!p.quads.is_empty());a.largest=a.largest.max(p.quads.len());
        let mut page=None;
        for q in &p.quads{
            if page!=Some(q.page){a.consecutive_page_runs+=1;page=Some(q.page);}
            let [x0,y0]=q.vertices[0].xy;let [x1,y1]=q.vertices[1].xy;let [x3,y3]=q.vertices[3].xy;
            let cross=(f64::from(x1)-f64::from(x0))*(f64::from(y3)-f64::from(y0))-(f64::from(y1)-f64::from(y0))*(f64::from(x3)-f64::from(x0));
            if cross==0.0{a.degenerate+=1}
        }
    }
    if a.quads+a.rejected!=a.eligible{return Err(invalid("quad accounting mismatch"))}
    Ok(a)
}

// Layer-aware diagnostic composition. The original stored layer order breaks
// equal-depth ties; within an instance layer retain its serialized ID order.
// Dynamic depth changes, visibility changes and layer offsets are not modeled.
#[derive(Default,Debug)]
pub struct LayerPlan{pub quads:Vec<Quad>,pub input:usize,pub hidden:usize,pub nonzero_offset:usize}
pub fn order_layers(p:Plan,layers:&[crate::room_layers::Layer])->io::Result<LayerPlan>{
    let mut pending=std::collections::BTreeMap::new();
    let mut result=LayerPlan{input:p.quads.len(),..Default::default()};
    for q in p.quads{if pending.insert(q.id,q).is_some(){return Err(invalid("duplicate quad ID"))}}
    let mut indices:Vec<usize>=(0..layers.len()).collect();
    indices.sort_by_key(|&n|std::cmp::Reverse(layers[n].depth));
    for n in indices{
        let l=&layers[n];
        if l.kind!=2{continue}
        for id in &l.instance_ids{
            let Some(mut q)=pending.remove(id) else{continue};
            if !l.visible{result.hidden+=1;continue}
            if l.offset!=[0.,0.]{result.nonzero_offset+=1;}
            q.depth=l.depth;
            result.quads.push(q);
        }
    }
    if !pending.is_empty()||result.quads.len()+result.hidden!=result.input{return Err(invalid("quad missing layer assignment"))}
    Ok(result)
}
#[derive(Default,Debug)]
pub struct LayerAudit{pub rooms:usize,pub input:usize,pub visible:usize,pub hidden:usize,pub visible_nonzero_offset:usize,pub batches:usize}
pub fn audit_layers(form:&Form,r:&mut(impl Read+Seek))->io::Result<LayerAudit>{
    let atlas=resources::atlas(form,r)?;let sprites=sprites::read(form,r,&atlas)?;
    let objects=objects::read(form,r)?.records;let rooms=rooms::read(form,r)?;
    let layers=crate::room_layers::read(form,r)?;
    if layers.rooms.len()!=rooms.len(){return Err(invalid("room layer count mismatch"))}
    let mut a=LayerAudit{rooms:rooms.len(),..Default::default()};
    for (room,layers) in rooms.iter().zip(&layers.rooms){
        let p=order_layers(plan(room,&objects,&sprites,&atlas)?,layers)?;
        a.input+=p.input;a.visible+=p.quads.len();a.hidden+=p.hidden;a.visible_nonzero_offset+=p.nonzero_offset;
        if p.quads.windows(2).any(|w|w[0].depth<w[1].depth){return Err(invalid("layer draw depth order"))}
        let mut last=None;for q in p.quads{if last!=Some(q.page){a.batches+=1;last=Some(q.page);}}
    }
    Ok(a)
}

#[cfg(test)]mod tests{
    use super::*;use crate::resources::Rect;
    fn fixture()->(Instance,Sprite,AtlasItem){
        (Instance{id:100001,object:Some(0),x:100,y:200,creation_code:None,precreate_code:None,scale_x:1.0,scale_y:1.0,image_speed:1.0,image_index:0,color:0xffabcdef,rotation:0.0},
        Sprite{width:32,height:40,origin_x:8,origin_y:12,kind:0,special_version:None,playback:None,frames:vec![Some(0)]},
        AtlasItem{address:0,source:Rect{x:40,y:60,width:8,height:10},target:Rect{x:4,y:6,width:16,height:20},bounding_width:32,bounding_height:40,texture_page:Some(2)})
    }
    #[test]fn trimmed_scaled_atlas(){let (i,s,a)=fixture();let q=quad(&i,&s,&a,3).unwrap();assert_eq!(q.vertices[0],Vertex{xy:[96.,194.],texel:[40.,60.]});assert_eq!(q.vertices[2],Vertex{xy:[112.,214.],texel:[48.,70.]});assert_eq!((q.id,q.page,q.color,q.depth),(100001,2,0xffabcdef,3));}
    #[test]fn rotated(){let (mut i,s,a)=fixture();i.rotation=90.;let q=quad(&i,&s,&a,0).unwrap();assert_eq!(q.vertices[0].xy,[94.,204.]);assert_eq!(q.vertices[2].xy,[114.,188.]);}
    #[test]fn mirrored(){let (mut i,s,a)=fixture();i.scale_x=-2.;let q=quad(&i,&s,&a,0).unwrap();assert_eq!(q.vertices[0].xy,[108.,194.]);assert_eq!(q.vertices[2].xy,[76.,214.]);}
    #[test]fn rejects_bad_extent(){let (i,s,mut a)=fixture();a.target.width=100;assert!(quad(&i,&s,&a,0).is_none());}
    #[test]fn layer_depth_visibility_and_order(){
        use crate::room_layers::Layer;
        let (i,s,a)=fixture();
        let mut quads=Vec::new();
        for id in [1,2,3,4]{let mut q=quad(&i,&s,&a,99).unwrap();q.id=id;quads.push(q);}
        let layer=|id,depth,visible,ids|Layer{id,kind:2,depth,visible,offset:[0.,0.],instance_ids:ids,tile_data:None};
        let layers=[layer(1,-10,true,vec![1]),layer(2,20,true,vec![3,2]),layer(3,100,false,vec![4])];
        let p=order_layers(Plan{quads,eligible:4,rejected:0},&layers).unwrap();
        assert_eq!(p.hidden,1);assert_eq!(p.input,4);
        assert_eq!(p.quads.iter().map(|q|(q.id,q.depth)).collect::<Vec<_>>(),vec![(3,20),(2,20),(1,-10)]);
    }
    #[test]fn missing_layer_rejected(){let (i,s,a)=fixture();let q=quad(&i,&s,&a,0).unwrap();assert!(order_layers(Plan{quads:vec![q],eligible:1,rejected:0},&[]).is_err());}
    #[test]fn rejects_nonfinite(){let (mut i,s,a)=fixture();i.scale_x=f32::INFINITY;assert!(quad(&i,&s,&a,0).is_none());}
}
