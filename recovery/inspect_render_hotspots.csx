// Read-only targeted code inspection for the user's private reference.
using System;
using System.Linq;
using System.Text.RegularExpressions;
using UndertaleModLib.Decompiler;
EnsureDataLoaded();
var ctx=new GlobalDecompileContext(Data);
var checks=new[]{
    "gml_Object_obj_vertex_grass_Create_0",
    "gml_Object_obj_vertex_grass_Draw_0",
    "gml_Object_obj_vertex_props_Step_0",
    "gml_Object_obj_vertex_props_Draw_0",
    "gml_GlobalScript_scr_atlas_validate",
    "gml_Object_obj_map_generator_Alarm_2"
};
var re=new Regex("s_tree5|[Dd]ynamic_[Gg]rass|[Dd]ynamic_[Tt]rees|vertex_(submit|freeze|create_buffer|begin|end)|sprite_get_texture|texturegroup_get_|show_debug_message|surface_create|with\\s*\\(|for\\s*\\(|while\\s*\\(");
foreach(var key in checks){
    var src=GetDecompiledText(key,ctx);
    var lines=src.Replace("\r","").Split('\n');
    if(src.Contains("DECOMPILER FAILED!"))throw new Exception(key+" decompile failed");
    Console.WriteLine($"ROUTINE {key} lines={lines.Length}");
    var hits=Enumerable.Range(0,lines.Length).Where(i=>re.IsMatch(lines[i])).ToArray();
    var keep=hits.SelectMany(i=>Enumerable.Range(Math.Max(0,i-2),Math.Min(lines.Length-1,i+2)-Math.Max(0,i-2)+1)).Distinct().OrderBy(i=>i).Take(140);
    foreach(int i in keep)Console.WriteLine($"LOC {i+1}: {lines[i]}");
}
Console.WriteLine("TARGETED INSPECTION COMPLETE");
