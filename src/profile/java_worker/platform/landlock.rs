// SPDX-License-Identifier: GPL-3.0-only
use std::{
    ffi::CString,
    fs::{self, File},
    io,
    os::{
        fd::{AsRawFd, FromRawFd, OwnedFd},
        unix::{ffi::OsStrExt, fs::MetadataExt},
    },
    path::Path,
};

const EXECUTE: u64 = 1;
const WRITE_FILE: u64 = 1 << 1;
const READ_FILE: u64 = 1 << 2;
const READ_DIR: u64 = 1 << 3;
const REMOVE: u64 = (1 << 4) | (1 << 5);
const MAKE_DIR: u64 = 1 << 7;
const MAKE_REG: u64 = 1 << 8;
const REFER: u64 = 1 << 13;
const TRUNCATE: u64 = 1 << 14;
const HANDLED: u64 = (1 << 15) - 1;
const TEMP: u64 =
    WRITE_FILE | READ_FILE | READ_DIR | REMOVE | MAKE_DIR | MAKE_REG | REFER | TRUNCATE;

#[repr(C)]
struct PathRule {
    access: u64,
    parent_fd: i32,
}

pub(super) struct Rules(OwnedFd);

impl Rules {
    pub fn prepare(java: &Path, scratch: &Path) -> io::Result<Self> {
        let abi = unsafe { libc::syscall(libc::SYS_landlock_create_ruleset, 0usize, 0usize, 1u32) };
        if abi < 3 {
            return Err(if abi < 0 {
                io::Error::last_os_error()
            } else {
                io::Error::from_raw_os_error(libc::EOPNOTSUPP)
            });
        }
        let fd = unsafe {
            libc::syscall(
                libc::SYS_landlock_create_ruleset,
                &HANDLED,
                size_of::<u64>(),
                0u32,
            )
        };
        let rules = Self(owned(fd)?);
        let java_home = java
            .parent()
            .and_then(Path::parent)
            .ok_or_else(|| io::Error::from_raw_os_error(libc::EINVAL))?;
        // Allow the selected JDK and the system dynamic loader, not the caller's home.
        for name in ["bin", "lib", "conf"] {
            let path = java_home.join(name);
            if path.exists() {
                rules.add(&path, READ_FILE | READ_DIR | EXECUTE)?;
            }
        }
        for path in ["/lib", "/lib64", "/usr/lib", "/usr/lib64"] {
            let path = Path::new(path);
            if path.exists() {
                rules.add(path, READ_FILE | READ_DIR | EXECUTE)?;
            }
        }
        for path in [
            "/etc/ld.so.cache",
            "/etc/localtime",
            "/etc/passwd",
            "/etc/group",
            "/dev/random",
            "/dev/urandom",
        ] {
            let path = Path::new(path);
            if path.exists() {
                rules.add(path, READ_FILE)?;
            }
        }
        rules.add(scratch, READ_DIR)?;
        for name in super::super::JARS.into_iter().chain(["provider.jar"]) {
            rules.add_artifact(&scratch.join(name))?;
        }
        for index in 0..8 {
            let dependency = scratch.join(format!("dep-{index}.jar"));
            match rules.add_artifact(&dependency) {
                Ok(()) => {}
                Err(error) if error.kind() == io::ErrorKind::NotFound => {}
                Err(error) => return Err(error),
            }
        }
        let temp = scratch.join("tmp");
        fs::create_dir(&temp)?;
        rules.add(&temp, TEMP)?;
        Ok(rules)
    }

    fn add(&self, path: &Path, access: u64) -> io::Result<()> {
        self.add_fd(&open_path(path, 0)?, access)
    }

    fn add_artifact(&self, path: &Path) -> io::Result<()> {
        // Bind the rule to the checked inode without following a substituted link.
        let file = File::from(open_path(path, libc::O_NOFOLLOW)?);
        let metadata = file.metadata()?;
        if !metadata.is_file() || metadata.nlink() != 1 {
            return Err(io::Error::from_raw_os_error(libc::EPERM));
        }
        self.add_fd(&file, READ_FILE)
    }

    fn add_fd(&self, fd: &impl AsRawFd, access: u64) -> io::Result<()> {
        let rule = PathRule {
            access,
            parent_fd: fd.as_raw_fd(),
        };
        let result =
            unsafe { libc::syscall(libc::SYS_landlock_add_rule, self.0.as_raw_fd(), 1, &rule, 0) };
        if result == 0 {
            Ok(())
        } else {
            Err(io::Error::last_os_error())
        }
    }

    pub fn activate(&self) -> io::Result<()> {
        let result =
            unsafe { libc::syscall(libc::SYS_landlock_restrict_self, self.0.as_raw_fd(), 0) };
        if result == 0 {
            Ok(())
        } else {
            Err(io::Error::last_os_error())
        }
    }
}

fn open_path(path: &Path, flags: libc::c_int) -> io::Result<OwnedFd> {
    let path = CString::new(path.as_os_str().as_bytes())
        .map_err(|_| io::Error::from_raw_os_error(libc::EINVAL))?;
    owned(i64::from(unsafe {
        libc::open(path.as_ptr(), libc::O_PATH | libc::O_CLOEXEC | flags)
    }))
}

fn owned(result: i64) -> io::Result<OwnedFd> {
    if result < 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(unsafe { OwnedFd::from_raw_fd(result as i32) })
}
