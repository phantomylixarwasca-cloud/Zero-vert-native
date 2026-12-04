using System;
using System.Linq;
using UndertaleModLib.Decompiler;
EnsureDataLoaded();
var ctx=new GlobalDecompileContext(Data);
var a=GetDecompiledText("gml_Object_obj_vertex_props_Step_0",ctx);
var b=GetDecompiledText("gml_Object_obj_vertex_props_Draw_0",ctx);
if(a.Contains("DECOMPILER FAILED!")||b.Contains("DECOMPILER FAILED!")||!a.Contains("zs_region_decor")||!a.Contains("zs_region_tree")||!a.Contains("vertex_freeze")||!b.Contains("zs_region_decor")||!b.Contains("vertex_submit")||b.Contains("vertex_submit_ext")||b.Contains("vertex_get_number"))throw new Exception("Regional buffers not verified");
var clean=0;
foreach(var e in Data.Code.Where(c=>c.ParentEntry==null&&c.Name.Content.StartsWith("gml_Object_obj_vertex_props_")&&(c.Name.Content.Contains("Destroy")||c.Name.Content.Contains("Clean")))){
    var s=GetDecompiledText(e,ctx);
    if(s.Contains("zs_region_decor")&&s.Contains("zs_region_tree")&&s.Contains("vertex_delete_buffer"))clean++;
}
if(clean<1)throw new Exception("Missing regional cleanup");
Console.WriteLine("REGIONAL_BUFFERS_RELOADED");
