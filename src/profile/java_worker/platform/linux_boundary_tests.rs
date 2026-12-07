// SPDX-License-Identifier: GPL-3.0-only
use super::Tree;
use crate::profile::java_worker::JARS;
use crate::test_suite::tempfile::tempdir;
use std::{
    fs::{self, File},
    io::{self, Read, Write},
    os::{
        fd::{AsRawFd, FromRawFd, OwnedFd},
        unix::{fs::symlink, net::UnixStream},
    },
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

const PHASE: &str = "HORIZON_CSL_DESCRIPTOR_TEST_PHASE";
const FILE: &str = "HORIZON_CSL_DESCRIPTOR_TEST_FILE";
const SOCKET: &str = "HORIZON_CSL_DESCRIPTOR_TEST_SOCKET";
const PROGRAM: &str = "HORIZON_CSL_DESCRIPTOR_TEST_PROGRAM";
const TEST_NAME: &str = "profile::java_worker::platform::linux::boundary_tests::worker_and_descendant_inherit_only_stdio";

fn fixture_command(path: &Path, test: &str, phase: &str) -> Command {
    let mut command = Command::new(path);
    command
        .args(["--exact", test, "--nocapture"])
        .env(PHASE, phase)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    command
}

fn fixture_program(root: &Path) -> PathBuf {
    let dir = root.join("runtime/bin");
    fs::create_dir_all(&dir).unwrap();
    let path = dir.join("probe");
    fs::copy(std::env::current_exe().unwrap(), &path).unwrap();
    path
}

fn fixture_scratch(root: &Path, name: &str) -> PathBuf {
    let scratch = root.join(name);
    fs::create_dir(&scratch).unwrap();
    for artifact in JARS.into_iter().chain(["provider.jar", "dep-0.jar"]) {
        fs::write(scratch.join(artifact), artifact).unwrap();
    }
    scratch
}

fn assert_success(output: std::process::Output) {
    print!("{}", String::from_utf8_lossy(&output.stdout));
    assert!(
        output.status.success(),
        "{:?}: {}",
        output.status,
        String::from_utf8_lossy(&output.stderr),
    );
}

fn inheritable(file: &impl AsRawFd) -> OwnedFd {
    // Reserve high descriptors so the freshly exec'd program does not reuse them.
    let fd = unsafe { libc::fcntl(file.as_raw_fd(), libc::F_DUPFD, 128) };
    assert!(fd >= 128, "{}", io::Error::last_os_error());
    unsafe { OwnedFd::from_raw_fd(fd) }
}

fn assert_descriptors_closed() {
    for key in [FILE, SOCKET] {
        let fd = std::env::var(key).unwrap().parse::<libc::c_int>().unwrap();
        assert_eq!(unsafe { libc::fcntl(fd, libc::F_GETFD) }, -1);
        let err = io::Error::last_os_error();
        assert_eq!(err.raw_os_error(), Some(libc::EBADF));
        println!("{key} closed across exec, F_GETFD={err}");
    }
}

#[test]
fn worker_and_descendant_inherit_only_stdio() {
    match std::env::var(PHASE).as_deref() {
        Ok("descendant") => assert_descriptors_closed(),
        Ok("worker") => {
            let mut input = String::new();
            io::stdin().read_to_string(&mut input).unwrap();
            assert_eq!(input, "ipc-ok");
            assert_descriptors_closed();
            let program = PathBuf::from(std::env::var_os(PROGRAM).unwrap());
            assert_success(
                fixture_command(&program, TEST_NAME, "descendant")
                    .output()
                    .unwrap(),
            );
        }
        Ok("host") => {
            let fixture = tempdir().unwrap();
            let root = fixture.path();
            let program = fixture_program(root);
            let marker = root.join("private");
            fs::write(&marker, "synthetic file descriptor fixture").unwrap();
            let file = inheritable(&File::open(marker).unwrap());
            let (socket, peer) = UnixStream::pair().unwrap();
            let socket_copy = inheritable(&socket);
            for restricted in [false, true] {
                let scratch =
                    fixture_scratch(root, if restricted { "restricted" } else { "basic" });
                let mut command = fixture_command(&program, TEST_NAME, "worker");
                command
                    .current_dir(&scratch)
                    .env(PROGRAM, &program)
                    .env(FILE, file.as_raw_fd().to_string())
                    .env(SOCKET, socket_copy.as_raw_fd().to_string());
                let (mut worker, tree) = Tree::spawn(
                    &mut command,
                    restricted,
                    restricted,
                    &program,
                    &scratch,
                    None,
                )
                .unwrap();
                worker.stdin.take().unwrap().write_all(b"ipc-ok").unwrap();
                assert_success(worker.wait_with_output().unwrap());
                println!(
                    "stdin/stdout available, extraneous descriptors closed (restricted={restricted})"
                );
                drop(tree);
            }
            for fd in [&file, &socket_copy] {
                assert_eq!(unsafe { libc::fcntl(fd.as_raw_fd(), libc::F_GETFD) }, 0);
            }
            drop(peer);
        }
        Ok(phase) => panic!("unexpected test phase {phase}"),
        Err(_) => {
            let program = std::env::current_exe().unwrap();
            assert_success(
                fixture_command(&program, TEST_NAME, "host")
                    .output()
                    .unwrap(),
            );
        }
    }
}

fn assert_permission_denied(error: io::Error) {
    let errno = error.raw_os_error();
    assert!(matches!(errno, Some(libc::EACCES | libc::EPERM)), "{error}");
}

#[test]
fn restricted_filesystem_rejects_unapproved_hard_links() {
    const TEST: &str = "profile::java_worker::platform::linux::boundary_tests::restricted_filesystem_rejects_unapproved_hard_links";
    if std::env::var(PHASE).as_deref() == Ok("linked-file-worker") {
        assert_eq!(fs::read_to_string("provider.jar").unwrap(), "provider.jar");
        assert_eq!(fs::read_to_string("dep-0.jar").unwrap(), "dep-0.jar");
        assert_permission_denied(File::open("unapproved").unwrap_err());
        assert_permission_denied(File::open("../outside-link").unwrap_err());
        assert_permission_denied(File::open("outside-symbolic").unwrap_err());
        assert_permission_denied(fs::read_dir("/proc/self/fd").unwrap_err());
        assert_permission_denied(fs::read("/proc/self/status").unwrap_err());
        let error = fs::hard_link("../private", "tmp/created-from-outside").unwrap_err();
        assert!(
            matches!(
                error.raw_os_error(),
                Some(libc::EXDEV | libc::EACCES | libc::EPERM)
            ),
            "{error}"
        );
        println!("Landlock denied import of an external hard link: {error}");
        fs::write("tmp/temporary", "temporary data").unwrap();
        fs::hard_link("tmp/temporary", "tmp/temporary-link").unwrap();
        assert_eq!(
            fs::read_to_string("tmp/temporary-link").unwrap(),
            "temporary data"
        );
        println!("Landlock allows hard links inside the writable temporary directory");
        return;
    }
    let fixture = tempdir().unwrap();
    let root = fixture.path();
    let program = fixture_program(root);
    let scratch = fixture_scratch(root, "approved");
    let private = root.join("private");
    fs::write(&private, "synthetic hard-link fixture").unwrap();
    fs::hard_link(&private, scratch.join("unapproved")).unwrap();
    fs::hard_link(&private, root.join("outside-link")).unwrap();
    symlink(&private, scratch.join("outside-symbolic")).unwrap();

    let rejected = fixture_scratch(root, "linked-artifact");
    fs::remove_file(rejected.join("provider.jar")).unwrap();
    fs::hard_link(&private, rejected.join("provider.jar")).unwrap();
    let mut command = fixture_command(&program, TEST, "linked-file-worker");
    command.current_dir(&rejected);
    match Tree::spawn(&mut command, true, true, &program, &rejected, None) {
        Err(error) => {
            assert_eq!(error.raw_os_error(), Some(libc::EPERM));
            println!(
                "Landlock launch rejected an approved-path artifact with multiple links: {error}"
            );
        }
        Ok((mut child, mut tree)) => {
            tree.terminate(&mut child);
            panic!("linked artifact was admitted");
        }
    }

    let mut command = fixture_command(&program, TEST, "linked-file-worker");
    command.current_dir(&scratch);
    let (worker, tree) = Tree::spawn(&mut command, true, true, &program, &scratch, None).unwrap();
    assert_success(worker.wait_with_output().unwrap());
    drop(tree);
}
