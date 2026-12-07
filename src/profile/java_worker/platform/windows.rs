// SPDX-License-Identifier: GPL-3.0-only
use std::{
    io,
    mem::{size_of, zeroed},
    os::windows::{
        io::{AsRawHandle, BorrowedHandle, FromRawHandle, OwnedHandle},
        process::CommandExt,
    },
    process::{Child, Command},
    ptr::{null, null_mut},
    thread,
    time::{Duration, Instant},
};
use windows_sys::Win32::System::JobObjects::*;

pub(in crate::profile::java_worker) struct Tree(OwnedHandle);

pub(in crate::profile::java_worker) struct Liveness(OwnedHandle);

impl Liveness {
    pub fn observe(child: &Child) -> io::Result<Self> {
        let handle = unsafe { BorrowedHandle::borrow_raw(child.as_raw_handle()) };
        Ok(Self(handle.try_clone_to_owned()?))
    }

    pub fn alive(&self) -> bool {
        unsafe {
            windows_sys::Win32::System::Threading::WaitForSingleObject(self.0.as_raw_handle(), 0)
                == 258
        }
    }
}

impl Tree {
    pub fn spawn(
        command: &mut Command,
        _: bool,
        restricted: bool,
        _java: &std::path::Path,
        _scratch: &std::path::Path,
    ) -> io::Result<(Child, Self)> {
        // The trusted Worker bootstrap awaits REGISTER on stdin. No extension code
        // is loaded before the child has been attached to this private Job Object.
        if restricted {
            return Err(io::Error::new(
                io::ErrorKind::Unsupported,
                "Windows restricted Worker mode is unavailable",
            ));
        }
        let job = unsafe { CreateJobObjectW(null(), null()) };
        if job.is_null() {
            return Err(io::Error::last_os_error());
        }
        let tree = Self(unsafe { OwnedHandle::from_raw_handle(job) });
        let mut limits: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = unsafe { zeroed() };
        limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE
            | JOB_OBJECT_LIMIT_ACTIVE_PROCESS
            | JOB_OBJECT_LIMIT_JOB_MEMORY;
        limits.BasicLimitInformation.ActiveProcessLimit = 12;
        limits.JobMemoryLimit = 768 * 1024 * 1024;
        if unsafe {
            SetInformationJobObject(
                job,
                JobObjectExtendedLimitInformation,
                (&limits as *const JOBOBJECT_EXTENDED_LIMIT_INFORMATION).cast(),
                size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
            )
        } == 0
        {
            return Err(io::Error::last_os_error());
        }
        let mut child = command.creation_flags(0x08000000).spawn()?;
        if unsafe { AssignProcessToJobObject(job, child.as_raw_handle()) } == 0 {
            let error = io::Error::last_os_error();
            let _ = child.kill();
            let _ = child.wait();
            return Err(error);
        }
        Ok((child, tree))
    }

    pub fn exited(&self, child: &mut Child) -> io::Result<bool> {
        Ok(child.try_wait()?.is_some())
    }

