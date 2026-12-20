//! Native, deny-by-default launcher for Linux x86-64. No helper executable or
//! shell. A loader, scripts and runtime files outside the checkout are unavailable.
use super::*;
use libc as c;
use std::{
    ffi::{CString, c_char},
    fs::{File, OpenOptions},
    io::{self, Read, Write},
    os::{
        fd::{AsRawFd, FromRawFd},
        unix::{
            ffi::OsStrExt,
            fs::{OpenOptionsExt, PermissionsExt},
            process::CommandExt,
        },
    },
    ptr::null,
};
use tokio::process::Command as ChildCommand;

fn pinned(spec: &Spec) -> Result<File> {
    let path = Path::new(&spec.executable);
    ensure!(
        path.is_absolute()
            && path.file_name().is_some_and(|n| n == "claude")
            && spec.binary_hash.len() == 64,
        "Launch refused. Pin an absolute claude executable and SHA-256 first."
    );
    let mut src = OpenOptions::new()
        .read(true)
        .custom_flags(c::O_NOFOLLOW | c::O_NONBLOCK)
        .open(path)?;
    let meta = src.metadata()?;
    ensure!(
        meta.is_file() && meta.permissions().mode() & 0o111 != 0 && meta.len() <= 512 * 1024 * 1024,
        "Expected a regular executable of at most 512 MiB"
    );
    // Execute the very bytes hashed, even if the path is subsequently replaced.
    // SAFETY: constant NUL-terminated name. The returned fd is owned exactly once.
    let fd = unsafe { c::memfd_create(c"claude".as_ptr(), c::MFD_CLOEXEC | c::MFD_ALLOW_SEALING) };
    if fd < 0 {
        return Err(io::Error::last_os_error().into());
    }
    // SAFETY: successful memfd_create above returned a fresh, open descriptor.
    let mut image = unsafe { File::from_raw_fd(fd) };
    ensure!(fd > 2, "Missing standard file descriptors");
    let mut digest = Sha256::new();
    let mut buf = [0; 16384];
    let mut size = 0;
    loop {
        let n = src.read(&mut buf)?;
        if n == 0 {
            break;
        }
        size += n as u64;
        ensure!(size <= meta.len(), "Executable changed");
        digest.update(&buf[..n]);
        image.write_all(&buf[..n])?;
    }
    ensure!(
        size == meta.len() && format!("{:x}", digest.finalize()) == spec.binary_hash,
        "Executable hash mismatch"
    );
    let seals = c::F_SEAL_WRITE | c::F_SEAL_SHRINK | c::F_SEAL_GROW | c::F_SEAL_SEAL;
    // SAFETY: image owns fd and F_ADD_SEALS takes one int argument.
    if unsafe { c::fcntl(fd, c::F_ADD_SEALS, seals) } < 0 {
        return Err(io::Error::last_os_error().into());
    }
    Ok(image)
}

fn filter() -> Vec<c::sock_filter> {
    // Classic BPF over struct seccomp_data. Verify AUDIT_ARCH_X86_64, then
    // compare the full syscall number (including the x32 bit). No clone, socket,
    // ptrace, signal delivery to peers, mount, namespace, or async I/O APIs.
    let ins = |code, jf, k| c::sock_filter { code, jt: 0, jf, k };
    let mut code = vec![
        ins(0x20, 0, 4),
        c::sock_filter {
            code: 0x15,
            jt: 1,
            jf: 0,
            k: 0xc000003e,
        },
        ins(0x06, 0, c::SECCOMP_RET_KILL_PROCESS),
        ins(0x20, 0, 0),
    ];
    for nr in [
        c::SYS_read,
        c::SYS_readv,
        c::SYS_pread64,
        c::SYS_write,
        c::SYS_writev,
        c::SYS_close,
        c::SYS_openat,
        c::SYS_open,
        c::SYS_lseek,
        c::SYS_access,
        c::SYS_faccessat,
        c::SYS_fstat,
        c::SYS_stat,
        c::SYS_newfstatat,
        c::SYS_lstat,
        c::SYS_readlink,
        c::SYS_readlinkat,
        c::SYS_statx,
        c::SYS_getdents64,
        c::SYS_getcwd,
        c::SYS_mmap,
        c::SYS_mprotect,
        c::SYS_munmap,
        c::SYS_mremap,
        c::SYS_brk,
        c::SYS_madvise,
        c::SYS_arch_prctl,
        c::SYS_set_tid_address,
        c::SYS_set_robust_list,
        c::SYS_rseq,
        c::SYS_futex,
        c::SYS_clock_gettime,
        c::SYS_gettimeofday,
        c::SYS_getrandom,
        c::SYS_getpid,
        c::SYS_gettid,
        c::SYS_getuid,
        c::SYS_geteuid,
        c::SYS_getgid,
        c::SYS_getegid,
        c::SYS_sigaltstack,
        c::SYS_rt_sigaction,
        c::SYS_rt_sigprocmask,
        c::SYS_rt_sigreturn,
        c::SYS_sched_getaffinity,
        c::SYS_sched_yield,
        c::SYS_poll,
        c::SYS_ppoll,
        c::SYS_nanosleep,
        c::SYS_clock_nanosleep,
        c::SYS_execveat,
        c::SYS_exit,
        c::SYS_exit_group,
    ] {
        code.push(ins(0x15, 1, nr as u32));
        code.push(ins(0x06, 0, c::SECCOMP_RET_ALLOW));
    }
    code.push(ins(0x06, 0, c::SECCOMP_RET_ERRNO | c::EPERM as u32));
    code
}

