// SPDX-License-Identifier: GPL-3.0-only
use std::{
    io,
    mem::zeroed,
    os::unix::process::CommandExt,
    process::{Child, Command},
};

pub(in crate::profile::java_worker) struct Tree;

impl Tree {
    pub fn spawn(command: &mut Command, locked: bool) -> io::Result<(Child, Self)> {
        let filter = filter(locked)?;
        command.process_group(0);
        // These calls are async-signal-safe. The filter is inherited across exec and fork.
        unsafe {
            command.pre_exec(move || {
                let size = libc::rlimit {
                    rlim_cur: 32 * 1024 * 1024,
                    rlim_max: 32 * 1024 * 1024,
                };
                if libc::setrlimit(libc::RLIMIT_FSIZE, &size) != 0
                    || libc::prctl(libc::PR_SET_NO_NEW_PRIVS, 1, 0, 0, 0) != 0
                {
                    return Err(io::Error::last_os_error());
                }
                let program = libc::sock_fprog {
                    len: filter.len() as u16,
                    filter: filter.as_ptr().cast_mut(),
                };
                if libc::prctl(libc::PR_SET_SECCOMP, libc::SECCOMP_MODE_FILTER, &program) != 0 {
                    return Err(io::Error::last_os_error());
                }
                Ok(())
            });
        }
        Ok((command.spawn()?, Self))
    }

    pub fn exited(&self, child: &mut Child) -> io::Result<bool> {
        // Keep the session leader unreaped until after signaling the process
        // group, so its numeric ID cannot be recycled during cleanup.
        let mut info: libc::siginfo_t = unsafe { zeroed() };
        let options = libc::WEXITED | libc::WNOHANG | libc::WNOWAIT;
        loop {
            if unsafe { libc::waitid(libc::P_PID, child.id(), &mut info, options) } == 0 {
                return Ok(unsafe { info.si_pid() } != 0);
            }
            let error = io::Error::last_os_error();
            if error.kind() != io::ErrorKind::Interrupted {
                return Err(error);
            }
        }
    }

    pub fn terminate(&self, child: &mut Child) {
        if self
            .exited(child)
            .is_err_and(|error| error.raw_os_error() == Some(libc::ECHILD))
        {
            // A foreign SIGCHLD handler already reaped the leader. Its ID can be reused.
            log::warn!(
                "Java Worker leader was reaped externally; group ownership no longer verifiable"
            );
            return;
        }
        let status = unsafe { libc::kill(-(child.id() as libc::pid_t), libc::SIGKILL) };
        if status != 0 {
            let error = io::Error::last_os_error();
            if error.raw_os_error() != Some(libc::ESRCH) {
                log::warn!("Java Worker group termination failed: {error}");
                let _ = child.kill();
            }
        }
        let _ = child.wait();
    }
}

fn filter(locked: bool) -> io::Result<Vec<libc::sock_filter>> {
    let arch = match std::env::consts::ARCH {
        "x86_64" => 0xc000_003e,
        "aarch64" => 0xc000_00b7,
        _ => {
            return Err(io::Error::new(
                io::ErrorKind::Unsupported,
                "Java Worker seccomp architecture unavailable",
            ));
        }
    };
    const LOAD_WORD: u16 = 0x20;
    const EQUAL: u16 = 0x15;
    const HAS_BITS: u16 = 0x45;
    const RETURN: u16 = 0x06;
    const DENY: u32 = libc::SECCOMP_RET_ERRNO | libc::EPERM as u32;
    let insn = |code, jt, jf, k| libc::sock_filter { code, jt, jf, k };
    let mut filter = vec![
        insn(LOAD_WORD, 0, 0, 4), // seccomp_data.arch
        insn(EQUAL, 1, 0, arch),
        insn(RETURN, 0, 0, libc::SECCOMP_RET_KILL_PROCESS),
        insn(LOAD_WORD, 0, 0, 0),          // seccomp_data.nr
        insn(HAS_BITS, 0, 1, 0x4000_0000), // x32 syscall bit
        insn(RETURN, 0, 0, DENY),
    ];
    let mut denied = vec![
        libc::SYS_setsid,
        libc::SYS_setpgid,
        libc::SYS_unshare,
        libc::SYS_setns,
    ];
    if locked {
        denied.extend([
            libc::SYS_socket,
            libc::SYS_io_uring_setup,
            libc::SYS_ptrace,
            libc::SYS_process_vm_readv,
            libc::SYS_process_vm_writev,
            libc::SYS_pidfd_getfd,
            libc::SYS_pidfd_send_signal,
            libc::SYS_kill,
        ]);
    }
    for call in denied {
        filter.push(insn(EQUAL, 0, 1, call as u32));
        filter.push(insn(RETURN, 0, 0, DENY));
    }
    filter.push(insn(RETURN, 0, 0, libc::SECCOMP_RET_ALLOW));
    Ok(filter)
}
