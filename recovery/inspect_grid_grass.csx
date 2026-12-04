// Targeted read-only audit; no game source exported.
using System;
using System.Linq;
using System.Text.RegularExpressions;
using UndertaleModLib.Decompiler;
EnsureDataLoaded();
var ctx=new GlobalDecompileContext(Data);
var names=new[]{"gml_GlobalScript_debug_spawner_initialize","gml_Script_debug_spawner_initialize","gml_GlobalScript_scr_dynamic_grass","gml_Object_obj_vertex_grass_Create_0","gml_Object_obj_vertex_grass_Draw_0"};
foreach(var name in names){
    var entry=Data.Code.FirstOrDefault(c=>c.Name.Content==name);
    if(entry==null){Console.WriteLine("NO ROOT "+name);continue;}
    if(entry.ParentEntry!=null)entry=entry.ParentEntry;
    var src=GetDecompiledText(entry,ctx);
    if(src.Contains("DECOMPILER FAILED!"))throw new Exception(name+" decompile failed");
    var lines=src.Replace("\r","").Split('\n');
    Console.WriteLine($"ROUTINE {entry.Name.Content} lines={lines.Length}");
    var re=new Regex("ds_grid_|\\[#|grid|s_tree5|grass_image|sprite_get_texture|sprite_get_uvs|vertex_|surface_getpixel|array_length|repeat|for\\s*\\(|while\\s*\\(");
    var keep=Enumerable.Range(0,lines.Length).Where(i=>re.IsMatch(lines[i])).SelectMany(i=>Enumerable.Range(Math.Max(0,i-2),Math.Min(lines.Length-1,i+2)-Math.Max(0,i-2)+1)).Distinct().OrderBy(i=>i);
    foreach(int i in keep.Take(160))Console.WriteLine($"LOC {i+1}: {lines[i]}");
}
Console.WriteLine("GRID AND GRASS AUDIT COMPLETE");
