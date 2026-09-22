//! Cooperative shutdown: a cloneable handle that any task can trigger once with a
//! reason (Ctrl-C, credit budget, or a fatal configuration error such as a rejected API
//! key) and that every task can await. A fatal reason makes the process exit 2 after the
//! final reports; every other reason exits 0.

use std::sync::Arc;

use tokio::sync::watch;

/// Why the process is stopping.
#[derive(Clone, Debug)]
pub struct Reason {
    pub text: String,
    /// An unrecoverable configuration error: exit 2 instead of 0.
    pub fatal: bool,
}

#[derive(Clone)]
pub struct Shutdown {
    tx: Arc<watch::Sender<Option<Reason>>>,
    rx: watch::Receiver<Option<Reason>>,
}

impl Default for Shutdown {
    fn default() -> Self {
        Self::new()
    }
}

impl Shutdown {
    pub fn new() -> Self {
        let (tx, rx) = watch::channel(None);
        Self {
            tx: Arc::new(tx),
            rx,
        }
    }

    /// Triggers a normal shutdown (exit 0); the first reason wins.
    pub fn trigger(&self, reason: impl Into<String>) {
        self.set(Reason {
            text: reason.into(),
            fatal: false,
        });
    }

    /// Triggers a shutdown for an unrecoverable configuration error (exit 2).
    pub fn trigger_fatal(&self, reason: impl Into<String>) {
        self.set(Reason {
            text: reason.into(),
            fatal: true,
        });
    }

    fn set(&self, reason: Reason) {
        self.tx.send_if_modified(|v| {
            if v.is_none() {
                *v = Some(reason);
                true
            } else {
                false
            }
        });
    }

    pub fn is_triggered(&self) -> bool {
        self.rx.borrow().is_some()
    }

    pub fn is_fatal(&self) -> bool {
        self.rx.borrow().as_ref().is_some_and(|r| r.fatal)
    }

    pub fn reason(&self) -> Option<String> {
        self.rx.borrow().as_ref().map(|r| r.text.clone())
    }

    /// Resolves once the shutdown has been triggered.
    pub async fn wait(&self) {
        let mut rx = self.rx.clone();
        // `wait_for` only errs when the sender is gone, which cannot happen while `self` holds it.
        let _ = rx.wait_for(|v| v.is_some()).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn first_reason_wins_and_fatal_is_kept() {
        let s = Shutdown::new();
        assert!(!s.is_triggered() && !s.is_fatal());
        s.trigger_fatal("bad key");
        s.trigger("Ctrl-C");
        assert!(s.is_triggered() && s.is_fatal());
        assert_eq!(s.reason().as_deref(), Some("bad key"));
        let n = Shutdown::new();
        n.trigger("Ctrl-C");
        n.trigger_fatal("late");
        assert!(!n.is_fatal());
        assert_eq!(n.reason().as_deref(), Some("Ctrl-C"));
    }
}
