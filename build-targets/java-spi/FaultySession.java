// SPDX-License-Identifier: GPL-3.0-only
import java.io.BufferedReader;
import java.io.InputStreamReader;
import java.nio.charset.StandardCharsets;

/** Transport fault fixture, compiled into a separate test-only JAR. */
final class SpiSession {
    private static void send(String line) {
        System.out.print(line + "\n");
        System.out.flush();
    }

    public static void main(String[] args) throws Exception {
        var in = new BufferedReader(new InputStreamReader(System.in, StandardCharsets.US_ASCII));
        int healthChecks = 0;
        while (true) {
            String line = in.readLine();
            if (line == null) return;
            String[] fields = line.split("\t", -1);
            String header = String.join("\t", java.util.Arrays.copyOf(fields, 7));
            switch (fields[6]) {
                case "HELLO" -> send(header + "\tok\t" + (args[2].equals("version") ? "9" : "1") + "\t21");
                case "REGISTER" -> send(header + "\tok\tRml4dHVyZQ==\t321");
                case "HEALTH" -> {
                    send(header + "\tok\tready");
                    if (args[2].equals("premature-exit") && ++healthChecks == 2) {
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
                        case "premature-exit" -> send(header + "\tok\taHR0cHM6Ly9leGFtcGxlLmludmFsaWQvb2xkLnBuZw==\t-\t-\t-");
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
