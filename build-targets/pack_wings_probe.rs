// SPDX-License-Identifier: GPL-3.0-only
//! Builds the two actual Horizon CSL render inputs from the comparison fixture.
use horizon_csl::{horizon::pack_wings, texture};
use std::{env, fs, path::PathBuf};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = env::args_os().skip(1).map(PathBuf::from);
    let cape = args.next().ok_or("cape PNG")?;
    let wings = args.next().ok_or("pack wings PNG")?;
    let output = args.next().ok_or("output directory")?;
    let cape = texture::cape(texture::decode(&fs::read(cape)?)?)?;
    let wings = pack_wings::decode_pack_wings(&fs::read(wings)?)?;
    if let Some((w, h, rgba)) = pack_wings::compose_fractional(
        cape.as_raw(), cape.dimensions(), &pack_wings::pack_wing_bytes(&wings),
    ) {
        let composed = image::RgbaImage::from_raw(w, h, rgba).ok_or("composite pixel length")?;
        composed.save(output.join("rust-cape.png"))?;
        composed.save(output.join("rust-wing.png"))?;
    } else {
        cape.save(output.join("rust-cape.png"))?;
        wings.save(output.join("rust-wing.png"))?;
    }
    Ok(())
}