pub(super) fn command(x: &Execution) -> Result<ChildCommand> {
    let image = pinned(&x.spec)?;
    let prompt = CString::new(x.spec.prompt.as_bytes())?;
    let cwd = CString::new(x.worktree.as_os_str().as_bytes())?;
    let cpu = x.spec.limits["cpu_seconds"]
        .as_u64()
        .context("Missing CPU limit")?;
    let memory = x.spec.limits["memory_mib"]
        .as_u64()
        .context("Missing memory limit")?
        * 1024
        * 1024;
    let filters = filter();
    let parent = std::process::id() as c::pid_t;
    // The normal exec path must be unreachable. pre_exec either replaces the
    // child with the sealed executable or reports a setup error via Rust's pipe.
    let mut cmd = ChildCommand::new("/.engram-no-fallback");
    // SAFETY: after fork only raw system calls, stack locals and preallocated
    // captures are used. No logging, allocation, mutexes or unwinding.
    unsafe {
        cmd.as_std_mut().pre_exec(move || {
            macro_rules! check {
                ($expr:expr) => {
                    if $expr < 0 {
                        return Err(io::Error::last_os_error());
                    }
                };
            }
            check!(c::prctl(c::PR_SET_PDEATHSIG, c::SIGKILL, 0, 0, 0));
            if c::getppid() != parent {
                return Err(io::Error::from_raw_os_error(c::ESRCH));
            }
            check!(c::prctl(c::PR_SET_NO_NEW_PRIVS, 1, 0, 0, 0));
            check!(c::syscall(
                c::SYS_close_range,
                3u32,
                u32::MAX,
                c::CLOSE_RANGE_CLOEXEC
            ));
            check!(c::unshare(
                c::CLONE_NEWUSER
                    | c::CLONE_NEWNS
                    | c::CLONE_NEWNET
                    | c::CLONE_NEWIPC
                    | c::CLONE_NEWUTS
            ));
            let root = c"/".as_ptr();
            let dot = c".".as_ptr();
            check!(c::mount(
                null(),
                root,
                null(),
                c::MS_REC | c::MS_PRIVATE,
                null()
            ));
            check!(c::mount(dot, dot, null(), c::MS_BIND, null()));
            check!(c::chdir(cwd.as_ptr()));
            check!(c::mount(
                null(),
                dot,
                null(),
                c::MS_BIND
                    | c::MS_REMOUNT
                    | c::MS_RDONLY
                    | c::MS_NOSUID
                    | c::MS_NODEV
                    | c::MS_NOEXEC,
                null()
            ));
            check!(c::chroot(dot));
            check!(c::chdir(root));
            for (resource, value) in [
                (c::RLIMIT_CORE, 0),
                (c::RLIMIT_FSIZE, 0),
                (c::RLIMIT_NOFILE, 64),
                (c::RLIMIT_CPU, cpu),
                (c::RLIMIT_AS, memory),
            ] {
                check!(c::setrlimit(
                    resource,
                    &c::rlimit {
                        rlim_cur: value,
                        rlim_max: value
                    }
                ));
            }
            let prog = c::sock_fprog {
                len: filters.len() as u16,
                filter: filters.as_ptr().cast_mut(),
            };
            check!(c::prctl(
                c::PR_SET_SECCOMP,
                c::SECCOMP_MODE_FILTER,
                &prog,
                0,
                0
            ));
            // Negative probes for the active syscall policy and read-only mount.
            if c::syscall(c::SYS_getppid) != -1
                || c::access(c"/README.md".as_ptr(), c::R_OK) != 0
                || c::access(c"/README.md".as_ptr(), c::W_OK) == 0
            {
                return Err(io::Error::from_raw_os_error(c::EPERM));
            }
            let argv = [c"claude".as_ptr(), c"-p".as_ptr(), prompt.as_ptr(), null()];
            let envp = [null::<c_char>()];
            c::syscall(
                c::SYS_execveat,
                image.as_raw_fd(),
                c"".as_ptr(),
                argv.as_ptr(),
                envp.as_ptr(),
                c::AT_EMPTY_PATH,
            );
            Err(io::Error::last_os_error())
        });
    }
    Ok(cmd)
}
