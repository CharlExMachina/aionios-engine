use std::ffi::{CStr, c_int, c_void};
use std::fs::File;
use std::io::{self, Write as _};
use std::os::fd::IntoRawFd;
use std::sync::atomic::{AtomicI32, AtomicPtr, AtomicU64, Ordering};

const EMPTIED_AFTER: u64 = 192 * 1024;

type Write = unsafe extern "C" fn(c_int, *const c_void, usize) -> isize;
type Writev = unsafe extern "C" fn(c_int, *const libc::iovec, c_int) -> isize;

static WRITE: AtomicPtr<c_void> = AtomicPtr::new(std::ptr::null_mut());
static WRITEV: AtomicPtr<c_void> = AtomicPtr::new(std::ptr::null_mut());
pub(super) static STDERR: Mirror = Mirror::new(EMPTIED_AFTER);

pub(super) struct Mirror {
    log: AtomicI32,
    body: AtomicU64,
    copied: AtomicU64,
    cut: AtomicU64,
    marked: AtomicU64,
    emptied_after: u64,
}

impl Mirror {
    pub(super) const fn new(emptied_after: u64) -> Mirror {
        Mirror {
            log: AtomicI32::new(-1),
            body: AtomicU64::new(0),
            copied: AtomicU64::new(0),
            cut: AtomicU64::new(0),
            marked: AtomicU64::new(0),
            emptied_after,
        }
    }

    pub(super) fn arm(&self, log: &File) -> io::Result<()> {
        let body = log.metadata()?.len();
        let kept = log.try_clone()?.into_raw_fd();
        self.body.store(body, Ordering::Relaxed);
        self.log.store(kept, Ordering::Release);
        Ok(())
    }

    pub(super) fn copied(&self) -> u64 {
        self.copied.load(Ordering::Relaxed)
    }

    pub(super) fn copy<'a>(&self, parts: impl IntoIterator<Item = &'a [u8]>, len: usize) {
        let log = self.log.load(Ordering::Acquire);
        if log < 0 {
            return;
        }
        let errno = errno();
        let len = len as u64;
        let before = self.copied.fetch_add(len, Ordering::Relaxed);
        if before / self.emptied_after != (before + len) / self.emptied_after {
            self.empty(log);
        }
        for part in parts {
            append(log, part);
        }
        set_errno(errno);
    }

    fn empty(&self, log: c_int) {
        let body = self.body.load(Ordering::Relaxed);
        let mut found = unsafe { std::mem::zeroed::<libc::stat>() };
        if unsafe { libc::fstat(log, &mut found) } != 0 {
            return;
        }
        let marked = self.marked.load(Ordering::Relaxed);
        let Some(dropped) = u64::try_from(found.st_size)
            .ok()
            .and_then(|size| size.checked_sub(body + marked))
            .filter(|&dropped| dropped > 0)
        else {
            return;
        };
        if unsafe { libc::ftruncate(log, body as libc::off_t) } != 0 {
            return;
        }
        let cut = self.cut.fetch_add(dropped, Ordering::Relaxed) + dropped;
        let mut line = [0u8; 40];
        let mut marker = io::Cursor::new(&mut line[..]);
        let _ = writeln!(marker, "[{cut} bytes cut]");
        let len = marker.position() as usize;
        self.marked.store(len as u64, Ordering::Relaxed);
        append(log, &line[..len]);
    }
}

pub(super) fn resolve() {
    real_write();
    real_writev();
}

fn resolved(slot: &AtomicPtr<c_void>, name: &CStr) -> *mut c_void {
    let found = slot.load(Ordering::Acquire);
    if !found.is_null() {
        return found;
    }
    let found = unsafe { libc::dlsym(libc::RTLD_NEXT, name.as_ptr()) };
    slot.store(found, Ordering::Release);
    found
}

fn real_write() -> Write {
    let found = resolved(&WRITE, c"write");
    match unsafe { std::mem::transmute::<*mut c_void, Option<Write>>(found) } {
        Some(real) => real,
        None => std::process::abort(),
    }
}

fn real_writev() -> Writev {
    let found = resolved(&WRITEV, c"writev");
    match unsafe { std::mem::transmute::<*mut c_void, Option<Writev>>(found) } {
        Some(real) => real,
        None => std::process::abort(),
    }
}

fn errno() -> c_int {
    unsafe { *libc::__error() }
}

fn set_errno(errno: c_int) {
    unsafe { *libc::__error() = errno };
}

fn append(log: c_int, bytes: &[u8]) {
    unsafe { real_write()(log, bytes.as_ptr().cast(), bytes.len()) };
}

#[unsafe(no_mangle)]
unsafe extern "C" fn write(fd: c_int, bytes: *const c_void, len: usize) -> isize {
    let wrote = unsafe { real_write()(fd, bytes, len) };
    if fd == libc::STDERR_FILENO && wrote > 0 {
        let written = unsafe { std::slice::from_raw_parts(bytes.cast::<u8>(), wrote as usize) };
        STDERR.copy([written], written.len());
    }
    wrote
}

#[unsafe(no_mangle)]
unsafe extern "C" fn writev(fd: c_int, parts: *const libc::iovec, count: c_int) -> isize {
    let wrote = unsafe { real_writev()(fd, parts, count) };
    if fd == libc::STDERR_FILENO && wrote > 0 {
        let parts = unsafe { std::slice::from_raw_parts(parts, count as usize) };
        let mut left = wrote as usize;
        let written = parts
            .iter()
            .filter(|part| part.iov_len > 0)
            .map_while(|part| {
                let take = left.min(part.iov_len);
                left -= take;
                (take > 0).then(|| unsafe {
                    std::slice::from_raw_parts(part.iov_base.cast::<u8>(), take)
                })
            });
        STDERR.copy(written, wrote as usize);
    }
    wrote
}
