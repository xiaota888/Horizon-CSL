// SPDX-License-Identifier: GPL-3.0-only
//! Isolate one unmodified default entry in a new cache so another source cannot get credit.
use horizon_csl::{
    config::Config,
    horizon::state::LoadResult,
    profile::{Profile, resolver::Resolver},
    texture,
};
use std::{
    env, fs,
    path::PathBuf,
    sync::{Arc, atomic::AtomicBool},
};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let dir = PathBuf::from(
        env::args_os()
            .nth(1)
            .ok_or("supply a new evidence directory")?,
    );
    fs::create_dir(&dir)?;
    let player = env::args().nth(2).ok_or("supply the public sample name")?;
    let uuid = u128::from_str_radix(&env::args().nth(3).ok_or("supply the compact UUID")?, 16)?;
    for source in Config::default().loadlist {
        if env::args().nth(4).is_some_and(|label| label != source.name)
            || matches!(source.name.as_str(), "GameProfile" | "LocalSkin")
        {
            continue;
        }
        let label = source.name.clone();
        let root = dir.join(&label);
        let mut resolver = Resolver::new(root.clone(), Arc::new(AtomicBool::new(false)))?;
        let config = Config {
            loadlist: vec![source],
            enable_local_profile_cache: true,
            ..Config::default()
        };
        let result = resolver.resolve_result(&config, &player, uuid, &Profile::default(), None);
        match result {
            LoadResult::Textures(resolved) => {
                let profile = resolved.profile;
                for (kind, url) in [
                    ("skin", &profile.skin),
                    ("cape", &profile.cape),
                    ("elytra", &profile.elytra),
                ] {
                    let Some(url) = url else {
                        continue;
                    };
                    let image = resolver
                        .bytes(url, &config, None)
                        .and_then(|png| texture::decode(&png))
                        .and_then(|img| {
                            if kind == "skin" {
                                texture::skin(img, true)
                            } else {
                                texture::cape(img)
                            }
                        });
                    match image {
                        Ok(img) => println!(
                            "{label}/{player} {kind} {}x{} {url}",
                            img.width(),
                            img.height()
                        ),
                        Err(error) => println!("{label}/{player} {kind} rejected: {error}"),
                    }
                }
                let cached =
                    fs::read_dir(root.join("ProfileCache"))?.collect::<Result<Vec<_>, _>>()?;
                println!(
                    "{label} authoritative={} profile_cache_entries={}",
                    resolved.authoritative,
                    cached.len()
                );
            }
            LoadResult::NoTextures => println!("{label}/{player} no textures"),
            LoadResult::NetworkFailure(e) => println!("{label}/{player} network failure: {e}"),
            LoadResult::ProfileFailure(e) => println!("{label}/{player} profile failure: {e}"),
        }
    }
    Ok(())
}
