using System;
using System.Linq;
using System.Text.RegularExpressions;
using UndertaleModLib.Decompiler;
EnsureDataLoaded();
var src=GetDecompiledText("gml_Object_obj_map_generator_Alarm_2",new GlobalDecompileContext(Data));
if(src.Contains("DECOMPILER FAILED!"))throw new Exception("Map verification decompile failed");
if(!src.Contains("ds_grid_width(grid_strada)")||!src.Contains("ds_grid_height(grid_strada)")||!src.Contains("_zs_road_scan_w1")||!src.Contains("_zs_road_scan_h1")||!src.Contains("_zs_road_scan_w2")||!src.Contains("_zs_road_scan_h2"))throw new Exception("Road bounds missing after reload");
Console.WriteLine("MAP_ROAD_PATCH_RELOADED");
