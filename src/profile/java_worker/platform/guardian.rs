// SPDX-License-Identifier: GPL-3.0-only
use std::{
    io,
    os::fd::{AsRawFd, FromRawFd, OwnedFd, RawFd},
};

pub(super) fn pipe() -> io::Result<(OwnedFd, OwnedFd)> {
    let mut fds = [-1; 2];
    if unsafe { libc::pipe2(fds.as_mut_ptr(), libc::O_CLOEXEC) } != 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(unsafe { (OwnedFd::from_raw_fd(fds[0]), OwnedFd::from_raw_fd(fds[1])) })
}

pub(super) fn start(reader: &OwnedFd, ledger: Option<&OwnedFd>, open_max: RawFd) -> io::Result<()> {
    let reader = reader.as_raw_fd();
    let pid = unsafe { libc::fork() };
    match pid {
        -1 => Err(io::Error::last_os_error()),
        0 => watch(reader, ledger.map(AsRawFd::as_raw_fd), open_max),
        _ => Ok(()),
    }
}

fn watch(reader: RawFd, ledger: Option<RawFd>, open_max: RawFd) -> ! {
    // Only raw async-signal-safe operations are used in this forked process.
    // Retain neither the parent's liveness writer nor either JVM IPC pipe.
    unsafe {
        // Duplicate the lock before replacing either fixed descriptor.
        let lock = ledger.map(|fd| libc::fcntl(fd, libc::F_DUPFD_CLOEXEC, 5));
        if lock == Some(-1) || libc::dup2(reader, 3) == -1 {
            libc::kill(0, libc::SIGKILL);
            libc::_exit(125);
        }
        if let Some(lock) = lock
            && libc::dup2(lock, 4) == -1
        {
            libc::kill(0, libc::SIGKILL);
            libc::_exit(125);
        }
        for fd in 0..3 {
            libc::close(fd);
        }
        let first = if ledger.is_some() { 5 } else { 4 };
        if libc::syscall(libc::SYS_close_range, first as u32, u32::MAX, 0u32) != 0 {
            for fd in first..open_max {
                libc::close(fd);
            }
        }
        let mut byte = 0u8;
        loop {
            let count = libc::read(3, (&mut byte as *mut u8).cast(), 1);
            if count == 0 {
                break;
            }
            if count < 0 && *libc::__errno_location() != libc::EINTR {
                break;
            }
        }
        // The guardian remains a group member until this signal. Ownership
        // does not depend on the leader PID still being allocated.
        libc::kill(0, libc::SIGKILL);
        libc::_exit(125);
    }
}
