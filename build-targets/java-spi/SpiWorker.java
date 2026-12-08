// SPDX-License-Identifier: GPL-3.0-only
import com.mojang.authlib.GameProfile;
import customskinloader.config.SkinSiteProfile;
import customskinloader.plugin.ICustomSkinLoaderPlugin;
import java.io.InputStream;
import java.net.URL;
import java.net.URLClassLoader;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.security.MessageDigest;
import java.util.Base64;
import java.util.Comparator;
import java.util.HexFormat;
import java.util.ServiceLoader;
import java.util.UUID;
import java.util.jar.JarFile;

/** One request per JVM. The caller reviews and independently approves the archive digest. */
public final class SpiWorker {
    private static final int MAX_ARCHIVE_BYTES = 32 * 1024 * 1024;

    public static void main(String[] args) throws Exception {
        if (args.length != 6 || !args[0].equals("1")) {
            throw new IllegalArgumentException("expected protocol 1, scratch, archive, approved SHA-256, UUID and name");
        }
        if (!args[3].matches("[0-9a-f]{64}") || !args[5].matches("[A-Za-z0-9_]{1,16}")) {
            throw new IllegalArgumentException("invalid digest or player name");
        }
        var identity = new GameProfile(UUID.fromString(args[4]), args[5]);
        byte[] archive;
        try (InputStream input = Files.newInputStream(Path.of(args[2]))) {
            archive = input.readNBytes(MAX_ARCHIVE_BYTES + 1);
        }
        var actual = HexFormat.of().formatHex(MessageDigest.getInstance("SHA-256").digest(archive));
        if (archive.length > MAX_ARCHIVE_BYTES || !actual.equals(args[3])) {
            throw new IllegalArgumentException("archive size or approved digest mismatch");
        }
        Path snapshot = Files.createTempFile(Path.of(args[1]), "spi-", ".jar");
        try {
            Files.write(snapshot, archive);
            openArchive(snapshot).close();
            try (var loader = new URLClassLoader(new URL[] {snapshot.toUri().toURL()},
                    SpiWorker.class.getClassLoader())) {
                invoke(loader, identity);
            }
        } finally {
            Files.deleteIfExists(snapshot);
        }
    }

    static JarFile openArchive(Path path) throws Exception {
        var jar = new JarFile(path.toFile());
        try {
            var manifest = jar.getManifest();
            if (manifest != null && manifest.getMainAttributes().getValue("Class-Path") != null) {
                throw new IllegalArgumentException("implicit manifest dependencies are unsupported");
            }
            return jar;
        } catch (Exception error) {
            jar.close();
            throw error;
        }
    }

    record Registration(customskinloader.loader.ProfileLoader.IProfileLoader provider,
                        SkinSiteProfile config, int priority) {}

    static Registration discover(URLClassLoader loader) {
        var plugin = plugin(loader);
        var provider = plugin.getProfileLoader();
        var defaults = plugin.getDefaultProfiles().stream()
                .min(Comparator.comparingInt(ICustomSkinLoaderPlugin.IDefaultProfile::getPriority))
                .orElseThrow(() -> new IllegalArgumentException("no default Provider entry"));
        var config = new SkinSiteProfile();
        config.name = defaults.getName();
        defaults.updateSkinSiteProfile(config);
        return new Registration(provider, config, defaults.getPriority());
    }

    static ICustomSkinLoaderPlugin plugin(URLClassLoader loader) {
        var providers = ServiceLoader.load(ICustomSkinLoaderPlugin.class, loader).stream()
                .filter(provider -> provider.type().getClassLoader() == loader)
                .toList();
        if (providers.size() != 1) {
            throw new IllegalArgumentException("expected exactly one provider in the archive");
        }
        return providers.getFirst().get();
    }

    private static void invoke(URLClassLoader loader, GameProfile identity) throws Exception {
        var registration = discover(loader);
        var provider = registration.provider();
        var config = registration.config();
        provider.init(config);
        var result = provider.loadProfile(config, identity);
        if (result == null) {
            System.out.println("SPI1\tabsent");
            return;
        }
        System.out.printf("SPI1\tok\t%s\t%d\t%s\t%s\t%s\t%s\t%s%n",
                encode(provider.getName()), registration.priority(), encode(config.type),
                encode(result.skinUrl), encode(result.capeUrl), encode(result.elytraUrl), encode(result.model));
    }

    static String encode(String value) {
        return value == null ? "-" : Base64.getEncoder().encodeToString(value.getBytes(StandardCharsets.UTF_8));
    }
}
