//! One read-only FD0 FIFO frame with a single monotonic deadline.

use std::os::fd::AsFd;

/// Read at most two bytes from a nonblocking FIFO with one kernel deadline.
/// Returning the mode (rather than a release token) also permits isolated
/// protocol tests without a way to construct authority from another FD.
pub(super) fn read_mode_from(
    fd: impl AsFd,
    timeout: std::time::Duration,
) -> Result<super::ReleaseMode, String> {
    let fd = fd.as_fd();
    let metadata = rustix::fs::fstat(fd).map_err(|_| "offline evaluator FD0 unavailable")?;
    if !rustix::fs::FileType::from_raw_mode(metadata.st_mode).is_fifo() {
        return Err("offline evaluator FD0 is not a FIFO".to_string());
    }
    let flags = rustix::fs::fcntl_getfl(fd).map_err(|_| "offline evaluator FD0 unavailable")?;
    if flags & rustix::fs::OFlags::ACCMODE != rustix::fs::OFlags::RDONLY {
        return Err("offline evaluator FD0 is not read-only".to_string());
    }
    rustix::fs::fcntl_setfl(fd, flags | rustix::fs::OFlags::NONBLOCK)
        .map_err(|_| "offline evaluator FD0 nonblocking setup failed")?;
    let timer = arm_timer(timeout)?;
    let first = read_byte(fd, &timer)?;
    let second = read_byte(fd, &timer)?;
    if second.is_some() {
        return Err("offline evaluator FD0 frame has extra bytes".to_string());
    }
    // The timer also wins if it expires while the EOF read is completing.
    check_timer(&timer)?;
    if first == Some(0x01) {
        Ok(super::ReleaseMode::Offline)
    } else if first == Some(0x02) {
        Ok(super::ReleaseMode::SourceIdentity)
    } else {
        Err("offline evaluator FD0 frame invalid".to_string())
    }
}

pub(super) fn arm_timer(timeout: std::time::Duration) -> Result<rustix::fd::OwnedFd, String> {
    if timeout.is_zero() {
        return Err("offline evaluator FD0 frame deadline exceeded".to_string());
    }
    let value = rustix::event::Timespec::try_from(timeout)
        .map_err(|_| "offline evaluator FD0 deadline unavailable")?;
    let timer = rustix::time::timerfd_create(
        rustix::time::TimerfdClockId::Monotonic,
        rustix::time::TimerfdFlags::CLOEXEC | rustix::time::TimerfdFlags::NONBLOCK,
    )
    .map_err(|_| "offline evaluator FD0 deadline unavailable")?;
    rustix::time::timerfd_settime(
        &timer,
        rustix::time::TimerfdTimerFlags::empty(),
        &rustix::time::Itimerspec {
            it_interval: rustix::event::Timespec {
                tv_sec: 0,
                tv_nsec: 0,
            },
            it_value: value,
        },
    )
    .map_err(|_| "offline evaluator FD0 deadline unavailable")?;
    Ok(timer)
}

fn timer_revents(events: rustix::event::PollFlags) -> Result<(), String> {
    if events.contains(rustix::event::PollFlags::IN) {
        return Err("offline evaluator FD0 frame deadline exceeded".to_string());
    }
    if !events.is_empty() {
        return Err("offline evaluator FD0 timer failed".to_string());
    }
    Ok(())
}

pub(super) fn check_timer(timer: impl AsFd) -> Result<(), String> {
    let mut ready = [rustix::event::PollFd::from_borrowed_fd(
        timer.as_fd(),
        rustix::event::PollFlags::IN,
    )];
    let immediate = rustix::event::Timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    loop {
        match rustix::event::poll(&mut ready, Some(&immediate)) {
            Ok(_) => return timer_revents(ready[0].revents()),
            Err(rustix::io::Errno::INTR) => continue,
            Err(_) => return Err("offline evaluator FD0 poll failed".to_string()),
        }
    }
}

pub(super) fn read_byte(fd: impl AsFd, timer: impl AsFd) -> Result<Option<u8>, String> {
    let mut byte = [0_u8; 1];
    loop {
        let mut ready = [
            rustix::event::PollFd::from_borrowed_fd(fd.as_fd(), rustix::event::PollFlags::IN),
            rustix::event::PollFd::from_borrowed_fd(timer.as_fd(), rustix::event::PollFlags::IN),
        ];
        match rustix::event::poll(&mut ready, None) {
            Ok(_) => {}
            Err(rustix::io::Errno::INTR) => continue,
            Err(_) => return Err("offline evaluator FD0 poll failed".to_string()),
        }
        timer_revents(ready[1].revents())?;
        let events = ready[0].revents();
        if events.intersects(rustix::event::PollFlags::ERR | rustix::event::PollFlags::NVAL) {
            return Err("offline evaluator FD0 poll failed".to_string());
        }
        if !events.intersects(rustix::event::PollFlags::IN | rustix::event::PollFlags::HUP) {
            continue;
        }
        match rustix::io::read(fd.as_fd(), &mut byte) {
            Ok(0) => return Ok(None),
            Ok(1) => return Ok(Some(byte[0])),
            Ok(_) => return Err("offline evaluator FD0 read failed".to_string()),
            Err(rustix::io::Errno::AGAIN | rustix::io::Errno::INTR) => continue,
            Err(_) => return Err("offline evaluator FD0 read failed".to_string()),
        }
    }
}
