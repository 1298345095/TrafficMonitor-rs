//! Offline file-signature observations, associated with exact process lifetimes.
//! The UI only exchanges owned messages; file I/O and trust checks stay on one worker.
use crate::localization as l10n;
use crate::process_monitor::ProcessIdentity;
use std::{
    collections::{BTreeMap, BTreeSet},
    io,
    path::{Path, PathBuf},
    sync::mpsc::{self, Receiver, SyncSender},
    thread,
    time::{Duration, Instant},
};
mod native;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SignatureResult {
    Pending,
    Verified {
        publisher: String,
        microsoft: bool,
        catalog: bool,
    },
    Unsigned,
    Invalid {
        operation: String,
        status: i32,
    },
    Unavailable {
        operation: String,
        status: Option<i32>,
    },
}
impl SignatureResult {
    #[must_use]
    pub fn text(&self) -> String {
        match self {
            Self::Pending => l10n::text("ui.pending").into(),
            Self::Verified {
                publisher,
                microsoft,
                ..
            } => l10n::format(
                "ui.label_value",
                &[
                    l10n::text(if *microsoft {
                        "ui.system_program_offline_signature"
                    } else {
                        "ui.third_party_program_offline_signature"
                    }),
                    publisher,
                ],
            ),
            Self::Unsigned => l10n::text("ui.unsigned").into(),
            Self::Invalid { operation, status } => l10n::format(
                "ui.invalid_signature_0x",
                &[
                    operation,
                    &format!("{:08X}", u32::from_ne_bytes(status.to_ne_bytes())),
                ],
            ),
            Self::Unavailable { operation, status } => l10n::format(
                "ui.cannot_verify",
                &[
                    operation,
                    &status.map_or_else(String::new, |code| {
                        format!(" (0x{:08X})", u32::from_ne_bytes(code.to_ne_bytes()))
                    }),
                ],
            ),
        }
    }
}

/// A collapsed row describes every member; a known first member cannot stand for the group.
#[must_use]
pub fn signature_group_text(results: &[SignatureResult]) -> String {
    let Some(first) = results.first() else {
        return l10n::text("ui.cannot_verify_process_or_path_unavailable").into();
    };
    if results.iter().all(|result| result == first) {
        return first.text();
    }
    if results.iter().any(|result| {
        matches!(
            result,
            SignatureResult::Pending | SignatureResult::Unavailable { .. }
        )
    }) {
        l10n::text("ui.pending_cannot_verify_not_all_confirmed").into()
    } else {
        l10n::text("ui.mixed_signature_categories_expand_to_inspect").into()
    }
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct SignatureTarget {
    pub identity: ProcessIdentity,
    /// Supplied by the lifetime-checked connection/path snapshot, never an executable basename.
    pub path: PathBuf,
}
const MAX_TARGETS: usize = 512;
const RECHECK: Duration = Duration::from_secs(3);
struct Entry {
    result: SignatureResult,
    requested: Instant,
}
type Reply = (SignatureTarget, SignatureResult);
pub struct ProcessSignatureCache {
    requests: SyncSender<SignatureTarget>,
    replies: Receiver<Reply>,
    current: BTreeSet<SignatureTarget>,
    pending: BTreeSet<SignatureTarget>,
    entries: BTreeMap<SignatureTarget, Entry>,
}
impl ProcessSignatureCache {
    /// # Errors
    /// Reports failure to start the sole worker. Dropping the cache never joins native trust I/O.
    pub fn start() -> io::Result<Self> {
        let mut files = native::FileSignatures::default();
        Self::with_verifier(move |path| files.verify(path))
    }
    /// The file-observation seam, also used by deterministic background/lifecycle tests.
    /// # Errors
    /// Reports worker thread creation failure.
    pub fn with_verifier(
        mut verify: impl FnMut(&Path) -> SignatureResult + Send + 'static,
    ) -> io::Result<Self> {
        let (requests, input) = mpsc::sync_channel::<SignatureTarget>(16);
        let (output, replies) = mpsc::sync_channel(16);
        thread::Builder::new()
            .name("process-signatures".into())
            .spawn(move || {
                while let Ok(target) = input.recv() {
                    let result = verify(&target.path);
                    if output.send((target, result)).is_err() {
                        break;
                    }
                }
            })?;
        Ok(Self {
            requests,
            replies,
            current: BTreeSet::new(),
            pending: BTreeSet::new(),
            entries: BTreeMap::new(),
        })
    }
    /// Reconciles visible model members without waiting, opening files, or issuing trust calls.
    pub fn refresh(&mut self, targets: &[SignatureTarget], now: Instant) {
        let unique: BTreeSet<_> = targets
            .iter()
            .filter(|t| t.identity.started_at_100ns.is_some())
            .cloned()
            .collect();
        self.current = unique.into_iter().take(MAX_TARGETS).collect();
        self.entries
            .retain(|target, _| self.current.contains(target));
        self.poll();
        let mut due: Vec<_> = self
            .current
            .iter()
            .filter(|target| {
                !self.pending.contains(*target)
                    && self.entries.get(*target).is_none_or(|entry| {
                        now.saturating_duration_since(entry.requested) >= RECHECK
                    })
            })
            .cloned()
            .collect();
        // Unobserved members come first; oldest observations precede a repeated early row.
        due.sort_by_key(|target| self.entries.get(target).map(|entry| entry.requested));
        for target in due {
            if self.requests.try_send(target.clone()).is_ok() {
                self.pending.insert(target.clone());
                self.entries
                    .entry(target)
                    .or_insert(Entry {
                        result: SignatureResult::Pending,
                        requested: now,
                    })
                    .requested = now;
            }
        }
    }
    pub fn poll(&mut self) {
        while let Ok((target, result)) = self.replies.try_recv() {
            self.pending.remove(&target);
            if self.current.contains(&target) {
                if let Some(entry) = self.entries.get_mut(&target) {
                    entry.result = result;
                }
            }
        }
    }
    /// True while a background observation is outstanding; cached display may remain until reply.
    #[must_use]
    pub fn is_checking(&self, target: &SignatureTarget) -> bool {
        self.pending.contains(target)
    }
    #[must_use]
    pub fn result(&self, target: &SignatureTarget) -> SignatureResult {
        if !self.current.contains(target) {
            return SignatureResult::Unavailable {
                operation: "process/path no longer current".into(),
                status: None,
            };
        }
        self.entries
            .get(target)
            .map_or(SignatureResult::Pending, |entry| entry.result.clone())
    }
}
