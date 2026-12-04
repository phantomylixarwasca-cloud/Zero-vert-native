// Candidate optimization: prevent invalid road-grid reads, preserving the original valid traversal.
// Only applies to the exact verified loop. This is not a general rewrite of the map generator.
using System;
using System.Linq;
using System.Text.RegularExpressions;
using UndertaleModLib.Compiler;
using UndertaleModLib.Decompiler;
EnsureDataLoaded();
var ctx=new GlobalDecompileContext(Data);
var e=Data.Code.Single(c=>c.Name.Content=="gml_Object_obj_map_generator_Alarm_2");
var src=GetDecompiledText(e,ctx).Replace("\r","");
if(src.Contains("DECOMPILER FAILED!"))throw new Exception("Cannot safely decompile map generator");
var rx=new Regex(@"for \(var yy = 0; yy < grid_strada_w; yy\+\+\)\s*\{\s*for \(var xx = 0; xx < grid_strada_h; xx\+\+\)\s*\{\s*if \(ds_grid_get\(grid_strada, xx, yy\) == true\)");
var matches=rx.Matches(src);
if(matches.Count!=2)throw new Exception("Expected two audited road traversals; found "+matches.Count);
if(src.Contains("_zs_road_scan_"))throw new Exception("Already patched or name collision.");
// Validate both bodies before changing anything. The conditional must be the
// only statement in its inner loop, with no else branch.
foreach(Match m in matches){
    int condStart=src.IndexOf('{',m.Index+m.Length);
    if(condStart<0||!string.IsNullOrWhiteSpace(src.Substring(m.Index+m.Length,condStart-(m.Index+m.Length))))throw new Exception("Unexpected road body.");
    int depth=1,at=condStart+1;
    while(at<src.Length&&depth>0){if(src[at]=='{')depth++;else if(src[at]=='}')depth--;at++;}
    if(depth!=0||at>=src.Length||src.Substring(at).TrimStart()[0]!='}')throw new Exception("Loop contains additional work; refusing to clip.");
}
int index=0;
var updated=rx.Replace(src,m=>{
    index++;
    var w="_zs_road_scan_w"+index;
    var h="_zs_road_scan_h"+index;
    return "var "+w+" = min(grid_strada_h, ds_grid_width(grid_strada));\nvar "+h+" = min(grid_strada_w, ds_grid_height(grid_strada));\n"+m.Value.Replace("yy < grid_strada_w","yy < "+h).Replace("xx < grid_strada_h","xx < "+w);
});
var compiler=new CodeImportGroup(Data,ctx){AutoCreateAssets=false};
compiler.QueueReplace(e,updated);
compiler.Import();
Console.WriteLine("PATCH_COMPILED map_road_grid: clipped both existing traversals to valid dimensions");
