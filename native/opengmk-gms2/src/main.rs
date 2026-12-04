use std::{env, fs::File, io::{self, BufReader}};
use zero_gms2_format::Form;
fn main() -> io::Result<()> {
    let path = env::args_os().nth(1).ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "usage: zero-gms2-format <data.win|game.droid>"))?;
    let mut input = BufReader::new(File::open(path)?);
    let form = Form::read(&mut input)?;
    println!("bytecode={} chunks={}", form.bytecode, form.chunks.len());
    for c in &form.chunks {
        println!("{} offset={} bytes={}", String::from_utf8_lossy(&c.tag), c.offset, c.len);
    }
    for tag in [b"CODE",b"SPRT",b"OBJT",b"ROOM",b"SHDR",b"TXTR",b"STRG",b"TPAG"] {
        if let Some(n)=form.pointer_count(&mut input,tag)? {
            println!("{} pointer_count={n}",String::from_utf8_lossy(tag));
        }
    }
    if form.bytecode != 17 { return Err(io::Error::new(io::ErrorKind::Unsupported,"expected bytecode 17 for this experiment")); }
    if form.chunk(b"CODE").is_none() { return Err(io::Error::new(io::ErrorKind::InvalidData,"CODE missing; no bytecode execution target")); }
    let audit=zero_gms2_format::bytecode::audit(&form,&mut input)?;
    println!("CODE entries={} streams={} decoded={} instructions={} failed={}", audit.entries,audit.unique_streams,audit.decoded_streams,audit.instructions,audit.failures);
    println!("branches={} valid={} invalid={} context_exit={}",audit.branches,audit.valid_branches,audit.invalid_branches,audit.context_exits);
    for (id,count) in audit.extended {println!("extended {id}: {count}");}
    for (opcode,count) in audit.opcodes {println!("opcode {opcode:02x}: {count}");}
    for (error,count) in audit.errors {eprintln!("decode failure ({count}): {error}");}
    if audit.failures!=0 {return Err(io::Error::new(io::ErrorKind::Unsupported,"incomplete bytecode decoding"));}
    let symbols=zero_gms2_format::symbols::resolve(&form,&mut input)?;
    println!("symbol audit: variables={} functions={} variable_refs={} function_refs={} resolved={} unresolved_required={} terminal_name_mismatches={}",symbols.variables,symbols.functions,symbols.variable_refs,symbols.function_refs,symbols.references.len(),symbols.unresolved_required,symbols.terminal_name_mismatches);
    if symbols.unresolved_required!=0{return Err(io::Error::new(io::ErrorKind::InvalidData,"unresolved mandatory symbol references"));}
    println!("verified positional argument symbols: {} count_symbols={} observed_arg_scope_symbols={} unmapped_declaration_scopes={:?}",symbols.argument_indices.len(),symbols.argument_counts.len(),symbols.argument_scope_symbols,symbols.argument_unmapped_scopes);
    println!("builtin argument counts: {} builtin positional symbols: {} builtin symbol categories: {:?}",symbols.builtin_argument_counts.len(),symbols.builtin_arguments.len(),symbols.builtin_categories);
    let cfg=zero_gms2_format::cfg::audit(&form,&mut input,&symbols)?;
    println!("CFG audit: streams={} blocks={} edges={} entries={} unreachable_blocks={} context_edges={} context_exits={} integer_leaf_candidates={} integer_leaf_instructions={}",cfg.streams,cfg.blocks,cfg.edges,cfg.entries,cfg.unreachable_blocks,cfg.context_edges,cfg.context_exits,cfg.integer_leaf_candidates,cfg.integer_leaf_instructions);
    let native=zero_gms2_format::aot_cfg::audit(&form,&mut input,&symbols)?;
    println!("native CFG audit: streams={} instructions={} candidate_entries={} candidate_instructions={} integer_arithmetic_ops={} integer_comparisons={}",native.streams,native.instructions,native.candidate_entries,native.candidate_instructions,native.arithmetic_ops,native.integer_comparisons);
    let ir=zero_gms2_format::ir::audit(&form,&mut input,&symbols)?;
    println!("IR audit: streams={} instructions={} constants={} loads={} stores={} calls={} dynamic_calls={} symbol_values={} indirect_access={} shuffles={} extended={} runtime_ops={} unsupported={} shape_candidates={} shape_candidate_instructions={}",ir.streams,ir.instructions,ir.constants,ir.variable_loads,ir.variable_stores,ir.direct_calls,ir.dynamic_calls,ir.symbolic_values,ir.array_or_indirect_access,ir.stack_shuffles,ir.extended,ir.runtime_ops,ir.unsupported,ir.shape_candidates,ir.shape_candidate_instructions);
    for (mode,n) in ir.reference_modes{println!("IR reference mode {mode:02x}: {n}");}
    for (id,n) in ir.extended_ids{println!("IR extended {id}: {n}");}
    for (op,n) in ir.unsupported_opcodes{println!("IR unsupported opcode {op:02x}: {n}");}
    let tagged=zero_gms2_format::native_c::audit(&form,&mut input,&symbols)?;
    println!("native tagged audit: streams={} entries={} candidates={} nested_candidates={} reachable_candidate_instructions={}",tagged.streams,tagged.entries,tagged.candidates,tagged.nested_candidates,tagged.candidate_instructions);
    for (reason,n) in tagged.reject_reasons{println!("native tagged rejection {n}: {reason}");}
    let (local_entries,local_leaves)=zero_gms2_format::leaf_aot::compile_with_getters(&form,&mut input)?;
    println!("local AOT audit: entries={} leaves={} arithmetic={} resolved_getters={}",local_entries,local_leaves.len(),local_leaves.iter().filter(|l|l.arithmetic).count(),local_leaves.iter().filter(|l|l.binding.is_some()).count());
    let assignments=zero_gms2_format::state_aot::compile(&form,&mut input)?;
    let reads:std::collections::BTreeSet<_>=local_leaves.iter().filter_map(|l|l.binding).filter(|b|matches!(b.scope,-1|-5|-16)).map(|b|(b.scope,b.symbol)).collect();
    let matching:std::collections::BTreeSet<_>=assignments.iter().map(|a|(a.dest.scope,a.dest.symbol)).filter(|k|reads.contains(k)).collect();
    println!("state AOT audit: assignments={} literal_assignments={} slot_copies={} matching_read_write_symbols={}",assignments.len(),assignments.iter().filter(|a|matches!(a.source,zero_gms2_format::state_aot::Source::Literal(_))).count(),assignments.iter().filter(|a|matches!(a.source,zero_gms2_format::state_aot::Source::Slot(_))).count(),matching.len());
    let links=zero_gms2_format::native_link::audit(&form,&mut input,&symbols)?;
    println!("native link audit: exact_targets={} ambiguous_targets={} direct_sites={} matched_sites={} compiled_targets={} compiled_callers={} compiled_edges={} closed_candidates={} closed_callers={}",links.exact_targets,links.ambiguous_targets,links.direct_sites,links.matched_sites,links.compiled_targets,links.compiled_callers,links.compiled_edges,links.closed_candidates,links.closed_callers);
    let resources=zero_gms2_format::resources::audit(&form,&mut input)?;
    println!("resource audit: atlas={} textures={} mapped_pages={} missing_page={} empty_rectangles={} strings={} named_records={} unresolved_names={}",resources.atlas_items,resources.texture_pages,resources.mapped_pages,resources.missing_page,resources.empty_rectangles,resources.string_records,resources.named_records,resources.unresolved_names);
    // Report metadata validation independently of existing bytecode and GPU
    // tests so a new layout cannot invalidate known-good components.
    match zero_gms2_format::objects::audit(&form,&mut input){
        Ok(a)=>println!("object event audit: objects={} managed_field={} parents={} events={} code_actions={} inherited_overrides={} create={} step={} draw={}",a.objects,a.managed_field,a.parents,a.events,a.code_actions,a.inherited_overrides,a.create,a.step,a.draw),
        Err(e)=>println!("object event audit rejected: {e}"),
    }
    match zero_gms2_format::rooms::audit(&form,&mut input){
        Ok(a)=>println!("room instance audit: rooms={} nonempty={} instances={} placed_objects={} missing_objects={} room_creation={} instance_creation={} instance_precreation={} max_instances={} ready_instances={} zero_ids={} duplicate_records={} missing_object_only={} affected_rooms={}",a.rooms,a.nonempty,a.instances,a.placed_objects,a.missing_objects,a.room_creation,a.instance_creation,a.instance_precreation,a.max_instances,a.ready_instances,a.zero_ids,a.duplicate_records,a.missing_object_only,a.affected_rooms),
        Err(e)=>return Err(io::Error::new(io::ErrorKind::InvalidData,format!("room instance audit rejected: {e}"))),
    }
    let sprites=zero_gms2_format::sprites::audit(&form,&mut input)?;
    println!("sprite placement audit: {:?}",sprites);
    let geometry=zero_gms2_format::room_geometry::audit(&form,&mut input)?;
    println!("static room geometry audit: {:?}",geometry);
    match zero_gms2_format::room_layers::audit(&form,&mut input){
        Ok(a)=>println!("room layer audit: {:?}",a),
        Err(e)=>println!("room layer audit rejected: {e}"),
    }
    let layer_geometry=zero_gms2_format::room_geometry::audit_layers(&form,&mut input)?;
    println!("static layer geometry audit: {:?}",layer_geometry);
    match zero_gms2_format::tiles::audit(&form,&mut input){
        Ok(a)=>println!("tile grid audit: {:?}",a),
        Err(e)=>println!("tile grid audit rejected: {e}"),
    }
    let textures=zero_gms2_format::textures::audit(&form,&mut input)?;
    println!("texture audit: inline={} decoded={} rgba_bytes={} unsupported={} invalid_rectangles={} errors={}",textures.inline,textures.decoded,textures.decoded_bytes,textures.unsupported,textures.invalid_rectangles,textures.errors.len());
    for (format,count) in textures.formats {println!("texture format {:?}: {}",format,count);}
    for error in &textures.errors {eprintln!("{error}");}
    if !textures.errors.is_empty()||textures.invalid_rectangles!=0||textures.unsupported!=0||textures.decoded!=resources.texture_pages{return Err(io::Error::new(io::ErrorKind::InvalidData,"texture audit found errors"));}
    println!("STRUCTURAL AUDIT ONLY: no real game execution or Vulkan initialization");
    Ok(())
}
