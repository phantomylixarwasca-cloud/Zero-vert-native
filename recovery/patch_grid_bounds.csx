// Private, version-gated GML patch. Preserve first-fit placement and item order.
using System;
using System.Linq;
using System.Text.RegularExpressions;
using UndertaleModLib.Compiler;
using UndertaleModLib.Decompiler;
EnsureDataLoaded();
var ctx=new GlobalDecompileContext(Data);
var entry=Data.Code.Single(c=>c.Name.Content=="gml_GlobalScript_debug_spawner_initialize");
var src=GetDecompiledText(entry,ctx).Replace("\r","");
if(src.Contains("DECOMPILER FAILED!")||!src.Contains("var _grid_w = 22;")||!src.Contains("var _grid_h = 15;"))
    throw new Exception("Unsupported debug spawner implementation.");
var outer=new Regex(@"for \(var ix = 0; ix < necessario_w; ix\+\+\)");
var inner=new Regex(@"for \(var iy = 0; iy < necessario_h; iy\+\+\)");
if(outer.Matches(src).Count!=2||inner.Matches(src).Count!=2)throw new Exception("Expected read and write loops.");
var boundary=src.IndexOf("if ((xx + necessario_w) > _grid_w)",StringComparison.Ordinal);
var check=src.IndexOf("ds_grid_get(_grid, xx + ix, yy + iy)",StringComparison.Ordinal);
var write=src.IndexOf("ds_grid_set(_grid, xx + ix, yy + iy, true)",StringComparison.Ordinal);
if(boundary<0||check<=boundary||write<=check||outer.Matches(src)[0].Index>=check||outer.Matches(src)[1].Index<=check||inner.Matches(src)[0].Index>=check||inner.Matches(src)[1].Index<=check)
    throw new Exception("Unexpected control flow. No patch applied.");
// can_place becomes false on out-of-bounds or overlap. Neither case can
// produce a placement. Stop scanning immediately; keep the write loop untouched.
var modified=outer.Replace(src,"for (var ix = 0; can_place && ix < necessario_w; ix++)",1);
modified=inner.Replace(modified,"for (var iy = 0; can_place && iy < necessario_h; iy++)",1);
var importer=new CodeImportGroup(Data,ctx){AutoCreateAssets=false};
importer.QueueReplace(entry,modified);
importer.Import();
Console.WriteLine("PATCH_COMPILED debug_spawner_initialize: stop invalid and redundant occupancy reads");
