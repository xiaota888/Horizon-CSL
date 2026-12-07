// SPDX-License-Identifier: GPL-3.0-only
import java.io.BufferedReader;
import java.io.InputStreamReader;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.concurrent.TimeUnit;
import java.util.jar.JarFile;

/** Transport fault fixture, compiled into a separate test-only JAR. */
final class SpiSession {
    private static void send(String line) {
        System.out.print(line + "\n");
        System.out.flush();
    }

    private static String selectedGate(String provider) throws Exception {
        if (!provider.equals("stage-control")) return "";
        try (var archive = new JarFile("provider.jar")) {
            var entry = archive.getJarEntry("fixture/migration-stage");
            if (entry == null) return "";
            try (var input = archive.getInputStream(entry)) {
                return new String(input.readNBytes(64), StandardCharsets.US_ASCII);
            }
        }
    }

    private static void gate(String selected, String stage) throws Exception {
        if (!selected.equals(stage)) return;
        Files.writeString(Path.of("stage-" + stage + ".pid"),
                Long.toString(ProcessHandle.current().pid()));
        long deadline = System.nanoTime() + TimeUnit.SECONDS.toNanos(15);
        while (System.nanoTime() < deadline) {
            if (Files.exists(Path.of("exit-candidate"))) Runtime.getRuntime().halt(76);
            if (Files.exists(Path.of("release-candidate"))) return;
            Thread.sleep(5);
        }
        throw new IllegalStateException("migration fixture gate deadline");
    }

    public static void main(String[] args) throws Exception {
        String gate = selectedGate(args[2]);
        gate(gate, "process-start");
        var in = new BufferedReader(new InputStreamReader(System.in, StandardCharsets.US_ASCII));
        int healthChecks = 0;
        while (true) {
            String line = in.readLine();
            if (line == null) return;
            String[] fields = line.split("\t", -1);
            String header = String.join("\t", java.util.Arrays.copyOf(fields, 7));
            switch (fields[6]) {
                case "HELLO" -> {
                    gate(gate, "before-hello");
                    send(header + "\tok\t" + (args[2].equals("version") ? "9" : "1") + "\t21");
                    gate(gate, "after-hello");
                }
                case "REGISTER" -> {
                    gate(gate, "register");
                    send(header + "\tok\tRml4dHVyZQ==\t321");
                    gate(gate, "after-register");
                }
                case "INIT" -> {
                    gate(gate, "init");
                    send(header + "\tok");
                    gate(gate, "after-init");
                }
                case "ENABLE" -> {
                    send(header + "\tok");
                    gate(gate, "before-health");
                }
                case "HEALTH" -> {
                    ++healthChecks;
                    if (healthChecks == 2) gate(gate, "health");
                    send(header + "\tok\tready");
                    if (healthChecks == 2) gate(gate, "after-health");
                    if (args[2].equals("premature-exit") && healthChecks == 2) {
                        java.nio.file.Files.writeString(java.nio.file.Path.of("health-ok.pid"),
                                Long.toString(ProcessHandle.current().pid()));
                        while (!java.nio.file.Files.exists(java.nio.file.Path.of("exit-candidate"))) {
                            Thread.sleep(5);
                        }
                        Runtime.getRuntime().halt(75);
                    }
                }
                case "PROFILE" -> {
                    switch (args[2]) {
                        case "premature-exit", "stage-control" -> {
                            gate(gate, "first-profile");
                            send(header + "\tok\taHR0cHM6Ly9leGFtcGxlLmludmFsaWQvb2xkLnBuZw==\t-\t-\t-");
                        }
                        case "oversize" -> send("X".repeat(100_000));
                        case "malformed" -> send(header + "\tunknown-status");
                        case "unknown" -> {
                            fields[5] = "999";
                            send(String.join("\t", java.util.Arrays.copyOf(fields, 7)) + "\tok\tabsent");
                        }
                        case "duplicate" -> {
                            send(header + "\tok\tabsent");
                            send(header + "\tok\tabsent");
                        }
                        default -> throw new IllegalArgumentException("unknown fixture mode");
                    }
                }
                default -> send(header + "\tok");
            }
        }
    }
}
