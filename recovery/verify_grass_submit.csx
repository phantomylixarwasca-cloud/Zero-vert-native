using System;
using System.Text.RegularExpressions;
using UndertaleModLib.Decompiler;
EnsureDataLoaded();
var ctx=new GlobalDecompileContext(Data);
var src=GetDecompiledText("gml_Object_obj_vertex_grass_Draw_0",ctx);
if(src.Contains("DECOMPILER FAILED!")||!src.Contains("vertex_get_number")||!src.Contains("_zs_region_buffer")||!src.Contains("vertex_submit"))throw new Exception("Grass submission guard missing");
if(!Regex.IsMatch(src,@"vertex_get_number\(_zs_region_buffer\)\s*>\s*3"))throw new Exception("Unexpected grass guard after reload");
Console.WriteLine("GRASS_PATCH_RELOADED");
foreach(var name in new[]{"gml_Object_obj_vertex_props_Step_0","gml_Object_obj_vertex_props_Draw_0","gml_Object_obj_vertex_grass_Draw_0"}){
    var code=GetDecompiledText(name,ctx).Replace("\r","").Split('\n');
    Console.WriteLine("RENDER_DETAIL "+name+" lines="+code.Length);
    for(int i=0;i<Math.Min(code.Length,450);i++)Console.WriteLine($"RENDER_LOC {i+1}: {code[i]}");
}
