// SPDX-License-Identifier: GPL-3.0-only
import com.mojang.authlib.GameProfile;
import customskinloader.config.SkinSiteProfile;
import customskinloader.loader.ProfileLoader.IProfileLoader;
import java.io.BufferedInputStream;
import java.io.BufferedOutputStream;
import java.io.EOFException;
import java.io.FileDescriptor;
import java.io.FileOutputStream;
import java.io.IOException;
import java.net.URL;
import java.net.URLClassLoader;
import java.nio.charset.StandardCharsets;
import java.nio.file.Path;
import java.util.Arrays;
import java.util.Base64;
import java.util.HashSet;
import java.util.LinkedHashMap;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.ArrayList;
import java.util.UUID;
import java.util.jar.JarFile;
import java.util.zip.ZipEntry;

/** Versioned stdin/stdout session for one locally approved Provider. */
public final class SpiSession implements AutoCloseable {
    private static final int MAX_COMMAND = 16 * 1024;
    private static final String[] SITE_FIELDS = {
        "userAgent", "apiRoot", "sessionRoot", "root", "checkPNG", "skin", "model", "cape", "elytra"
    };
    private static final int MAX_RESOURCE = 64 * 1024;
    private static final String VERSION = "1";

    private enum State { NEW, HELLO, REGISTERED, INITIALIZED, ENABLED, DISABLED, REVOKED, STOPPED }

    private State state = State.NEW;
    private JarFile archive;
    private URLClassLoader loader;
    private IProfileLoader provider;
    private SkinSiteProfile config;
    private Map<String, SiteDefault> defaults;
    private final Map<List<String>, SkinSiteProfile> initializedSites = new HashMap<>();

    private record SiteDefault(SkinSiteProfile profile, int priority) {}

    public static void main(String[] args) throws IOException {
        if (args.length != 3 || !args[0].matches("[0-9a-f]{32}") || !args[1].matches("[0-9a-f]{32}")
                || !args[2].matches("[a-z0-9-]{1,48}")) {
            throw new IllegalArgumentException("invalid Worker session identifiers");
        }
        String identity = String.join("\t", "CSLJ", VERSION, args[0], args[1], args[2]);
        var output = new BufferedOutputStream(new FileOutputStream(FileDescriptor.out));
        System.setOut(System.err);
        try (var input = new BufferedInputStream(System.in); var session = new SpiSession()) {
            long previous = 0;
            while (session.state != State.STOPPED) {
                String line = read(input);
                if (line == null) break;
                String[] fields = line.split("\t", -1);
                if (fields.length < 7 || !String.join("\t", Arrays.copyOf(fields, 5)).equals(identity)
                        || !fields[5].matches("[1-9][0-9]{0,18}") || !fields[6].matches("[A-Z_]{1,16}")) {
                    throw new IOException("invalid request envelope or version");
                }
                long request = Long.parseLong(fields[5]);
                if (request <= previous) throw new IOException("duplicate or reordered command");
                String reply;
                try {
                    reply = session.dispatch(fields[6], Arrays.copyOfRange(fields, 7, fields.length), previous);
                } catch (ProtocolError error) {
                    reply = error(error.code, error.getMessage());
                } catch (Exception | LinkageError | java.util.ServiceConfigurationError error) {
                    // 插件消息可能包含用户数据。协议只返回异常类型及稳定的错误码。
                    String code = switch (fields[6]) {
                        case "REGISTER" -> "registration";
                        case "INIT" -> "initialization";
                        case "PROFILE", "PROFILE_SITE" -> "callback";
                        default -> "worker";
                    };
                    reply = error(code, error.getClass().getSimpleName());
                }
                previous = request;
                String header = String.join("\t", Arrays.copyOf(fields, 7));
                output.write((header + "\t" + reply + "\n").getBytes(StandardCharsets.US_ASCII));
                output.flush();
            }
        }
    }

    private static boolean validLabel(String name) {
        return name != null && !name.isBlank() && name.getBytes(StandardCharsets.UTF_8).length <= 100
                && name.chars().noneMatch(Character::isISOControl);
    }

    private String profile(SkinSiteProfile site, String[] args) throws Exception {
        if (!args[0].matches("[0-9a-f]{8}(?:-[0-9a-f]{4}){3}-[0-9a-f]{12}")
                || !args[1].matches("[A-Za-z0-9_]{1,16}")) {
            throw new ProtocolError("payload", "invalid GameProfile");
        }
        var result = provider.loadProfile(site, new GameProfile(UUID.fromString(args[0]), args[1]));
        if (result == null) return "ok\tabsent";
        return "ok\t" + String.join("\t", text(result.skinUrl, 8192), text(result.capeUrl, 8192),
                text(result.elytraUrl, 8192), text(result.model, 64));
    }

