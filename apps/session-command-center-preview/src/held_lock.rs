//! An advisory file lock that is released explicitly.
//!
//! A flock belongs to the open file description, and a `fork` from any other
//! thread (a Git, Cargo or sandbox child) briefly duplicates every descriptor
//! until its `exec`. Closing our descriptor then leaves the lock held by that
//! child, and the next non-blocking attempt reports the state as busy. An
//! explicit unlock releases the description's lock at once, so a finished
//! critical section is never observed as held.

use std::fs::File;

/// A held lock on `File`, unlocked when dropped.
#[derive(Debug)]
pub struct HeldLock(File);

impl HeldLock {
    /// Take ownership of a file whose lock the caller already acquired.
    pub fn new(file: File) -> Self {
        Self(file)
    }

    /// The locked file, for a caller that upgrades or inspects it.
    pub fn file(&self) -> &File {
        &self.0
    }
}

impl Drop for HeldLock {
    fn drop(&mut self) {
        let _ = fs2::FileExt::unlock(&self.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fs2::FileExt;
    use std::fs::OpenOptions;

    fn open(path: &std::path::Path) -> File {
        OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(path)
            .expect("lock file")
    }

    // A duplicated descriptor stands in for a child forked by another thread:
    // it shares the open file description until that child calls exec.
    #[test]
    fn a_closed_descriptor_leaves_the_lock_to_a_duplicate_but_unlock_releases_it() {
        let dir = tempfile::tempdir().expect("tempdir");
        let path = dir.path().join("state.lock");

        let closed = open(&path);
        closed.try_lock_exclusive().expect("first holder");
        let inherited = closed.try_clone().expect("inherited descriptor");
        drop(closed);
        assert!(
            open(&path).try_lock_exclusive().is_err(),
            "closing alone leaves the lock held through the duplicate"
        );
        // Closing the duplicate too would race with children forked by
        // concurrent tests; release it the way HeldLock does.
        inherited.unlock().expect("release the duplicate");
        drop(inherited);

        let held = open(&path);
        held.try_lock_exclusive().expect("second holder");
        let inherited = held.try_clone().expect("inherited descriptor");
        drop(HeldLock::new(held));
        open(&path)
            .try_lock_exclusive()
            .expect("an explicit unlock releases it despite the duplicate");
        drop(inherited);
    }
}