    pub fn terminate(&mut self, child: &mut Child) {
        let job = self.0.as_raw_handle();
        if unsafe { TerminateJobObject(job, 1) } == 0 {
            log::warn!(
                "Java Worker Job termination failed: {}",
                io::Error::last_os_error()
            );
            let _ = child.kill();
        }
        let _ = child.wait();
        let deadline = Instant::now() + Duration::from_secs(2);
        while Instant::now() < deadline {
            let mut info: JOBOBJECT_BASIC_ACCOUNTING_INFORMATION = unsafe { zeroed() };
            let ok = unsafe {
                QueryInformationJobObject(
                    job,
                    JobObjectBasicAccountingInformation,
                    (&mut info as *mut JOBOBJECT_BASIC_ACCOUNTING_INFORMATION).cast(),
                    size_of::<JOBOBJECT_BASIC_ACCOUNTING_INFORMATION>() as u32,
                    null_mut(),
                )
            };
            if ok == 0 || info.ActiveProcesses == 0 {
                return;
            }
            thread::sleep(Duration::from_millis(10));
        }
        log::warn!("Java Worker Job did not report zero active processes before deadline");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{fs, process::Stdio};
    use windows_sys::Win32::{
        Foundation::{ERROR_NOT_ENOUGH_QUOTA, GetLastError},
        System::{
            Memory::{
                MEM_COMMIT, MEM_RELEASE, MEM_RESERVE, PAGE_READWRITE, VirtualAlloc, VirtualFree,
            },
            Threading::{OpenProcess, PROCESS_TERMINATE, PROCESS_VM_READ, PROCESS_VM_WRITE},
        },
    };

    #[test]
    fn windows_job_rejects_excess_processes_and_committed_memory() {
        const ROLE: &str = "HORIZON_CSL_JOB_FIXTURE_ROLE";
        const DIRECTORY: &str = "HORIZON_CSL_JOB_FIXTURE_DIR";
        const TEST: &str = "profile::java_worker::platform::windows::tests::windows_job_rejects_excess_processes_and_committed_memory";
        let self_command = || {
            let mut command = Command::new(std::env::current_exe().unwrap());
            command
                .args(["--exact", TEST])
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null());
            command
        };
        let role = std::env::var(ROLE).unwrap_or_default();
        if role == "member" {
            thread::sleep(Duration::from_secs(30));
            return;
        }
        if role == "worker" {
            let directory = std::path::PathBuf::from(std::env::var_os(DIRECTORY).unwrap());
            let deadline = Instant::now() + Duration::from_secs(5);
            while !directory.join("job-assigned").exists() {
                assert!(Instant::now() < deadline);
                thread::sleep(Duration::from_millis(10));
            }
            // The request reserves and commits address space without writing to it.
            let memory = unsafe {
                VirtualAlloc(
                    null(),
                    800 * 1024 * 1024,
                    MEM_RESERVE | MEM_COMMIT,
                    PAGE_READWRITE,
                )
            };
            let memory_error = unsafe { GetLastError() };
            if !memory.is_null() {
                unsafe {
                    VirtualFree(memory, 0, MEM_RELEASE);
                }
                panic!("Job admitted an 800 MiB commit");
            }
            let mut members = Vec::new();
            let mut denial = None;
            for _ in 0..12 {
                match self_command().env(ROLE, "member").spawn() {
                    Ok(child) => members.push(child),
                    Err(error) => {
                        denial = error.raw_os_error();
                        break;
                    }
                }
            }
            let peer: u32 = fs::read_to_string(directory.join("peer"))
                .unwrap()
                .parse()
                .unwrap();
            let access = [PROCESS_VM_READ, PROCESS_VM_WRITE, PROCESS_TERMINATE].map(|rights| {
                let handle = unsafe { OpenProcess(rights, 0, peer) };
                if handle.is_null() {
                    false
                } else {
                    drop(unsafe { OwnedHandle::from_raw_handle(handle) });
                    true
                }
            });
            fs::write(
                directory.join("ready"),
                format!(
                    "{}\n{denial:?}\n{memory_error}\n{access:?}\n",
                    members.len()
                ),
            )
            .unwrap();
            for mut member in members {
                let _ = member.wait();
            }
            return;
        }

        let directory = crate::test_suite::tempfile::tempdir().unwrap();
        let mut peer = self_command().env(ROLE, "member").spawn().unwrap();
        fs::write(directory.path().join("peer"), peer.id().to_string()).unwrap();
        let program = std::env::current_exe().unwrap();
        let mut command = self_command();
        command
            .env(ROLE, "worker")
            .env(DIRECTORY, directory.path())
            .current_dir(directory.path());
        // Start gate: the fixture runner waits for the parent to attach its
        // process before the test harness is invoked.
        let (mut worker, mut job) =
            Tree::spawn(&mut command, false, false, &program, directory.path()).unwrap();
        fs::write(directory.path().join("job-assigned"), b"ready").unwrap();
        let deadline = Instant::now() + Duration::from_secs(18);
        let result = loop {
            match fs::read_to_string(directory.path().join("ready")) {
                Ok(text) if text.lines().count() == 4 => break Some(text),
                _ if worker.try_wait().unwrap().is_some() || Instant::now() >= deadline => {
                    break None;
                }
                _ => thread::sleep(Duration::from_millis(20)),
            }
        };
        job.terminate(&mut worker);
        let job_handle = job.0.as_raw_handle();
        let mut info: JOBOBJECT_BASIC_ACCOUNTING_INFORMATION = unsafe { zeroed() };
        let queried = unsafe {
            QueryInformationJobObject(
                job_handle,
                JobObjectBasicAccountingInformation,
                (&mut info as *mut JOBOBJECT_BASIC_ACCOUNTING_INFORMATION).cast(),
                size_of::<JOBOBJECT_BASIC_ACCOUNTING_INFORMATION>() as u32,
                null_mut(),
            )
        };
        let sibling_survived = peer.try_wait().unwrap().is_none();
        let _ = peer.kill();
        let _ = peer.wait();
        assert!(sibling_survived && queried != 0);
        assert_eq!(info.ActiveProcesses, 0);
        let text = result.expect("Job quota fixture reached the capability probe");
        println!(
            "Job quota fixture (members, process denial, memory denial, peer rights):\n{text}"
        );
        let fields: Vec<_> = text.lines().collect();
        assert_eq!(fields[0], "11");
        assert_ne!(fields[1], "None");
        assert_ne!(fields[2], "0");
        assert_eq!(fields[3], "[true, true, true]");
        println!("Windows ERROR_NOT_ENOUGH_QUOTA constant = {ERROR_NOT_ENOUGH_QUOTA}");
    }
}
