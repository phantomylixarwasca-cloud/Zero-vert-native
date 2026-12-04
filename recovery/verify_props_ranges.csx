using System;
using System.Linq;
using System.Text.RegularExpressions;
using UndertaleModLib.Decompiler;
EnsureDataLoaded();
var ctx=new GlobalDecompileContext(Data);
var a=GetDecompiledText("gml_Object_obj_vertex_props_Step_0",ctx);
var b=GetDecompiledText("gml_Object_obj_vertex_props_Draw_0",ctx);
if(a.Contains("DECOMPILER FAILED!")||b.Contains("DECOMPILER FAILED!")||!a.Contains("zs_prop_decor_ranges")||!a.Contains("zs_prop_tree_ranges")||Regex.Matches(b,@"vertex_submit_ext\(").Count!=2||!b.Contains("camera_get_proj_mat")||!b.Contains("vertex_submit("))throw new Exception("Range culling failed reload");
Console.WriteLine("PROPS_RANGE_PATCH_RELOADED");
// Inspect shader vertex source before approving device packaging.
foreach(var shader in Data.Shaders.Where(s=>s.Name.Content=="shd_props"||s.Name.Content=="shd_tree")){
    Console.WriteLine("PROP_SHADER "+shader.Name.Content);
    foreach(var field in shader.GetType().GetProperties().Where(p=>p.Name.ToLower().Contains("vertex")&&p.Name.ToLower().Contains("glsl"))){
        var val=field.GetValue(shader);
        var content=val==null?null:val.GetType().GetProperty("Content");
        Console.WriteLine("VERTEX_SHADER "+field.Name+" "+(content==null?Convert.ToString(val):Convert.ToString(content.GetValue(val))));
    }
}
