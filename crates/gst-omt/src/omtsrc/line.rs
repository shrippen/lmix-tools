//! Between the thread that receives and the one that passes on. So the
//! arrival is measured when a frame arrives, however long a sink takes, and
//! libomt's few places are always free.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Condvar, Mutex};
use std::time::{Duration, Instant};

pub struct Line<T> {
    waiting: Mutex<VecDeque<(Instant, T)>>,
    filled: Condvar,
    /// Whoever waits longer goes: the way on is blocked.
    limit: Duration,
    dropped: AtomicU64,
}

impl<T> Line<T> {
    pub fn new(limit: Duration) -> Self {
        Self {
            waiting: Mutex::default(),
            filled: Condvar::new(),
            limit,
            dropped: AtomicU64::new(0),
        }
    }

    pub fn push(&self, item: T) {
        let now = Instant::now();
        let mut waiting = self.waiting.lock().unwrap();
        while waiting
            .front()
            .is_some_and(|(since, _)| now - *since > self.limit)
        {
            waiting.pop_front();
            self.dropped.fetch_add(1, Ordering::Relaxed);
        }
        waiting.push_back((now, item));
        self.filled.notify_one();
    }

    pub fn pop(&self, patience: Duration) -> Option<T> {
        let waiting = self.waiting.lock().unwrap();
        let (mut waiting, _) = self
            .filled
            .wait_timeout_while(waiting, patience, |waiting| waiting.is_empty())
            .unwrap();
        waiting.pop_front().map(|(_, item)| item)
    }

    pub fn dropped(&self) -> u64 {
        self.dropped.load(Ordering::Relaxed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_blocked_way_drops_and_the_oldest_first() {
        const LIMIT: Duration = Duration::from_millis(50);
        let line = Line::new(LIMIT);

        line.push(1);
        line.push(2);
        assert_eq!((line.pop(Duration::ZERO), line.dropped()), (Some(1), 0));

        std::thread::sleep(LIMIT * 2);
        line.push(3);
        assert_eq!((line.pop(Duration::ZERO), line.dropped()), (Some(3), 1));
        assert_eq!(line.pop(Duration::ZERO), None);
    }
}
