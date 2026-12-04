// Private diagnostic: no game assets written. Locate aim and camera calculations, road grid and atlas geometry.
using System;
using System.Linq;
using System.Text.RegularExpressions;
using UndertaleModLib.Decompiler;
EnsureDataLoaded();
var ctx=new GlobalDecompileContext(Data);
var roots=Data.Code.Where(c=>c.ParentEntry==null).ToArray();
var candidates=new Regex(@"camera|crosshair|cursor|aim|mouse|input|gamepad|obj_player_(Step|Draw|Create|Alarm)|obj_controller_(Step|Draw)|obj_map_generator_(Step|Draw)",RegexOptions.IgnoreCase);
var aim=new Regex(@"mouse_[xy]|device_mouse_[xy]|window_mouse_get_[xy]|display_mouse_get_[xy]|gamepad_axis_value|gp_axisr|point_direction|camera_get_view_[xywh]|camera_set_view_pos|aim_[xy]|aim_direction|crosshair|mouse_x|mouse_y",RegexOptions.IgnoreCase);
int selected=0,matched=0,failed=0;
foreach(var c in roots.Where(c=>candidates.IsMatch(c.Name.Content))){
    selected++;
    var src=GetDecompiledText(c,ctx);
    if(src.Contains("DECOMPILER FAILED!")){failed++;continue;}
    var lines=src.Replace("\r","").Split('\n');
    var hits=Enumerable.Range(0,lines.Length).Where(i=>aim.IsMatch(lines[i])).ToArray();
    if(hits.Length==0)continue;
    matched++;
    Console.WriteLine($"AIM_ROUTINE {c.Name.Content} lines={lines.Length} hits={hits.Length}");
    // Limit context per routine; avoid unrelated code.
    var keep=hits.SelectMany(i=>Enumerable.Range(Math.Max(0,i-1),Math.Min(lines.Length-1,i+1)-Math.Max(0,i-1)+1)).Distinct().OrderBy(i=>i);
    foreach(int i in keep.Take(45))Console.WriteLine($"AIM_LOC {i+1}: {lines[i]}");
}
Console.WriteLine($"AIM_AUDIT_SUMMARY selected={selected} matched={matched} failed={failed}");
if(matched==0)throw new Exception("No aim candidates found.");
foreach(var name in new[]{"gml_Object_obj_map_generator_Create_0","gml_Object_obj_map_generator_Alarm_2"}){
    var src=GetDecompiledText(name,ctx);
    if(src.Contains("DECOMPILER FAILED!"))throw new Exception(name+" decompile failed");
    var lines=src.Replace("\r","").Split('\n');
    var hit=Enumerable.Range(0,lines.Length).Where(i=>Regex.IsMatch(lines[i],@"grid_strada(_w|_h)?\b|ds_grid_create|surface_getpixel"));
    var keep=hit.SelectMany(i=>Enumerable.Range(Math.Max(0,i-2),Math.Min(lines.Length-1,i+2)-Math.Max(0,i-2)+1)).Distinct().OrderBy(i=>i);
    Console.WriteLine("MAP_ROUTINE "+name);
    foreach(var i in keep.Take(180))Console.WriteLine($"MAP_LOC {i+1}: {lines[i]}");
}
var grass=Data.EmbeddedTextures[3].TextureData.Image;
var trees=Data.EmbeddedTextures[5].TextureData.Image;
Console.WriteLine($"ATLAS_PAGE grass={grass.Width}x{grass.Height} trees={trees.Width}x{trees.Height}");
foreach(var t in Data.TexturePageItems.Where(t=>t.TexturePage==Data.EmbeddedTextures[3]||t.TexturePage==Data.EmbeddedTextures[5])){
    Console.WriteLine($"ATLAS_RECT page={Data.EmbeddedTextures.IndexOf(t.TexturePage)} x={t.SourceX} y={t.SourceY} w={t.SourceWidth} h={t.SourceHeight}");
}
Console.WriteLine("AIM MAP AND ATLAS AUDIT COMPLETE");

foreach(var name in new[]{"gml_Object_obj_cursor_Step_1","gml_Object_obj_mouse_Step_0","gml_Object_obj_mouse_Step_2","gml_Object_obj_gamepad_Step_1","gml_Object_obj_camera_Step_0"}){
    var code=GetDecompiledText(name,ctx).Replace("\r","").Split('\n');
    Console.WriteLine("AIM_DETAIL "+name);
    int max=name.Contains("cursor_Step")?85:name.Contains("gamepad_Step")?130:name.Contains("camera_Step")?90:code.Length;
    for(int i=0;i<Math.Min(max,code.Length);i++)Console.WriteLine($"DETAIL {i+1}: {code[i]}");
}
