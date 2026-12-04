using System;
using System.Linq;
using System.Collections.Generic;
using UndertaleModLib.Compiler;
using UndertaleModLib.Models;
// Unsupported desktop services return unavailable, never successful authentication.
var external = new Dictionary<string, bool>(StringComparer.Ordinal);
foreach (var extension in Data.Extensions)
foreach (var file in extension.Files)
foreach (var function in file.Functions)
    external[function.Name.Content] = function.RetType.ToString().Equals("String", StringComparison.OrdinalIgnoreCase);
var group = new CodeImportGroup(Data);
group.QueueReplace("gml_Script_zs_android_unavailable_real", "return 0;");
group.QueueReplace("gml_Script_zs_android_unavailable_string", "return \"\";");
group.QueueReplace("gml_GlobalScript_zs_android_compat", "global.zs_android_experimental = true; zs_android_unavailable_real(); zs_android_unavailable_string(); show_debug_message(\"ZERO Sievert Android experimental 0.2: desktop services unavailable\");");
var result = group.Import();
if (!result.Successful) throw new Exception(result.PrintAllErrors(false));
UndertaleFunction findFunction(string name) {
    var matches=Data.Functions.Where(f=>f.Name.Content==name || f.Name.Content=="gml_Script_"+name).ToList();
    if(matches.Count!=1) throw new Exception("Compatibility function mismatch: "+name);
    return matches[0];
}
var realStub=findFunction("zs_android_unavailable_real");
var stringStub=findFunction("zs_android_unavailable_string");
int redirected=0;
var names=new HashSet<string>();
foreach(var code in Data.Code)
foreach(var instruction in code.Instructions) {
    var target=instruction.ValueFunction;
    if(target!=null && external.TryGetValue(target.Name.Content,out var returnsString)) {
        names.Add(target.Name.Content);
        instruction.ValueFunction=returnsString?stringStub:realStub;
        redirected++;
    }
}
if(redirected==0) throw new Exception("No desktop references found; stopping.");
Data.Extensions.Clear();
Console.WriteLine("Redirected desktop references: "+redirected+"; distinct functions: "+names.Count);
Console.WriteLine("Original offline backend and entitlement checks retained; no successful store replies synthesized.");