    private SkinSiteProfile site(String[] args) throws Exception {
        if (defaults == null) throw new ProtocolError("state", "discovery mode required");
        var key = List.of(Arrays.copyOfRange(args, 2, args.length));
        var cached = initializedSites.get(key);
        if (cached != null) return cached;
        if (initializedSites.size() >= 256) throw new ProtocolError("payload", "too many sites");
        if (!SpiWorker.encode(provider.getName()).equals(args[3])) {
            throw new ProtocolError("registration", "loader changed after discovery");
        }
        String name = new String(Base64.getDecoder().decode(args[2]), StandardCharsets.UTF_8);
        var template = defaults.get(name);
        if (template == null) throw new ProtocolError("payload", "unknown default");
        var site = new SkinSiteProfile();
        site.name = template.profile().name;
        site.type = template.profile().type;
        for (int index = 0; index < SITE_FIELDS.length; index++) {
            var field = SkinSiteProfile.class.getField(SITE_FIELDS[index]);
            String raw = args[index + 4];
            Object value = switch (raw) {
                case "-" -> field.get(template.profile());
                case "~" -> null;
                default -> field.getType() == Boolean.class ? Boolean.valueOf(raw)
                        : new String(Base64.getDecoder().decode(raw), StandardCharsets.UTF_8);
            };
            field.set(site, value);
        }
        provider.init(site);
        initializedSites.put(key, site);
        return site;
    }

    private String dispatch(String op, String[] args, long previous) throws Exception {
        return switch (op) {
            case "HELLO" -> {
                require(State.NEW, args, 1);
                if (Arrays.stream(args[0].split(",")).noneMatch(VERSION::equals)) {
                    throw new ProtocolError("version", "no common protocol version");
                }
                state = State.HELLO;
                yield "ok\t" + VERSION + "\t" + Runtime.version().feature();
            }
            case "REGISTER" -> {
                boolean locked = args.length == 2 && args[0].equals("locked") && args[1].matches("[0-8]");
                boolean discovery = args.length == 1 && args[0].equals("discover");
                require(State.HELLO, args, locked ? 2 : discovery ? 1 : 0);
                Path path = Path.of("provider.jar").toAbsolutePath();
                archive = SpiWorker.openArchive(path);
                URL[] classpath = locked ? lockedClasspath(path, Integer.parseInt(args[1]))
                                         : new URL[] {path.toUri().toURL()};
                loader = new URLClassLoader(classpath, SpiSession.class.getClassLoader());
                int priority;
                if (discovery) {
                    var plugin = SpiWorker.plugin(loader);
                    provider = plugin.getProfileLoader();
                    defaults = new LinkedHashMap<>();
                    var profiles = plugin.getDefaultProfiles();
                    if (profiles == null || profiles.isEmpty() || profiles.size() > 32) {
                        throw new ProtocolError("registration", "expected 1 to 32 defaults");
                    }
                    for (var entry : profiles) {
                        var site = new SkinSiteProfile();
                        String name = entry.getName();
                        if (!validLabel(name)) throw new ProtocolError("registration", "invalid default name");
                        site.name = name;
                        entry.updateSkinSiteProfile(site);
                        if (!name.equals(site.name) || (site.type != null
                                && !provider.getName().equalsIgnoreCase(site.type))
                                || defaults.putIfAbsent(name, new SiteDefault(site, entry.getPriority())) != null) {
                            throw new ProtocolError("registration", "invalid or repeated default");
                        }
                        site.type = provider.getName();
                    }
                    priority = 0; // Discovery returns all priorities via DEFAULTS.
                } else {
                    var registration = SpiWorker.discover(loader);
                    provider = registration.provider();
                    config = registration.config();
                    priority = registration.priority();
                }
                String name = provider.getName();
                if (!validLabel(name)) {
                    throw new ProtocolError("registration", "invalid Provider name");
                }
                state = State.REGISTERED;
                yield "ok\t" + SpiWorker.encode(name) + "\t" + priority;
            }
            case "INIT" -> {
                require(State.REGISTERED, args, 0);
                if (defaults == null) provider.init(config);
                state = State.INITIALIZED;
                yield "ok";
            }
            case "ENABLE" -> {
                require(State.INITIALIZED, args, 0);
                state = State.ENABLED;
                yield "ok";
            }
            case "HEALTH" -> {
                require(State.ENABLED, args, 0);
                yield "ok\tready";
            }
            case "DEFAULTS" -> {
                require(State.ENABLED, args, 0);
                if (defaults == null) throw new ProtocolError("state", "discovery mode required");
                var fields = new ArrayList<String>();
                fields.add("ok");
                fields.add(SpiWorker.encode(provider.getName()));
                defaults.forEach((name, site) -> {
                    fields.add(SpiWorker.encode(name));
                    fields.add(Integer.toString(site.priority()));
                });
                yield String.join("\t", fields);
            }
            case "PROFILE" -> {
                require(State.ENABLED, args, 2);
                if (config == null) throw new ProtocolError("state", "site required");
                yield profile(config, args);
            }
            case "PROFILE_SITE" -> {
                require(State.ENABLED, args, 4 + SITE_FIELDS.length);
                yield profile(site(args), args);
            }
            case "RESOURCE" -> {
                require(State.ENABLED, args, 1);
                yield resource(args[0]);
            }
            case "DISABLE" -> {
                require(State.ENABLED, args, 0);
                state = State.DISABLED;
                yield "ok";
            }
            case "REVOKE" -> {
                require(State.DISABLED, args, 0);
                close();
                state = State.REVOKED;
                yield "ok";
            }
            case "SHUTDOWN" -> {
                require(State.REVOKED, args, 0);
                state = State.STOPPED;
                yield "ok";
            }
            case "CANCEL" -> {
                if (args.length != 1 || !args[0].equals(Long.toString(previous))) {
                    throw new ProtocolError("payload", "unknown request to cancel");
                }
                // 该串行 JVM 已完成上一回调才会读取 CANCEL。Rust 可终止仍在执行的 JVM。
                yield "ok";
            }
            default -> throw new ProtocolError("operation", "unknown operation");
        };
    }

