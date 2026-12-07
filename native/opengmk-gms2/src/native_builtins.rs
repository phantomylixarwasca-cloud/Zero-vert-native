//! Exact-name, arity-checked native math bindings; never substitute a CODE entry.
use crate::{Form,invalid,u32le,bytecode::CodeEntry,symbols::{Resolution,Kind}};
use std::{collections::{BTreeMap,BTreeSet},io::{self,Read,Seek,SeekFrom}};
#[derive(Clone,Copy,Debug)]pub struct Builtin{pub c_name:&'static str,pub min:usize,pub max:usize}
impl Builtin{pub fn accepts(self,n:usize)->bool{n>=self.min&&n<=self.max}}
fn binding(name:&[u8])->Option<Builtin>{
    let (c_name,min,max)=match name{
        b"steam_initialised"=>("z_builtin_steam_initialised",0,0),
        b"gpu_pref_query" | b"gpu_pref_apply"=>("z_builtin_gpu_pref_default",0,0),
        b"string_format"=>("z_builtin_string_format",3,3),
        b"time_source_create"=>("z_builtin_time_source_create",4,7),
        b"time_source_start"=>("z_builtin_time_source_start",1,1),
        b"ds_map_create"=>("z_builtin_ds_map_create",0,0),
        b"ds_map_destroy"=>("z_builtin_ds_map_destroy",1,1),
        b"ds_map_exists"=>("z_builtin_ds_map_exists",2,2),
        b"ds_map_find_value"=>("z_builtin_ds_map_find_value",2,2),
        b"ds_map_set"=>("z_builtin_ds_map_set",3,3),
        b"ord"=>("z_builtin_ord",1,1),
        b"file_exists"=>("z_builtin_file_exists",1,1),
        b"file_text_open_append"=>("z_builtin_file_text_open_append",1,1),
        b"file_text_open_write"=>("z_builtin_file_text_open_write",1,1),
        b"file_text_close"=>("z_builtin_file_text_close",1,1),
        b"file_text_write_string"=>("z_builtin_file_text_write_string",2,2),
        b"file_text_writeln"=>("z_builtin_file_text_writeln",1,1),
        b"parameter_count"=>("z_builtin_parameter_count",0,0),
        b"parameter_string"=>("z_builtin_parameter_string",1,1),
        b"show_debug_message"=>("z_builtin_show_debug_message",1,1),
        b"date_current_datetime"=>("z_builtin_date_current_datetime",0,0),
        b"date_datetime_string"=>("z_builtin_date_datetime_string",1,1),
        b"display_get_gui_width"=>("z_builtin_gui_width",0,0),
        b"display_get_gui_height"=>("z_builtin_gui_height",0,0),
        b"abs"=>("z_builtin_abs",1,1),b"sign"=>("z_builtin_sign",1,1),
        b"sqr"=>("z_builtin_sqr",1,1),b"min"=>("z_builtin_min",1,64),
        b"max"=>("z_builtin_max",1,64),b"clamp"=>("z_builtin_clamp",3,3),
        b"lerp"=>("z_builtin_lerp",3,3),
        b"floor"=>("z_builtin_floor",1,1),b"ceil"=>("z_builtin_ceil",1,1),
        b"sqrt"=>("z_builtin_sqrt",1,1),b"sin"=>("z_builtin_sin",1,1),b"cos"=>("z_builtin_cos",1,1),
        b"dsin"=>("z_builtin_dsin",1,1),b"dcos"=>("z_builtin_dcos",1,1),
        b"degtorad"=>("z_builtin_degtorad",1,1),b"radtodeg"=>("z_builtin_radtodeg",1,1),
        b"point_distance"=>("z_builtin_point_distance",4,4),
        b"point_direction"=>("z_builtin_point_direction",4,4),
        b"lengthdir_x"=>("z_builtin_lengthdir_x",2,2),b"lengthdir_y"=>("z_builtin_lengthdir_y",2,2),
        b"array_length"|b"array_length_1d"=>("z_builtin_array_length",1,1),
        b"is_array"=>("z_builtin_is_array",1,1),
        b"array_create"=>("z_builtin_array_create",1,2),
        b"@@NewGMLArray@@"=>("z_builtin_new_array",0,64),
        b"array_get"=>("z_builtin_array_get",2,2),
        b"@@This@@"=>("z_builtin_this",0,0),
        b"variable_struct_exists"|b"struct_exists"=>("z_builtin_variable_struct_exists",2,2),
        b"variable_struct_get"|b"struct_get"=>("z_builtin_variable_struct_get",2,2),
        b"variable_struct_set"|b"struct_set"=>("z_builtin_variable_struct_set",3,3),
        b"variable_struct_remove"|b"struct_remove"=>("z_builtin_variable_struct_remove",2,2),
        b"is_struct"=>("z_builtin_is_struct",1,1),
        b"sprite_exists"=>("z_builtin_sprite_exists",1,1),
        b"sprite_get_name"=>("z_builtin_sprite_get_name",1,1),
        b"array_push"=>("z_builtin_array_push",2,64),
        b"array_pop"=>("z_builtin_array_pop",1,1),
        b"array_resize"=>("z_builtin_array_resize",2,2),
        b"array_delete"=>("z_builtin_array_delete",3,3),
        b"array_insert"=>("z_builtin_array_insert",3,64),
        b"instance_create_depth"=>("z_builtin_instance_create_depth",4,4),
        b"instance_activate_object"=>("z_builtin_instance_activate_object",1,1),
        b"instance_exists"=>("z_builtin_instance_exists",1,1),
        b"instance_number"=>("z_builtin_instance_number",1,1),
        b"instance_find"=>("z_builtin_instance_find",2,2),
        b"is_numeric"=>("z_builtin_is_numeric",1,1),
        b"string"=>("z_builtin_string",1,1),
        b"string_length"=>("z_builtin_string_length",1,1),
        b"variable_instance_exists"=>("z_builtin_variable_instance_exists",2,2),
        b"variable_global_exists"=>("z_builtin_variable_global_exists",1,1),
        b"is_undefined"=>("z_builtin_is_undefined",1,1),
        b"is_string"=>("z_builtin_is_string",1,1),
        b"is_bool"=>("z_builtin_is_bool",1,1),
        b"is_int32"=>("z_builtin_is_int32",1,1),
        b"is_int64"=>("z_builtin_is_int64",1,1),
        b"@@NewGMLObject@@"=>("z_builtin_new_object",0,64),
        b"@@NullObject@@"=>("z_builtin_null_object",0,0),
        b"method"=>("z_builtin_method",2,2),
        b"method_get_self"=>("z_builtin_method_get_self",1,1),
        b"method_get_index"=>("z_builtin_method_get_index",1,1),
        b"is_method"=>("z_builtin_is_method",1,1),
        _=>return None
    };Some(Builtin{c_name,min,max})
}
// Only public, predefined engine names may appear in diagnostic output.
// Unknown/private names remain aggregated, and no name guesses create bindings.
pub fn public_engine_names(form:&Form,r:&mut(impl Read+Seek),entries:&[CodeEntry],sym:&Resolution)->io::Result<BTreeMap<usize,&'static str>>{
    const KNOWN:&[&str]=&[
        "method","method_get_self","method_get_index","is_method","is_callable",
        "@@NewGMLObject@@","@@NewGMLArray@@","@@NullObject@@","@@GetInstance@@",
        "@@This@@","@@Other@@","@@Global@@","@@NewGMLObject@@","@@CopyStatic@@",
        "@@SetStatic@@","@@GetStatic@@","@@GetArgument@@","@@GetArgumentCount@@",
        "array_create","array_length","array_push","array_pop","array_get","array_set",
        "array_resize","array_copy","array_delete","array_insert","array_length_1d",
        "variable_global_exists","variable_global_get","variable_global_set",
        "variable_instance_exists","variable_instance_get","variable_instance_set",
        "variable_struct_exists","variable_struct_get","variable_struct_set",
        "struct_exists","struct_get","struct_set","struct_get_names","struct_names_count",
        "instance_create_layer","instance_create_depth","instance_exists","instance_destroy",
        "instance_find","instance_number","event_perform","event_inherited",
        "display_get_gui_width","display_get_gui_height","date_current_datetime","date_datetime_string","game_end",
        "keyboard_check_released","mouse_check_button_released","video_open","video_close","video_enable_loop","video_get_duration",
        "window_set_size","show_message","sprite_prefetch","parameter_count","parameter_string",
        "room_goto","room_restart","show_debug_message","string","string_length",
        "string_char_at","string_copy","string_pos","string_replace","string_format",
        "real","int64","bool","is_real","is_numeric","is_struct","is_array",
        "is_ptr","is_nan","is_infinity","is_instanceof","typeof","script_execute",
        "draw_sprite","draw_sprite_ext","draw_text","draw_set_color","draw_set_alpha",
        "sprite_get_width","sprite_get_height","keyboard_check","keyboard_check_pressed",
        "mouse_check_button","random","irandom","random_range","irandom_range","choose",
        "ds_map_create","ds_map_add","ds_map_find_value","ds_list_create","ds_list_add",
        "ds_list_find_value","ds_list_size","ds_exists","json_parse","json_stringify",
        "round","frac","power","exp","ln","log10","arctan2","angle_difference"
    ];
    let strg=form.chunk(b"STRG").ok_or_else(||invalid("STRG missing"))?;
    let end=strg.offset+u64::from(strg.len);
    let mut code_names:BTreeSet<_>=entries.iter().map(|e|e.name_address).collect();
    code_names.extend(crate::native_link::scripts(form,r,entries)?.into_keys());
    let mut out=BTreeMap::new();
    for s in &sym.symbols{
        if s.kind!=Kind::Function||code_names.contains(&s.name_address){continue}
        if s.name_address<strg.offset+4||s.name_address>=end{return Err(invalid("engine string pointer outside chunk"))}
        r.seek(SeekFrom::Start(s.name_address-4))?;
        let len=u64::from(u32le(r)?);
        if len>end-s.name_address-1{return Err(invalid("engine string length outside chunk"))}
        if len>64{continue}
        let mut name=vec![0;len as usize];r.read_exact(&mut name)?;
        if let Some(&known)=KNOWN.iter().find(|n|n.as_bytes()==name.as_slice()){out.insert(s.id,known);}
    }
    Ok(out)
}
// Match exact STRG record identity to a unique global declaration. Ambiguous
// names and strings without a known global declaration are left unsupported.
pub fn global_name_slots(form:&Form,r:&mut(impl Read+Seek),sym:&Resolution)->io::Result<BTreeMap<u32,usize>>{
    let strings=crate::resources::record_offsets(form,r,b"STRG",4)?;
    let mut names=BTreeMap::<u64,BTreeSet<usize>>::new();
    for s in &sym.symbols{
        if s.kind==Kind::Variable&&s.scope==Some(-5)&&s.id<sym.variables{
            names.entry(s.name_address).or_default().insert(s.id);
        }
    }
    Ok(strings.iter().enumerate().filter_map(|(i,p)|{
        let n=names.get(&(p+4))?;
        if n.len()!=1{return None}
        Some((i as u32,*n.iter().next()?))
    }).collect())
}
/* Instance names resolve only from exact STRG records and unambiguous variable
 * symbols. Built-in instance state is represented by the SIZE_MAX sentinel. */
