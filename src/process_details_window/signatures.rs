//! Signature lookup state produces text for a frame without owning native controls.
use super::State;
use std::{
    cell::RefCell,
    collections::{BTreeMap, BTreeSet},
};
use traffic_monitor_rs::{
    diagnostics::{Event, Level},
    process_details::ProcessDetailsRow,
    process_monitor::ProcessIdentity,
    process_signatures::{
        ProcessSignatureCache, SignatureResult, SignatureTarget, signature_group_text,
    },
};

pub(super) struct SignatureState {
    pub cache: RefCell<Option<ProcessSignatureCache>>,
    pub logged: RefCell<BTreeMap<SignatureTarget, SignatureResult>>,
}
impl Default for SignatureState {
    fn default() -> Self {
        Self {
            cache: RefCell::new(ProcessSignatureCache::start().ok()),
            logged: RefCell::new(BTreeMap::new()),
        }
    }
}
impl State {
    pub(super) fn signature_text(&self, rows: &[ProcessDetailsRow]) -> Vec<String> {
        let model = self.model.borrow();
        let members: Vec<Vec<_>> = rows.iter().map(|row| model.members(row)).collect();
        let target = |identity: &ProcessIdentity| {
            model
                .connection_details(identity)
                .and_then(|process| process.path.as_ref())
                .map(|path| SignatureTarget {
                    identity: identity.clone(),
                    path: path.into(),
                })
        };
        let targets: Vec<_> = members.iter().flatten().filter_map(target).collect();
        let mut cache = self.signatures.cache.borrow_mut();
        if let Some(cache) = cache.as_mut() {
            cache.refresh(&targets, std::time::Instant::now());
            self.log_signatures(cache, &targets);
        }
        members
            .iter()
            .map(|members| {
                let results: Vec<_> = members
                    .iter()
                    .map(|identity| {
                        target(identity)
                            .and_then(|target| cache.as_ref().map(|cache| cache.result(&target)))
                            .unwrap_or_else(|| SignatureResult::Unavailable {
                                operation: "进程身份、路径或验证线程不可用".into(),
                                status: None,
                            })
                    })
                    .collect();
                signature_group_text(&results)
            })
            .collect()
    }
    pub(super) fn log_signatures(
        &self,
        cache: &ProcessSignatureCache,
        targets: &[SignatureTarget],
    ) {
        let log = self.log.borrow();
        let Some(log) = log.as_ref() else {
            return;
        };
        let Ok(mut log) = log.try_borrow_mut() else {
            return;
        };
        let current: BTreeSet<_> = targets.iter().take(512).cloned().collect();
        let mut logged = self.signatures.logged.borrow_mut();
        logged.retain(|target, _| current.contains(target));
        for target in current {
            let signature = cache.result(&target);
            if matches!(signature, SignatureResult::Pending)
                || logged.get(&target) == Some(&signature)
            {
                continue;
            }
            let (category, operation, status, failed) = match &signature {
                SignatureResult::Verified {
                    microsoft: true, ..
                } => ("verified-microsoft", "verify", Some(0), false),
                SignatureResult::Verified { .. } => ("verified-other", "verify", Some(0), false),
                SignatureResult::Unsigned => ("unsigned", "verify", None, false),
                SignatureResult::Invalid { operation, status } => {
                    ("invalid", operation.as_str(), Some(*status), true)
                }
                SignatureResult::Unavailable { operation, status } => {
                    ("unavailable", operation.as_str(), *status, true)
                }
                SignatureResult::Pending => continue,
            };
            let details = format!(
                "pid={} born={:?} {}",
                target.identity.pid,
                target.identity.started_at_100ns,
                signature.text()
            );
            if log
                .record(Event {
                    level: if failed { Level::Warning } else { Level::Info },
                    module: "process-signatures",
                    operation,
                    result: category,
                    windows_error: status,
                    details: &details,
                })
                .is_ok()
            {
                logged.insert(target, signature);
            }
        }
    }
}