    private static URL[] lockedClasspath(Path primary, int dependencies) throws Exception {
        var paths = new ArrayList<Path>();
        paths.add(primary);
        for (int n = 0; n < dependencies; n++) paths.add(Path.of("dep-" + n + ".jar").toAbsolutePath());
        var owners = new HashSet<String>();
        for (String file : new String[] {"worker.jar", "authlib.jar", "guava.jar", "commons-lang3.jar"}) {
            // Game runtime JARs may share internal metadata. Reserve their classes
            // so providers cannot shadow the approved parent classpath.
            owners.addAll(classes(Path.of(file)));
        }
        var urls = new URL[paths.size()];
        for (int n = 0; n < paths.size(); n++) {
            for (String name : classes(paths.get(n))) {
                if (!owners.add(name)) {
                    throw new ProtocolError("dependency_conflict", "duplicate class across the locked classpath");
                }
            }
            urls[n] = paths.get(n).toUri().toURL();
        }
        return urls;
    }

    private static HashSet<String> classes(Path path) throws Exception {
        var logical = new HashSet<String>();
        var raw = new HashSet<String>();
        try (var jar = SpiWorker.openArchive(path)) {
            if (jar.size() > 30_000) throw new ProtocolError("limit", "too many ZIP entries");
            var entries = jar.entries();
            while (entries.hasMoreElements()) {
                ZipEntry entry = entries.nextElement();
                String name = entry.getName();
                if (name.length() > 512 || !raw.add(name)) {
                    throw new ProtocolError("dependency_conflict", "oversized or duplicate ZIP entry");
                }
                if (!name.endsWith(".class")) continue;
                name = name.replaceFirst("^META-INF/versions/[0-9]+/", "");
                if (!name.equals("module-info.class")) logical.add(name);
            }
        }
        return logical;
    }

    private String resource(String name) throws IOException, ProtocolError {
        if (name.length() > 256 || Arrays.stream(name.split("/", -1))
                .anyMatch(part -> !part.matches("[A-Za-z0-9._-]+") || part.equals(".") || part.equals(".."))) {
            throw new ProtocolError("payload", "invalid resource name");
        }
        var entry = archive.getJarEntry(name);
        if (entry == null || entry.isDirectory()) throw new ProtocolError("not_found", "resource absent");
        try (var input = archive.getInputStream(entry)) {
            byte[] bytes = input.readNBytes(MAX_RESOURCE + 1);
            if (bytes.length > MAX_RESOURCE) throw new ProtocolError("limit", "resource too large");
            return "ok\t" + Base64.getEncoder().encodeToString(bytes);
        }
    }

    private void require(State expected, String[] args, int count) throws ProtocolError {
        if (state != expected) throw new ProtocolError("state", "Provider lifecycle does not permit operation");
        if (args.length != count) throw new ProtocolError("payload", "unexpected field count");
    }

    private static String read(BufferedInputStream input) throws IOException {
        var bytes = new byte[MAX_COMMAND - 1];
        int length = 0;
        for (int next; (next = input.read()) != -1;) {
            if (next == '\n') return new String(bytes, 0, length, StandardCharsets.US_ASCII);
            if (next > 127 || (next < 32 && next != '\t') || length == bytes.length) {
                throw new IOException("invalid or oversized request");
            }
            bytes[length++] = (byte) next;
        }
        if (length != 0) throw new EOFException("incomplete request");
        return null;
    }

    private static String text(String value, int limit) throws ProtocolError {
        if (value != null && (value.length() > limit || value.getBytes(StandardCharsets.UTF_8).length > limit)) {
            throw new ProtocolError("limit", "Provider field exceeds protocol limit");
        }
        return SpiWorker.encode(value);
    }

    private static String error(String code, String detail) {
        return "error\t" + code + "\t" + SpiWorker.encode(detail);
    }

    @Override
    public void close() throws IOException {
        provider = null;
        config = null;
        try {
            if (loader != null) loader.close();
        } finally {
            loader = null;
            if (archive != null) {
                try {
                    archive.close();
                } finally {
                    archive = null;
                }
            }
        }
    }

    private static final class ProtocolError extends Exception {
        private final String code;

        private ProtocolError(String code, String detail) {
            super(detail);
            this.code = code;
        }
    }
}