pub fn instance_name_slots(form:&Form,r:&mut(impl Read+Seek),sym:&Resolution)->io::Result<BTreeMap<u32,usize>>{
    let strings=crate::resources::record_offsets(form,r,b"STRG",4)?;
    let mut names=BTreeMap::<u64,BTreeSet<usize>>::new();
    for s in &sym.symbols{
        if s.kind!=Kind::Variable||s.id>=sym.variables{continue}
        let slot=if s.scope==Some(-1)&&s.variable_id.is_some_and(|v|v>=0){
            Some(s.id)
        }else if s.scope==Some(-6)&&sym.builtin_state.get(&s.id).is_some_and(|v|*v<4||(8..=14).contains(v)){
            Some(usize::MAX)
        }else{None};
        if let Some(slot)=slot{names.entry(s.name_address).or_default().insert(slot);}
    }
    Ok(strings.iter().enumerate().filter_map(|(i,p)|{
        let n=names.get(&(p+4))?;
        if n.len()!=1{return None}
        Some((i as u32,*n.iter().next()?))
    }).collect())
}
/* Preserve all static declaration slots separately from instance names. */
pub fn static_name_slots(form:&Form,r:&mut(impl Read+Seek),sym:&Resolution)->io::Result<Vec<(u32,usize)>>{
    let strings=crate::resources::record_offsets(form,r,b"STRG",4)?;
    let ids:BTreeMap<_,_>=strings.iter().enumerate().map(|(i,p)|(p+4,i as u32)).collect();
    let mut slots=Vec::new();
    for s in &sym.symbols{
        if s.kind==Kind::Variable&&s.id<sym.variables&&s.scope==Some(-16){
            let name=ids.get(&s.name_address).ok_or_else(||invalid("static name missing in STRG"))?;
            slots.push((*name,s.id));
        }
    }
    Ok(slots)
}
pub fn resolve(form:&Form,r:&mut(impl Read+Seek),entries:&[CodeEntry],sym:&Resolution)->io::Result<BTreeMap<usize,Builtin>>{
    let strg=form.chunk(b"STRG").ok_or_else(||invalid("STRG missing"))?;
    let end=strg.offset+u64::from(strg.len);
    let mut code_names:BTreeSet<_>=entries.iter().map(|e|e.name_address).collect();
    code_names.extend(crate::native_link::scripts(form,r,entries)?.into_keys());
    let mut out=BTreeMap::new();
    for s in &sym.symbols{
        if s.kind!=Kind::Function||code_names.contains(&s.name_address){continue}
        if s.name_address<strg.offset+4||s.name_address>=end{return Err(invalid("builtin string pointer outside chunk"))}
        r.seek(SeekFrom::Start(s.name_address-4))?;
        let len=u64::from(u32le(r)?);
        if len>end-s.name_address-1{return Err(invalid("builtin string length outside chunk"))}
        if len>32{continue}
        let mut name=vec![0;len as usize];r.read_exact(&mut name)?;
        if let Some(b)=binding(&name){out.insert(s.id,b);}
    }Ok(out)
}
#[cfg(test)]mod tests{
    use super::*;
    #[test]fn exact_and_arity(){
        for name in [b"gpu_pref_query",b"gpu_pref_apply"]{
            let gpu=binding(name).unwrap();
            assert!(gpu.accepts(0));
            assert!(!gpu.accepts(1));
        }
        assert!(binding(b"variable_struct_remove").unwrap().accepts(2));
        assert!(!binding(b"variable_struct_remove").unwrap().accepts(1));
        assert!(!binding(b"variable_struct_remove").unwrap().accepts(3));
        assert!(binding(b"ds_map_find_value").unwrap().accepts(2));
        assert!(!binding(b"ds_map_find_value").unwrap().accepts(1));
        assert!(!binding(b"ds_map_find_value").unwrap().accepts(3));
        assert!(binding(b"abs").unwrap().accepts(1));
        assert!(!binding(b"abs").unwrap().accepts(2));
        assert!(binding(b"min").unwrap().accepts(3));
        assert!(!binding(b"gml_Script_abs").is_some());
        assert!(binding(b"ABS").is_none());
        assert!(binding(b"point_direction").unwrap().accepts(4));
        assert!(!binding(b"lengthdir_x").unwrap().accepts(1));
        assert!(binding(b"variable_instance_exists").unwrap().accepts(2));
        assert!(!binding(b"variable_instance_exists").unwrap().accepts(1));
        assert!(binding(b"instance_create_depth").unwrap().accepts(4));
        assert!(!binding(b"instance_create_depth").unwrap().accepts(3));
    }
}
