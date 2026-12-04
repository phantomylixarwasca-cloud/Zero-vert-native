// Android regional buffers. Original buffers remain available as a fallback.
// Use only the same vertex creation/submission API already used by the game.
using System;
using System.Linq;
using System.Text.RegularExpressions;
using UndertaleModLib.Compiler;
using UndertaleModLib.Decompiler;
EnsureDataLoaded();
var ctx=new GlobalDecompileContext(Data);
var step=Data.Code.Single(c=>c.Name.Content=="gml_Object_obj_vertex_props_Step_0");
var draw=Data.Code.Single(c=>c.Name.Content=="gml_Object_obj_vertex_props_Draw_0");
var a=GetDecompiledText(step,ctx).Replace("\r","");
var b=GetDecompiledText(draw,ctx).Replace("\r","");
string Once(string src,string from,string to){
    if(Regex.Matches(src,Regex.Escape(from)).Count!=1)throw new Exception("Unexpected anchor: "+from);
    return src.Replace(from,to);
}
if(a.Contains("DECOMPILER FAILED!")||b.Contains("DECOMPILER FAILED!")||a.Contains("zs_region_")||b.Contains("zs_region_"))throw new Exception("Unsupported props version");
var geomStart=a.IndexOf("vertex_position_3d(_b, _left, _top, _z);",StringComparison.Ordinal);
var geomEnd=a.IndexOf("_count++;",geomStart,StringComparison.Ordinal);
if(geomStart<0||geomEnd<=geomStart)throw new Exception("Missing original quad");
var geom=a.Substring(geomStart,geomEnd-geomStart).TrimEnd();
if(Regex.Matches(geom,@"vertex_position_3d\(").Count!=6||Regex.Matches(geom,@"vertex_texcoord\(").Count!=6||Regex.Matches(geom,@"vertex_float1\(").Count!=6)throw new Exception("Unexpected vertex layout");
var duplicate=geom.Replace("(_b,","(_zs_buffer,");
a=Once(a,"var _decor_n = 0;","zs_region_decor = [];\nzs_region_tree = [];\nzs_region_decor_ok = os_type == os_android && is_in_raid();\nzs_region_tree_ok = zs_region_decor_ok;\nzs_region_decor_total = 0;\nzs_region_tree_total = 0;\nzs_region_next_log = 0;\nzs_camera_decor = [];\nzs_camera_tree = [];\nvar _decor_n = 0;");
a=Once(a,geom,geom+@"
        // Collect ordered contiguous chunks, not reordered spatial buckets.
        // Each chunk duplicates the original six vertices exactly.
        var _zs_ok = _is_tree ? zs_region_tree_ok : zs_region_decor_ok;
        if (_zs_ok)
        {
            var _zs_groups = _is_tree ? zs_region_tree : zs_region_decor;
            var _zs_n = array_length(_zs_groups);
            var _zs_l = min(_left, _right);
            var _zs_t = min(_top, _bottom);
            var _zs_r = max(_left, _right);
            var _zs_d = max(_top, _bottom);
            var _zs_new = true;
            var _zs_buffer = -1;
            if (_zs_n > 0)
            {
                var _zs_last = _zs_groups[_zs_n - 1];
                var _zs_x0 = min(_zs_l, _zs_last[2]);
                var _zs_y0 = min(_zs_t, _zs_last[3]);
                var _zs_x1 = max(_zs_r, _zs_last[4]);
                var _zs_y1 = max(_zs_d, _zs_last[5]);
                if (_zs_last[1] < 1536 && _zs_x1 - _zs_x0 <= 1024 && _zs_y1 - _zs_y0 <= 1024)
                {
                    _zs_buffer = _zs_last[0];
                    _zs_groups[_zs_n - 1] = [_zs_buffer, _zs_last[1] + 6, _zs_x0, _zs_y0, _zs_x1, _zs_y1];
                    _zs_new = false;
                }
            }
            if (_zs_new)
            {
                // If the original order is too fragmented, use the original
                // complete buffer; do not allocate thousands of GL objects.
                if (_zs_n >= 160)
                {
                    for (var _zs_i = 0; _zs_i < _zs_n; _zs_i++)
                    {
                        var _zs_old = _zs_groups[_zs_i];
                        if (_zs_i == _zs_n - 1) vertex_end(_zs_old[0]);
                        vertex_delete_buffer(_zs_old[0]);
                    }
                    _zs_groups = [];
                    _zs_ok = false;
                }
                else
                {
                    if (_zs_n > 0)
                    {
                        var _zs_previous = _zs_groups[_zs_n - 1];
                        vertex_end(_zs_previous[0]);
                        vertex_freeze(_zs_previous[0]);
                    }
                    _zs_buffer = vertex_create_buffer();
                    vertex_begin(_zs_buffer, _fmt);
                    array_push(_zs_groups, [_zs_buffer, 6, _zs_l, _zs_t, _zs_r, _zs_d]);
                }
            }
            if (_zs_ok)
            {
                "+duplicate+@"
            }
            if (_is_tree)
            {
                zs_region_tree = _zs_groups;
                zs_region_tree_ok = _zs_ok;
            }
            else
            {
                zs_region_decor = _zs_groups;
                zs_region_decor_ok = _zs_ok;
            }
        }");
a=Once(a,"vertex_end(decor_buf);",@"// Finish the last open chunk in each independent set.
if (zs_region_decor_ok && array_length(zs_region_decor) > 0)
{
    var _zs_tail = zs_region_decor[array_length(zs_region_decor) - 1];
    vertex_end(_zs_tail[0]);
    vertex_freeze(_zs_tail[0]);
}
if (zs_region_tree_ok && array_length(zs_region_tree) > 0)
{
    var _zs_tail = zs_region_tree[array_length(zs_region_tree) - 1];
    vertex_end(_zs_tail[0]);
    vertex_freeze(_zs_tail[0]);
}
zs_region_decor_total = _decor_n;
zs_region_tree_total = _tree_n;
show_debug_message(""ZSRegional bake decor="" + string(array_length(zs_region_decor)) + "" tree="" + string(array_length(zs_region_tree)) + "" vertices="" + string(_decor_n + _tree_n));
vertex_end(decor_buf);");
b=Once(b,"var _prev_ztest = gpu_get_ztestenable();",@"// Conservative projection guard: original path for other passes.
var _zs_view_ok = os_type == os_android && view_current == 0 && variable_instance_exists(id, ""zs_region_decor"") && variable_instance_exists(id, ""zs_region_tree"");
var _zs_x0 = 0;
var _zs_y0 = 0;
var _zs_x1 = 0;
var _zs_y1 = 0;
var _zs_saved = 0;
var _zs_submits = 0;
var _zs_camera_hits = 0;
var _zs_camera_tests = 0;
if (_zs_view_ok)
{
    _zs_view_ok = zs_region_decor_ok || zs_region_tree_ok;
    if (_zs_view_ok)
    {
        var _zs_cam = view_camera[0];
        _zs_view_ok = camera_get_view_angle(_zs_cam) == 0;
        var _zs_world = matrix_get(matrix_world);
        var _zs_view = matrix_get(matrix_view);
        var _zs_proj = matrix_get(matrix_projection);
        var _zs_cv = camera_get_view_mat(_zs_cam);
        var _zs_cp = camera_get_proj_mat(_zs_cam);
        for (var _zs_i = 0; _zs_i < 16 && _zs_view_ok; _zs_i++)
        {
            var _zs_identity = (_zs_i mod 5 == 0) ? 1 : 0;
            if (abs(_zs_world[_zs_i] - _zs_identity) > 0.00001 || abs(_zs_view[_zs_i] - _zs_cv[_zs_i]) > 0.00001 || abs(_zs_proj[_zs_i] - _zs_cp[_zs_i]) > 0.00001)
                _zs_view_ok = false;
        }
        _zs_x0 = camera_get_view_x(_zs_cam) - 128;
        _zs_y0 = camera_get_view_y(_zs_cam) - 128;
        _zs_x1 = _zs_x0 + camera_get_view_width(_zs_cam) + 256;
        _zs_y1 = _zs_y0 + camera_get_view_height(_zs_cam) + 256;
    }
}
var _prev_ztest = gpu_get_ztestenable();");
string Submit(string buffer,string sprite,string groups,string ok,string total,string cache){
return @"var _zs_tex = sprite_get_texture("+sprite+@", 0);
    if (!_zs_view_ok || !"+ok+@" || array_length("+groups+@") == 0)
    {
        vertex_submit("+buffer+@", pr_trianglelist, _zs_tex);
        _zs_submits++;
    }
    else
    {
        var _zs_visible = [];
        var _zs_count = 0;
        // Cache ordered chunk IDs for the entire enclosing camera-cell rectangle.
        // Exact original camera intersection still runs on the candidates.
        var _zs_cx0 = floor(_zs_x0 / 256);
        var _zs_cy0 = floor(_zs_y0 / 256);
        var _zs_cx1 = ceil(_zs_x1 / 256);
        var _zs_cy1 = ceil(_zs_y1 / 256);
        var _zs_c = "+cache+@";
        var _zs_reuse = false;
        if (array_length(_zs_c) == 6)
        {
            _zs_reuse = _zs_c[0] == _zs_cx0 && _zs_c[1] == _zs_cy0 && _zs_c[2] == _zs_cx1 && _zs_c[3] == _zs_cy1 && _zs_c[4] == array_length("+groups+@");
        }
        if (!_zs_reuse)
        {
            var _zs_candidates = [];
            var _zs_n = array_length("+groups+@");
            for (var _zs_i = 0; _zs_i < _zs_n; _zs_i++)
            {
                var _zs_g = "+groups+@"[_zs_i];
                _zs_camera_tests++;
                if (_zs_g[4] < _zs_cx0 * 256 || _zs_g[2] > _zs_cx1 * 256 || _zs_g[5] < _zs_cy0 * 256 || _zs_g[3] > _zs_cy1 * 256)
                    continue;
                array_push(_zs_candidates, _zs_i);
            }
            _zs_c = [_zs_cx0, _zs_cy0, _zs_cx1, _zs_cy1, _zs_n, _zs_candidates];
            "+cache+@" = _zs_c;
        }
        else
        {
            _zs_camera_hits++;
        }
        var _zs_ids = _zs_c[5];
        var _zs_n = array_length(_zs_ids);
        for (var _zs_i = 0; _zs_i < _zs_n; _zs_i++)
        {
            var _zs_g = "+groups+@"[_zs_ids[_zs_i]];
            _zs_camera_tests++;
            if (_zs_g[4] < _zs_x0 || _zs_g[2] > _zs_x1 || _zs_g[5] < _zs_y0 || _zs_g[3] > _zs_y1)
                continue;
            array_push(_zs_visible, _zs_g[0]);
            _zs_count += _zs_g[1];
            if (array_length(_zs_visible) > 8)
                break;
        }
        if (array_length(_zs_visible) > 8 || _zs_count > "+total+@" * 0.65)
        {
            vertex_submit("+buffer+@", pr_trianglelist, _zs_tex);
            _zs_submits++;
        }
        else
        {
            for (var _zs_i = 0; _zs_i < array_length(_zs_visible); _zs_i++)
            {
                vertex_submit(_zs_visible[_zs_i], pr_trianglelist, _zs_tex);
                _zs_submits++;
            }
            _zs_saved += "+total+@" - _zs_count;
        }
    }";
}
b=Once(b,"vertex_submit(decor_buf, pr_trianglelist, sprite_get_texture(decor_spr, 0));",Submit("decor_buf","decor_spr","zs_region_decor","zs_region_decor_ok","zs_region_decor_total","zs_camera_decor"));
b=Once(b,"vertex_submit(tree_buf, pr_trianglelist, sprite_get_texture(tree_spr, 0));",Submit("tree_buf","tree_spr","zs_region_tree","zs_region_tree_ok","zs_region_tree_total","zs_camera_tree"));
b=Once(b,"gpu_set_ztestenable(_prev_ztest);",@"if (variable_instance_exists(id, ""zs_region_next_log"") && current_time >= zs_region_next_log)
{
    zs_region_next_log = current_time + 5000;
    show_debug_message(""ZSRegional frame skipped_vertices="" + string(_zs_saved) + "" submits="" + string(_zs_submits) + "" view_ok="" + string(_zs_view_ok) + "" camera_hits="" + string(_zs_camera_hits) + "" camera_tests="" + string(_zs_camera_tests));
}
gpu_set_ztestenable(_prev_ztest);");
var compiler=new CodeImportGroup(Data,ctx){AutoCreateAssets=false};
compiler.QueueReplace(step,a);
compiler.QueueReplace(draw,b);
// Locate actual destruction path rather than guess event numbering.
var cleanupCount=0;
foreach(var entry in Data.Code.Where(c=>c.ParentEntry==null && c.Name.Content.StartsWith("gml_Object_obj_vertex_props_") && c!=step && c!=draw)){
    var src=GetDecompiledText(entry,ctx);
    if(src.Contains("DECOMPILER FAILED!"))throw new Exception("Cannot inspect "+entry.Name.Content);
    if(!src.Contains("vertex_delete_buffer(decor_buf)")&&!src.Contains("vertex_delete_buffer(tree_buf)"))continue;
    if(!Regex.IsMatch(entry.Name.Content,@"_(Destroy|CleanUp|Cleanup)_"))throw new Exception("Unexpected buffer lifecycle "+entry.Name.Content);
    var cleanup=@"
if (variable_instance_exists(id, ""zs_region_decor""))
{
    for (var _zs_i = 0; _zs_i < array_length(zs_region_decor); _zs_i++)
    {
        var _zs_g = zs_region_decor[_zs_i];
        vertex_delete_buffer(_zs_g[0]);
    }
    zs_region_decor = [];
}
if (variable_instance_exists(id, ""zs_region_tree""))
{
    for (var _zs_i = 0; _zs_i < array_length(zs_region_tree); _zs_i++)
    {
        var _zs_g = zs_region_tree[_zs_i];
        vertex_delete_buffer(_zs_g[0]);
    }
    zs_region_tree = [];
}
";
    compiler.QueueReplace(entry,cleanup+src);
    cleanupCount++;
    Console.WriteLine("REGIONAL_CLEANUP "+entry.Name.Content);
}
if(cleanupCount==0)throw new Exception("No original buffer cleanup event found");
compiler.Import();
Console.WriteLine("PATCH_COMPILED regional_buffers");
