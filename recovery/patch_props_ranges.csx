// Candidate: preserve original vertex buffers, draw order and all visible quads.
// Build contiguous bounds at bake time. Coalesce visible ranges; fall back to
// the full buffer if the projection is uncertain or savings are too small.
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
if(a.Contains("DECOMPILER FAILED!")||b.Contains("DECOMPILER FAILED!")||a.Contains("_zs_prop")||b.Contains("_zs_prop"))throw new Exception("Unsupported props implementation");
string Once(string src,string from,string to){
    if(Regex.Matches(src,Regex.Escape(from)).Count!=1)throw new Exception("Unexpected anchor: "+from);
    return src.Replace(from,to);
}
// Verify the quad is built from the same coordinates used for bounds.
if(Regex.Matches(a,@"vertex_position_3d\(_b,").Count!=6||!a.Contains("vertex_position_3d(_b, _left, _top, _z);")||!a.Contains("vertex_position_3d(_b, _right, _bottom, _z);"))throw new Exception("Unexpected geometry");
a=Once(a,"var _decor_n = 0;","zs_prop_decor_ranges = [];\nzs_prop_tree_ranges = [];\nvar _decor_n = 0;");
a=Once(a,"vertex_position_3d(_b, _left, _top, _z);",@"// Record contiguous ranges in original order; no duplicate geometry.
        var _zs_prop_ranges = _is_tree ? zs_prop_tree_ranges : zs_prop_decor_ranges;
        var _zs_prop_offset = (_is_tree ? _tree_n : _decor_n) - 6;
        var _zs_prop_l = min(_left, _right);
        var _zs_prop_t = min(_top, _bottom);
        var _zs_prop_r = max(_left, _right);
        var _zs_prop_b = max(_top, _bottom);
        var _zs_prop_n = array_length(_zs_prop_ranges);
        var _zs_prop_new = true;
        if (_zs_prop_n > 0)
        {
            var _zs_prop_last = _zs_prop_ranges[_zs_prop_n - 1];
            var _zs_prop_minx = min(_zs_prop_l, _zs_prop_last[2]);
            var _zs_prop_miny = min(_zs_prop_t, _zs_prop_last[3]);
            var _zs_prop_maxx = max(_zs_prop_r, _zs_prop_last[4]);
            var _zs_prop_maxy = max(_zs_prop_b, _zs_prop_last[5]);
            if (_zs_prop_last[1] < 768 && _zs_prop_maxx - _zs_prop_minx <= 768 && _zs_prop_maxy - _zs_prop_miny <= 768)
            {
                _zs_prop_last[1] += 6;
                _zs_prop_last[2] = _zs_prop_minx;
                _zs_prop_last[3] = _zs_prop_miny;
                _zs_prop_last[4] = _zs_prop_maxx;
                _zs_prop_last[5] = _zs_prop_maxy;
                _zs_prop_ranges[_zs_prop_n - 1] = _zs_prop_last;
                _zs_prop_new = false;
            }
        }
        if (_zs_prop_new)
            array_push(_zs_prop_ranges, [_zs_prop_offset, 6, _zs_prop_l, _zs_prop_t, _zs_prop_r, _zs_prop_b]);
        if (_is_tree)
            zs_prop_tree_ranges = _zs_prop_ranges;
        else
            zs_prop_decor_ranges = _zs_prop_ranges;
        vertex_position_3d(_b, _left, _top, _z);");
b=Once(b,"var _prev_ztest = gpu_get_ztestenable();",@"// Only use the experimental path in the normal Android view with the
// camera's actual matrices and identity world transform. Preserve original fallback.
var _zs_prop_ok = os_type == os_android && view_current == 0 && variable_instance_exists(id, ""zs_prop_decor_ranges"") && variable_instance_exists(id, ""zs_prop_tree_ranges"");
var _zs_prop_x0 = 0;
var _zs_prop_y0 = 0;
var _zs_prop_x1 = 0;
var _zs_prop_y1 = 0;
if (_zs_prop_ok)
{
    var _zs_prop_cam = view_camera[0];
    _zs_prop_ok = camera_get_view_angle(_zs_prop_cam) == 0;
    var _zs_prop_world = matrix_get(matrix_world);
    var _zs_prop_view = matrix_get(matrix_view);
    var _zs_prop_proj = matrix_get(matrix_projection);
    var _zs_prop_cv = camera_get_view_mat(_zs_prop_cam);
    var _zs_prop_cp = camera_get_proj_mat(_zs_prop_cam);
    for (var _zs_prop_i = 0; _zs_prop_i < 16 && _zs_prop_ok; _zs_prop_i++)
    {
        var _zs_prop_identity = (_zs_prop_i mod 5 == 0) ? 1 : 0;
        if (abs(_zs_prop_world[_zs_prop_i] - _zs_prop_identity) > 0.00001 || abs(_zs_prop_view[_zs_prop_i] - _zs_prop_cv[_zs_prop_i]) > 0.00001 || abs(_zs_prop_proj[_zs_prop_i] - _zs_prop_cp[_zs_prop_i]) > 0.00001)
            _zs_prop_ok = false;
    }
    _zs_prop_x0 = camera_get_view_x(_zs_prop_cam) - 128;
    _zs_prop_y0 = camera_get_view_y(_zs_prop_cam) - 128;
    _zs_prop_x1 = _zs_prop_x0 + camera_get_view_width(_zs_prop_cam) + 256;
    _zs_prop_y1 = _zs_prop_y0 + camera_get_view_height(_zs_prop_cam) + 256;
}
var _prev_ztest = gpu_get_ztestenable();");
string Submit(string buf,string sprite,string ranges){
    return @"if (!_zs_prop_ok || array_length("+ranges+@") > 512)
        vertex_submit("+buf+@", pr_trianglelist, sprite_get_texture("+sprite+@", 0));
    else
    {
        var _zs_prop_runs = [];
        var _zs_prop_visible = 0;
        var _zs_prop_total = vertex_get_number("+buf+@");
        var _zs_prop_count = array_length("+ranges+@");
        for (var _zs_prop_k = 0; _zs_prop_k < _zs_prop_count; _zs_prop_k++)
        {
            var _zs_prop_range = "+ranges+@"[_zs_prop_k];
            if (_zs_prop_range[4] < _zs_prop_x0 || _zs_prop_range[2] > _zs_prop_x1 || _zs_prop_range[5] < _zs_prop_y0 || _zs_prop_range[3] > _zs_prop_y1)
                continue;
            _zs_prop_visible += _zs_prop_range[1];
            var _zs_prop_run_n = array_length(_zs_prop_runs);
            if (_zs_prop_run_n > 0)
            {
                var _zs_prop_run = _zs_prop_runs[_zs_prop_run_n - 1];
                if (_zs_prop_run[0] + _zs_prop_run[1] == _zs_prop_range[0])
                {
                    _zs_prop_run[1] += _zs_prop_range[1];
                    _zs_prop_runs[_zs_prop_run_n - 1] = _zs_prop_run;
                    continue;
                }
            }
            array_push(_zs_prop_runs, [_zs_prop_range[0], _zs_prop_range[1]]);
        }
        var _zs_prop_tex = sprite_get_texture("+sprite+@", 0);
        if (array_length(_zs_prop_runs) > 8 || _zs_prop_visible > _zs_prop_total * 0.75 || _zs_prop_total <= 0)
            vertex_submit("+buf+@", pr_trianglelist, _zs_prop_tex);
        else
        {
            for (var _zs_prop_j = 0; _zs_prop_j < array_length(_zs_prop_runs); _zs_prop_j++)
            {
                var _zs_prop_submit = _zs_prop_runs[_zs_prop_j];
                vertex_submit_ext("+buf+@", pr_trianglelist, _zs_prop_tex, _zs_prop_submit[0], _zs_prop_submit[1]);
            }
        }
    }";
}
b=Once(b,"vertex_submit(decor_buf, pr_trianglelist, sprite_get_texture(decor_spr, 0));",Submit("decor_buf","decor_spr","zs_prop_decor_ranges"));
b=Once(b,"vertex_submit(tree_buf, pr_trianglelist, sprite_get_texture(tree_spr, 0));",Submit("tree_buf","tree_spr","zs_prop_tree_ranges"));
var compiler=new CodeImportGroup(Data,ctx){AutoCreateAssets=false};
compiler.QueueReplace(step,a);
compiler.QueueReplace(draw,b);
compiler.Import();
Console.WriteLine("PATCH_COMPILED props_ordered_ranges");
