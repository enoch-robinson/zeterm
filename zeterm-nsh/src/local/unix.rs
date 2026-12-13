//! A blocking Unix PTY write can remain asleep even after the child has
//! been reaped. Use nonblocking duplicates of the master, not the portable
//! writer whose Drop also writes a newline and EOT.
use std::fs::File;
use std::io::{self, Read, Write};
use std::os::fd::BorrowedFd;

use portable_pty::MasterPty;
use rustix::event::{PollFd, PollFlags, Timespec, poll};

pub(super) struct Reader {
    master: File,
    stopped: io::PipeReader,
}

pub(super) fn streams(master: &dyn MasterPty) -> anyhow::Result<(Reader, File, io::PipeWriter)> {
    let raw = master
        .as_raw_fd()
        .ok_or_else(|| anyhow::anyhow!("missing PTY descriptor"))?;
    // SAFETY: portable-pty's UnixMasterPty owns this descriptor for the
    // lifetime of `master`. Only owned, close-on-exec duplicates escape.
    let fd = unsafe { BorrowedFd::borrow_raw(raw) }.try_clone_to_owned()?;
    rustix::io::ioctl_fionbio(&fd, true)?;
    let file = File::from(fd);
    // A different process can keep a slave descriptor alive after the shell
    // exits. Dropping the writer interrupts poll without an idle timer.
    let (stopped, wake) = io::pipe()?;
    Ok((
        Reader {
            master: file.try_clone()?,
            stopped,
        },
        file,
        wake,
    ))
}

impl Read for Reader {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        loop {
            let mut fds = [
                PollFd::new(&self.master, PollFlags::IN),
                PollFd::new(&self.stopped, PollFlags::IN),
            ];
            poll(&mut fds, None)?;
            if !fds[1].revents().is_empty() {
                return Ok(0);
            }
            match self.master.read(buf) {
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => continue,
                // Linux returns EIO on the master after the last slave closes.
                Err(e) if e.raw_os_error() == Some(rustix::io::Errno::IO.raw_os_error()) => {
                    return Ok(0);
                },
                result => return result,
            }
        }
    }
}

pub(super) fn write_input(
    writer: &mut File,
    mut data: &[u8],
    closed: impl Fn() -> bool,
) -> io::Result<()> {
    // Only wait with a deadline while there is pending data and the
    // kernel buffer is full. No timeout or polling for idle sessions.
    let timeout = Timespec {
        tv_sec: 0,
        tv_nsec: 50_000_000,
    };
    while !data.is_empty() && !closed() {
        match writer.write(data) {
            Ok(0) => return Err(io::ErrorKind::WriteZero.into()),
            Ok(n) => data = &data[n..],
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => {
                match poll(&mut [PollFd::new(writer, PollFlags::OUT)], Some(&timeout)) {
                    Ok(_) | Err(rustix::io::Errno::INTR) => {},
                    Err(e) => return Err(e.into()),
                }
            },
            Err(e) => return Err(e),
        }
    }
    Ok(())
}
