// SPDX-License-Identifier: GPL-3.0-only
#[cfg(target_os = "linux")]
mod linux;
#[cfg(windows)]
mod windows;
#[cfg(target_os = "linux")]
pub(super) use linux::Tree;
#[cfg(windows)]
pub(super) use windows::Tree;

#[cfg(not(any(windows, target_os = "linux")))]
pub(super) struct Tree;
#[cfg(not(any(windows, target_os = "linux")))]
impl Tree {
    pub fn spawn(
        command: &mut std::process::Command,
        locked: bool,
    ) -> std::io::Result<(std::process::Child, Self)> {
        if locked {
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

    pub fn terminate(&self, child: &mut std::process::Child) {
        let _ = child.kill();
        let _ = child.wait();
    }
}
