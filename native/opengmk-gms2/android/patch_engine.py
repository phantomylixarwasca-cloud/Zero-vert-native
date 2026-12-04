#!/usr/bin/env python3
"""Apply narrowly scoped Android Vulkan policy to the pinned upstream engine."""
import pathlib
import sys

root=pathlib.Path(sys.argv[1]).resolve()
reader=pathlib.Path(sys.argv[2]).resolve()
crate=root/"engine/src/OpenGMK/gm8emulator"

def replace(path, old, new):
    text=path.read_text()
    if text.count(old)!=1:
        raise RuntimeError(f"Upstream mismatch: {path} ({text.count(old)} matches)")
    path.write_text(text.replace(old,new,1))

# Force the wgpu renderer regardless of legacy launcher settings.
replace(crate/"src/render.rs", '    pub fn from_env() -> Self {\n        match std::env::var("OPENGMK_RENDERER")',
    '    pub fn from_env() -> Self {\n        if cfg!(target_os = "android") { return Self::Wgpu; }\n        match std::env::var("OPENGMK_RENDERER")')
# Restrict wgpu itself to Vulkan and reject software adapters on Android.
replace(crate/"src/render/wgpu_backend/mod.rs", "        desc.display = Some(Box::new(display));",
    '        if cfg!(target_os = "android") { desc.backends = wgpu::Backends::VULKAN; }\n        desc.display = Some(Box::new(display));')
replace(crate/"src/render/wgpu_backend/mod.rs", "        let info = adapter.get_info();",
    '''        let info = adapter.get_info();
        if cfg!(target_os = "android") &&
            (info.backend != wgpu::Backend::Vulkan || info.device_type == wgpu::DeviceType::Cpu) {
            return Err("ZERO: physical Vulkan GPU required; no GLES/software fallback".into());
        }''')
# Link the independently written modern format reader without changing GM8 execution.
replace(crate/"Cargo.toml","[dependencies]\n",
    '[dependencies]\nzero-gms2-format = { path = "'+reader.as_posix()+'" }\n')
lib=crate/"src/lib.rs"
with lib.open("a") as f:
    f.write("""
/// Modern format diagnostic API. Does not launch or execute a Studio game.
pub fn zero_probe_gms2(path: &std::path::Path) -> std::io::Result<(u8, usize, usize)> {
    let mut file = std::io::BufReader::new(std::fs::File::open(path)?);
    let form = zero_gms2_format::Form::read(&mut file)?;
    let audit = zero_gms2_format::bytecode::audit(&form, &mut file)?;
    if audit.failures != 0 {
        return Err(std::io::Error::new(std::io::ErrorKind::InvalidData, "incomplete bytecode decode"));
    }
    Ok((form.bytecode, audit.decoded_streams, audit.instructions))
}
    
/// Parse texture atlas coordinates from a locally imported Studio file.
pub fn zero_read_texture_atlas(path: &std::path::Path) -> std::io::Result<Vec<zero_gms2_format::resources::AtlasItem>> {
    let mut file = std::io::BufReader::new(std::fs::File::open(path)?);
    let form = zero_gms2_format::Form::read(&mut file)?;
    zero_gms2_format::resources::atlas(&form, &mut file)
}

/// Decode one imported modern texture page on demand; caller owns the resulting RGBA.
pub fn zero_load_texture_rgba(path: &std::path::Path, id: usize) -> std::io::Result<(u32,u32,Vec<u8>)> {
    let mut file = std::io::BufReader::new(std::fs::File::open(path)?);
    let form = zero_gms2_format::Form::read(&mut file)?;
    let pages = zero_gms2_format::textures::pages(&form, &mut file)?;
    let p = pages.iter().find(|p|p.id==id).ok_or_else(|| std::io::Error::new(std::io::ErrorKind::NotFound,"texture page missing"))?;
    let rgba = zero_gms2_format::textures::decode_page(&mut file, p)?;
    Ok((p.width,p.height,rgba))
}
""")
# Shared implementation used by both the Android engine and headless Vulkan smoke test.
import shutil
shutil.copyfile(reader/"vulkan/src/texture_cache.rs",crate/"src/zero_texture_cache.rs")
shutil.copyfile(reader/"vulkan/src/atlas_draw.rs",crate/"src/zero_atlas_draw.rs")
shutil.copyfile(reader/"vulkan/src/atlas_draw.wgsl",crate/"src/atlas_draw.wgsl")
shutil.copyfile(reader/"vulkan/src/scene_batch.rs",crate/"src/zero_scene_batch.rs")
shutil.copyfile(reader/"vulkan/src/scene_batch.wgsl",crate/"src/scene_batch.wgsl")
with lib.open("a") as f:
    f.write('\n#[cfg(feature = "backend-wgpu")]\npub mod zero_texture_cache;\n#[cfg(feature = "backend-wgpu")]\npub mod zero_atlas_draw;\n#[cfg(feature = "backend-wgpu")]\npub mod zero_scene_batch;\n')
print("Applied Android Vulkan-only selection and GMS2 diagnostic API; no Studio runtime yet.")
