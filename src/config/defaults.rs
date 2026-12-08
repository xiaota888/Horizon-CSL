use super::Source;
use serde_json::json;

#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn priority(name: &str) -> Option<i32> {
    Some(match name {
        "GameProfile" => 50,
        "Mojang" => 100,
        "LittleSkin" => 200,
        "BlessingSkin" => 300,
        "ElyBy" => 400,
        "TLauncher" => 550,
        "GlitchlessGames" => 700,
        "LocalSkin" => 710,
        "MinecraftCapes" => 800,
        "OptiFine" => 810,
        "CloakPlus" => 840,
        _ => return None,
    })
}

// 来源：MCCustomSkinLoader v15.1 的 IDefaultProfile，按 getPriority 升序。
pub fn sources() -> Vec<Source> {
    let values = json!([
        {"name":"GameProfile","type":"GameProfile"},
        {"name":"Mojang","type":"MojangAPI","apiRoot":"https://api.mojang.com/","sessionRoot":"https://sessionserver.mojang.com/"},
        {"name":"LittleSkin","type":"CustomSkinAPI","root":"https://littleskin.cn/csl/"},
        {"name":"BlessingSkin","type":"CustomSkinAPI","root":"https://skin.prinzeugen.net/"},
        {"name":"ElyBy","type":"ElyByAPI","root":"http://skinsystem.ely.by/textures/"},
        {"name":"TLauncher","type":"ElyByAPI","root":"https://auth.tlauncher.org/skin/profile/texture/login/"},
        {"name":"GlitchlessGames","type":"ElyByAPI","root":"https://games.glitchless.ru/api/minecraft/users/profiles/textures/?nickname="},
        {"name":"LocalSkin","type":"Legacy","checkPNG":false,"model":"auto","skin":"LocalSkin/skins/{USERNAME}.png","cape":"LocalSkin/capes/{USERNAME}.png","elytra":"LocalSkin/elytras/{USERNAME}.png"},
        {"name":"MinecraftCapes","type":"MinecraftCapesAPI","root":"https://api.minecraftcapes.net/profile/"},
        {"name":"OptiFine","type":"Legacy","checkPNG":false,"model":"auto","cape":"https://optifine.net/capes/{USERNAME}.png"},
        {"name":"CloakPlus","type":"Legacy","checkPNG":false,"model":"auto","cape":"http://161.35.130.99/capes/{USERNAME}.png"}
    ]);
    // 构造数据为同模块常量；错误时保留显式失败信息，不能静默生成空来源。
    match serde_json::from_value(values) {
        Ok(s) => s,
        Err(e) => panic!("内置 CSL 15.1 来源无效：{e}"),
    }
}
