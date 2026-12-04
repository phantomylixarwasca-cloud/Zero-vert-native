using System;
using System.Linq;
using UndertaleModLib.Decompiler;
EnsureDataLoaded();
var ctx=new GlobalDecompileContext(Data);
foreach(var name in new[]{"gml_Object_obj_vertex_props_Draw_0","gml_Object_obj_vertex_props_Step_0","gml_Object_obj_vertex_grass_Draw_0"}){
    var src=GetDecompiledText(name,ctx);
    if(src.Contains("DECOMPILER FAILED!")||src.Contains("vertex_submit_ext")||src.Contains("zs_prop_decor_ranges")||src.Contains("zs_prop_tree_ranges"))throw new Exception("Unsupported range path remains: "+name);
}
Console.WriteLine("RECOVERY_RENDER_VERIFIED");
