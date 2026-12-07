// SPDX-License-Identifier: GPL-3.0-only
package fixture;

import com.mojang.authlib.GameProfile;
import customskinloader.config.SkinSiteProfile;
import customskinloader.loader.ProfileLoader.IProfileLoader;
import customskinloader.plugin.ICustomSkinLoaderPlugin;
import customskinloader.profile.UserProfile;
import java.nio.charset.StandardCharsets;
import java.util.List;

public final class WorkerDemo implements ICustomSkinLoaderPlugin, IProfileLoader {
    private boolean initialized;

    public IProfileLoader getProfileLoader() {
        return this;
    }

    public List<IDefaultProfile> getDefaultProfiles() {
        return List.of(defaultProfile("Lower", 700), defaultProfile("First", 321));
    }

    private static IDefaultProfile defaultProfile(String name, int priority) {
        return new IDefaultProfile() {
            public String getName() { return name; }
            public int getPriority() { return priority; }
            public void updateSkinSiteProfile(SkinSiteProfile site) {
                site.type = "Fixture";
                site.root = name;
            }
        };
    }

    public String getName() { return "Fixture"; }

    public void init(SkinSiteProfile site) {
        if (!"First".equals(site.root)) throw new IllegalStateException("wrong priority");
        initialized = true;
    }

    public boolean compare(SkinSiteProfile left, SkinSiteProfile right) {
        return left.name.equals(right.name);
    }

    public UserProfile loadProfile(SkinSiteProfile site, GameProfile profile) throws Exception {
        if (!initialized) throw new IllegalStateException("provider was not initialized");
        if (profile.name().equals("Failure")) throw new IllegalStateException("fixture callback failure");
        if (profile.name().equals("Slow")) Thread.sleep(30_000);
        if (profile.name().equals("Absent")) return null;
        try (var stream = getClass().getResourceAsStream("/fixture/textures.txt")) {
            var result = new UserProfile();
            result.skinUrl = new String(stream.readAllBytes(), StandardCharsets.UTF_8) + profile.name() + ".png";
            result.model = "slim";
            return result;
        }
    }
}
