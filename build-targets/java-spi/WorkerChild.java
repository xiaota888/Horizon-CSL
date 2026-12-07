// SPDX-License-Identifier: GPL-3.0-only
package fixture;

import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.concurrent.TimeUnit;

/** A bounded, locally compiled process tree fixture. */
public final class WorkerChild {
    static Process launch(String... options) throws Exception {
        var command = new ArrayList<String>();
        String executable = System.getProperty("os.name").startsWith("Windows") ? "java.exe" : "java";
        command.add(Path.of(System.getProperty("java.home"), "bin", executable).toString());
        command.add("-Xmx16m");
        command.add("-cp");
        command.add(Path.of("provider.jar").toAbsolutePath().toString());
        command.add(WorkerChild.class.getName());
        command.addAll(java.util.List.of(options));
        return new ProcessBuilder(command).redirectOutput(ProcessBuilder.Redirect.INHERIT)
                .redirectError(ProcessBuilder.Redirect.INHERIT).start();
    }

    public static void main(String[] args) throws Exception {
        if (args[0].equals("parent")) {
            launch("leaf");
        }
        Files.writeString(Path.of(args[0] + ".pid"), Long.toString(ProcessHandle.current().pid()));
        TimeUnit.SECONDS.sleep(45);
    }
}
