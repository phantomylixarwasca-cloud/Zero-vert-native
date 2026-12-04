// Fingerprint artwork and physical texture-page item assignments before and after serialization.
using System;
using System.IO;
using System.Linq;
using System.Security.Cryptography;
using System.Text.RegularExpressions;
using UndertaleModLib.Decompiler;
EnsureDataLoaded();
var combined=IncrementalHash.CreateHash(HashAlgorithmName.SHA256);
foreach(var texture in Data.EmbeddedTextures){
    var image=texture.TextureData.Image;
    if(image==null)throw new Exception("Missing texture image; cannot verify artwork.");
    var stream=new MemoryStream();
    using(var writer=new BinaryWriter(stream,System.Text.Encoding.UTF8,true)){image.WriteToBinaryWriter(writer,true);}
    combined.AppendData(SHA256.HashData(stream.ToArray()));
    stream.Dispose();
}
Console.WriteLine("TEXTURE_FINGERPRINT "+Convert.ToHexString(combined.GetHashAndReset()));
combined.Dispose();
var mapping=string.Join("\n",Data.TexturePageItems.Select(t=>$"{Data.EmbeddedTextures.IndexOf(t.TexturePage)}:{t.SourceX},{t.SourceY},{t.SourceWidth},{t.SourceHeight},{t.TargetX},{t.TargetY},{t.TargetWidth},{t.TargetHeight},{t.BoundingWidth},{t.BoundingHeight}"));
Console.WriteLine("MAPPING_FINGERPRINT "+Convert.ToHexString(SHA256.HashData(System.Text.Encoding.UTF8.GetBytes(mapping))));
Console.WriteLine($"RESOURCE_COUNTS {Data.Sprites.Count} {Data.EmbeddedTextures.Count} {Data.TexturePageItems.Count} {Data.Code.Count}");
var src=GetDecompiledText("gml_GlobalScript_debug_spawner_initialize",new GlobalDecompileContext(Data));
if(src.Contains("DECOMPILER FAILED!"))throw new Exception("Verification decompile failed.");
var rx=new Regex(@"can_place\s*&&\s*i[xy]\s*<\s*necessario_[wh]");
Console.WriteLine("GUARDED_READ_LOOPS "+rx.Matches(src).Count);
