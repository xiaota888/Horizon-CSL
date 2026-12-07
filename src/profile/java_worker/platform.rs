// SPDX-License-Identifier: GPL-3.0-only
#[cfg(target_os = "linux")]
mod guardian;
#[cfg(target_os = "linux")]
mod landlock;
#[cfg(target_os = "linux")]
mod linux;
#[cfg(windows)]
mod windows;
#[cfg(target_os = "linux")]
pub(super) use linux::{Liveness, Tree};
#[cfg(windows)]
pub(super) use windows::{Liveness, Tree};

#[cfg(not(any(windows, target_os = "linux")))]
pub(super) struct Liveness;
#[cfg(not(any(windows, target_os = "linux")))]
impl Liveness {
    pub fn observe(_: &std::process::Child) -> std::io::Result<Self> {
        Ok(Self)
    }
    pub fn alive(&self) -> bool {
        true
    }
}

#[cfg(not(any(windows, target_os = "linux")))]
pub(super) struct Tree;
#[cfg(not(any(windows, target_os = "linux")))]
impl Tree {
    pub fn spawn(
        command: &mut std::process::Command,
        locked: bool,
        restricted: bool,
        _java: &std::path::Path,
        _scratch: &std::path::Path,
    ) -> std::io::Result<(std::process::Child, Self)> {
        if locked || restricted {
            return Err(std::io::Error::new(
                std::io::ErrorKind::Unsupported,
                "managed Java Worker containment is unavailable",
            ));
        }
        Ok((command.spawn()?, Self))
    }

    pub fn exited(&self, child: &mut std::process::Child) -> std::io::Result<bool> {
        Ok(child.try_wait()?.is_some())
    }

    pub fn terminate(&mut self, child: &mut std::process::Child) {
        let _ = child.kill();
        let _ = child.wait();
    }
}
