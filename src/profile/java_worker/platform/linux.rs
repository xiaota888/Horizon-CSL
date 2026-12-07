// SPDX-License-Identifier: GPL-3.0-only
use super::{guardian, landlock};
use std::{
    io,
    mem::zeroed,
    os::{
        fd::{AsFd, AsRawFd, FromRawFd, OwnedFd},
        unix::process::CommandExt,
    },
    path::Path,
    process::{Child, Command},
};

pub(in crate::profile::java_worker) struct Tree(Option<OwnedFd>);

pub(in crate::profile::java_worker) struct Liveness(OwnedFd);

impl Liveness {
    pub fn observe(child: &Child) -> io::Result<Self> {
        let fd = unsafe { libc::syscall(libc::SYS_pidfd_open, child.id(), 0) };
        if fd < 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(Self(unsafe { OwnedFd::from_raw_fd(fd as i32) }))
    }

    pub fn alive(&self) -> bool {
        let mut info: libc::siginfo_t = unsafe { zeroed() };
        let found = unsafe {
            libc::waitid(
                libc::P_PIDFD,
                self.0.as_raw_fd() as libc::id_t,
                &mut info,
                libc::WEXITED | libc::WNOHANG | libc::WNOWAIT,
            )
        };
        if found != 0 || unsafe { info.si_pid() } != 0 {
            return false;
        }
        let mut poll = libc::pollfd {
            fd: self.0.as_raw_fd(),
            events: libc::POLLIN,
            revents: 0,
        };
        unsafe { libc::poll(&mut poll, 1, 0) == 0 }
    }
}

impl Tree {
    pub fn spawn(
        command: &mut Command,
        locked: bool,
        restricted: bool,
        java: &Path,
        scratch: &Path,
        ledger: Option<&std::fs::File>,
    ) -> io::Result<(Child, Self)> {
        let filter = filter(locked || restricted)?;
        let rules = restricted
            .then(|| landlock::Rules::prepare(java, scratch))
            .transpose()?;
        // Keep the lock alive in the guardian across abrupt host exit.
        let ledger = ledger
            .map(|file| file.as_fd().try_clone_to_owned())
            .transpose()?;
        let (reader, writer) = guardian::pipe()?;
        let open_max =
            unsafe { libc::sysconf(libc::_SC_OPEN_MAX) }.clamp(1024, i64::from(i32::MAX)) as i32;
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
                // Retain the spawn error pipe until exec, then inherit only stdio.
                // Closing outright here would discard Rust's exec failure report.
                const CLOEXEC: u32 = 1 << 2;
                if libc::syscall(libc::SYS_close_range, 3u32, u32::MAX, CLOEXEC) != 0 {
                    return Err(io::Error::last_os_error());
                }
                guardian::start(&reader, ledger.as_ref(), open_max)?;
                if let Some(rules) = &rules {
                    rules.activate()?;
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
        let child = command.spawn()?;
        Ok((child, Self(Some(writer))))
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

    pub fn terminate(&mut self, child: &mut Child) {
        // Leave the guardian as a second owner check. Direct cleanup also
        // works if the guardian has already exited unexpectedly.
        if self.exited(child).is_ok() {
            unsafe {
                libc::kill(-(child.id() as libc::pid_t), libc::SIGKILL);
            }
        }
        drop(self.0.take());
        let _ = child.wait();
    }
}

#[cfg(test)]
#[path = "linux_boundary_tests.rs"]
mod boundary_tests;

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
