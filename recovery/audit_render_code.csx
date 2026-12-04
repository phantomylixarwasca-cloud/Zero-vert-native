// Private local inspection only. No modified game data and no source exports.
using System;
using System.Linq;
using System.Text.RegularExpressions;
using Underanalyzer.Decompiler;
using UndertaleModLib.Decompiler;

EnsureDataLoaded();
var roots=Data.Code.Where(c=>c.ParentEntry==null).ToArray();
var ctx=new GlobalDecompileContext(Data);
var targets=new Regex("atlas|batch|grass|tree|prop|map_generator|draw_world",RegexOptions.IgnoreCase);
var keys=new[]{"dynamic_grass","dynamic_trees","dynamic_props","s_tree5","texturegroup_get_sprites","texturegroup_get_textures","vertex_submit","vertex_freeze","texture_set_stage","surface_create","instance_create","gpu_set_tex","show_debug_message"};
int scanned=0, found=0, failed=0;
foreach(var c in roots.Where(c=>targets.IsMatch(c.Name.Content))){
    var code=GetDecompiledText(c,ctx);
    scanned++;
    if(code.Contains("DECOMPILER FAILED!")){failed++;continue;}
    var matches=keys.Where(k=>code.IndexOf(k,StringComparison.OrdinalIgnoreCase)>=0).ToArray();
    if(matches.Length>0){
        found++;
        Console.WriteLine("RENDER_CANDIDATE "+c.Name.Content+" | "+string.Join(",",matches));
    }
}
Console.WriteLine($"AUDIT_CODE_SUMMARY roots={roots.Length} selected={scanned} matched={found} failed={failed}");
if(scanned==0||found==0)throw new Exception("No candidate identified; inspect code metadata before modifying.");
