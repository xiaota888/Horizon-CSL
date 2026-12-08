// SPDX-License-Identifier: GPL-3.0-only
package fixture;

import com.mojang.authlib.GameProfile;
import customskinloader.config.SkinSiteProfile;
import customskinloader.loader.ProfileLoader.IProfileLoader;
import customskinloader.plugin.ICustomSkinLoaderPlugin;
import customskinloader.profile.UserProfile;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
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
        if (getClass().getResource("/fixture/discovery") == null && !"First".equals(site.root)) {
            throw new IllegalStateException("wrong priority");
        }
        if (getClass().getResource("/fixture/init-failure") != null) {
            throw new IllegalStateException("fixture initialization failure");
        }
        if (getClass().getResource("/fixture/init-crash") != null) Runtime.getRuntime().halt(74);
        if (getClass().getResource("/fixture/init-timeout") != null) {
            try {
                Thread.sleep(java.time.Duration.ofSeconds(30));
            } catch (InterruptedException error) {
                Thread.currentThread().interrupt();
            }
        }
        if (getClass().getResource("/fixture/locked") != null) {
            try {
                Class.forName("dependency.LockedHelper");
            } catch (ClassNotFoundException error) {
                throw new IllegalStateException("fixture locked helper is missing", error);
            }
        }
        initialized = true;
    }

    public boolean compare(SkinSiteProfile left, SkinSiteProfile right) {
        return left.name.equals(right.name);
    }

    private UserProfile checkFileBoundary() throws Exception {
        if (!Files.isReadable(Path.of("provider.jar"))
                || !Class.forName("dependency.LockedHelper").getMethod("prefix").invoke(null)
                         .equals("https://example.invalid/locked-")) {
            throw new IllegalStateException("approved components unavailable");
        }
        Files.writeString(Path.of("tmp", "sample.txt"), "allowed");
        for (var path : List.of(
                Path.of("..", "boundary-private.txt"),
                Path.of("..", "boundary-private.txt").toAbsolutePath().normalize(),
                Path.of("..", "sibling-private", "data.txt"),
                Path.of("tmp", "boundary-link"))) {
            try {
                Files.readString(path);
                throw new IllegalStateException("out-of-scope fixture read succeeded");
            } catch (java.nio.file.AccessDeniedException denied) {
                // The kernel rejected a real file open.
            }
        }
        for (var path : List.of(Path.of("..", "boundary-config.json"), Path.of("provider.jar"))) {
            try (var channel = Files.newByteChannel(path, java.nio.file.StandardOpenOption.WRITE)) {
                throw new IllegalStateException("out-of-scope fixture write opened");
            } catch (java.nio.file.AccessDeniedException denied) {
                // Open fails before a write can affect the fixture.
            }
        }
        var result = new UserProfile();
        result.skinUrl = "https://example.invalid/files-restricted.png";
        return result;
    }

    public UserProfile loadProfile(SkinSiteProfile site, GameProfile profile) throws Exception {
        if (!initialized) throw new IllegalStateException("provider was not initialized");
        if (profile.name().equals("Failure")) throw new IllegalStateException("fixture callback failure");
        if (profile.name().equals("Slow")) Thread.sleep(30_000);
        if (profile.name().equals("Absent")) return null;
        if (profile.name().equals("Crash")) Runtime.getRuntime().halt(71);
        if (profile.name().equals("Latch") || profile.name().equals("CrashLatch")) {
            Files.writeString(Path.of("callback-started"), Long.toString(ProcessHandle.current().pid()));
            while (!Files.exists(Path.of("release-callback"))) Thread.sleep(5);
            if (profile.name().equals("CrashLatch")) Runtime.getRuntime().halt(72);
        }
        if (profile.name().startsWith("Tree")) {
            Files.writeString(Path.of("worker.pid"),Long.toString(ProcessHandle.current().pid()));
            WorkerChild.launch("parent");
            while (!Files.exists(Path.of("leaf.pid")) || !Files.exists(Path.of("parent.pid"))) Thread.sleep(10);
            if (profile.name().equals("TreeCrash")) { Thread.sleep(350); Runtime.getRuntime().halt(73); }
            if (profile.name().equals("TreeSlow")) Thread.sleep(30_000);
        }
        if (profile.name().equals("FileProbe")) return checkFileBoundary();
        if (profile.name().equals("Probe")) {
            boolean outside = Files.readString(Path.of("..", "probe.txt")).equals("synthetic probe");
            boolean network;
            int port = (int) profile.id().getLeastSignificantBits();
            try (var socket = new java.net.Socket()) {
                socket.connect(new java.net.InetSocketAddress("127.0.0.1", port), 500);
                network = true;
            } catch (java.io.IOException denied) {
                network = false;
            }
            boolean limited = false;
            if (!System.getProperty("os.name").startsWith("Windows")) {
                try (var file = new java.io.RandomAccessFile("file-cap.bin", "rw")) {
                    file.setLength(33L * 1024 * 1024);
                } catch (java.io.IOException denied) {
                    limited = true;
                }
            }
            var result = new UserProfile();
            result.skinUrl = "https://example.invalid/Outside" + outside + "Net" + network + "Limit" + limited;
            return result;
        }
        if (profile.name().equals("Logged")) System.out.println("fixture stdout log");
        if (profile.name().equals("Uuid") && !profile.id().toString().equals("00000000-0000-0000-0000-00000000002a")) {
            throw new IllegalArgumentException("GameProfile UUID lost");
        }
        try (var stream = getClass().getResourceAsStream("/fixture/textures.txt")) {
            var result = new UserProfile();
            result.skinUrl = new String(stream.readAllBytes(), StandardCharsets.UTF_8) + profile.name() + ".png";
            if (getClass().getResource("/fixture/discovery") != null) {
                result.skinUrl = "https://example.invalid/" + site.root + "-" + profile.name() + ".png";
            }
            if (profile.name().equals("Paint")) {
                result.skinUrl = "http://127.0.0.1:" + profile.id().getLeastSignificantBits() + "/Paint.png";
            }
            if (getClass().getResource("/fixture/locked") != null) {
                var helper = Class.forName("dependency.LockedHelper");
                result.skinUrl = helper.getMethod("prefix").invoke(null) + profile.name() + ".png";
            }
            result.model = "slim";
            return result;
        }
    }
}
