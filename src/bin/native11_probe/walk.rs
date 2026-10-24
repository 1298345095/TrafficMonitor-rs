//! Private bounded raw-tree iterator. The only production reader is the UIA MTA adapter.
use crate::model::{Event, Failure, Limits, Node, Stage, State};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    mpsc::SyncSender,
};
pub(super) trait Tree {
    type Element;
    fn properties(
        &self,
        node: &Self::Element,
        path: Vec<u16>,
        expected_pid: u32,
    ) -> Result<Option<Node>, i32>;
    fn first_child(&self, node: &Self::Element) -> Result<Option<Self::Element>, i32>;
    fn next_sibling(&self, node: &Self::Element) -> Result<Option<Self::Element>, i32>;
}
pub(super) fn walk<T: Tree>(
    tree: &T,
    root: T::Element,
    pid: u32,
    limits: Limits,
    sender: &SyncSender<Event>,
    cancel: &AtomicBool,
) {
    let mut pending = vec![(root, Vec::<u16>::new())];
    let mut visited = 0_u32;
    let mut external_nodes = 0;
    let mut cap = None;
    while let Some((node, path)) = pending.pop() {
        if cancel.load(Ordering::Acquire) {
            return;
        }
        if usize::try_from(visited).unwrap_or(usize::MAX) >= limits.max_nodes {
            cap = Some(State::NodeCap);
            break;
        }
        visited += 1;
        if sender.send(Event::Stage(Stage::Properties)).is_err() {
            return;
        }
        let descend = match tree.properties(&node, path.clone(), pid) {
            Ok(Some(properties)) => {
                if sender.send(Event::Node(properties)).is_err() {
                    return;
                }
                true
            }
            Ok(None) => {
                external_nodes += 1;
                false
            }
            Err(hresult) => {
                if sender
                    .send(Event::Error(Failure {
                        stage: Stage::Properties,
                        hresult,
                    }))
                    .is_err()
                {
                    return;
                }
                false
            }
        };
        if cancel.load(Ordering::Acquire) {
            return;
        }
        if usize::try_from(visited).unwrap_or(usize::MAX) >= limits.max_nodes {
            cap = Some(State::NodeCap);
            break;
        }
        if sender.send(Event::Stage(Stage::Walk)).is_err() {
            return;
        }
        // Never ask for siblings of the taskbar root: those would leave the authorized subtree.
        if !path.is_empty() {
            match tree.next_sibling(&node) {
                Ok(Some(sibling)) => {
                    let mut sibling_path = path.clone();
                    let last = sibling_path.last_mut().expect("non-root path");
                    let Some(next) = last.checked_add(1) else {
                        cap = Some(State::NodeCap);
                        break;
                    };
                    *last = next;
                    pending.push((sibling, sibling_path));
                }
                Ok(None) => {}
                Err(hresult) => {
                    if report_walk_error(sender, hresult).is_err() {
                        return;
                    }
                }
            }
        }
        if descend {
            if path.len() >= limits.max_depth {
                cap = Some(State::DepthCap);
                continue;
            }
            if cancel.load(Ordering::Acquire) {
                return;
            }
            match tree.first_child(&node) {
                Ok(Some(child)) => {
                    let mut child_path = path;
                    child_path.push(0);
                    pending.push((child, child_path));
                }
                Ok(None) => {}
                Err(hresult) => {
                    if report_walk_error(sender, hresult).is_err() {
                        return;
                    }
                }
            }
        }
    }
    let _ = sender.send(Event::Finished {
        visited,
        external_nodes,
        cap,
    });
}

fn report_walk_error(
    sender: &SyncSender<Event>,
    hresult: i32,
) -> Result<(), std::sync::mpsc::SendError<Event>> {
    sender.send(Event::Error(Failure {
        stage: Stage::Walk,
        hresult,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{self, Limits, Node, Rect, State};
    use std::sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    };
    struct Fixture {
        reads: Arc<AtomicUsize>,
    }
    impl Tree for Fixture {
        type Element = usize;
        fn properties(&self, node: &usize, path: Vec<u16>, _: u32) -> Result<Option<Node>, i32> {
            self.reads.fetch_add(1, Ordering::Relaxed);
            Ok(Some(Node {
                path,
                pid: 7,
                role: 50000,
                hwnd: 0,
                bounds: Rect {
                    left: i32::try_from(*node).unwrap(),
                    top: 100,
                    right: 200,
                    bottom: 140,
                },
                offscreen: false,
            }))
        }
        fn first_child(&self, node: &usize) -> Result<Option<usize>, i32> {
            Ok((*node == 0).then_some(1))
        }
        fn next_sibling(&self, node: &usize) -> Result<Option<usize>, i32> {
            assert_ne!(*node, 0, "never query siblings outside the taskbar root");
            Ok((*node < 1000).then_some(*node + 1))
        }
    }
    #[test]
    fn provider_cannot_expand_past_the_node_cap_or_walk_the_taskbar_roots_siblings() {
        let reads = Arc::new(AtomicUsize::new(0));
        let count = Arc::clone(&reads);
        let limits = Limits {
            max_nodes: 2,
            ..Limits::default()
        };
        let report = model::collect(limits, move |sender, cancel| {
            walk(&Fixture { reads }, 0, 7, limits, &sender, &cancel);
        })
        .unwrap();
        assert_eq!(report.state, State::NodeCap);
        assert_eq!(report.nodes.len(), 2);
        assert_eq!(count.load(Ordering::Relaxed), 2);
        assert_eq!(report.nodes[1].path, vec![0]);
        assert_eq!(report.visited, Some(2));
        assert_eq!(report.external_nodes, Some(0));
    }
}
