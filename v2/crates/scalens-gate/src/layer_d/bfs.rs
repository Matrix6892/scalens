use serde_json::{Value, json};
use std::{
    collections::{HashMap, VecDeque},
    fmt::Debug,
    hash::Hash,
};

pub(super) type Edge<S> = (String, S);

#[allow(
    clippy::indexing_slicing,
    reason = "queue and parent indices originate from nodes.len before insertion"
)]
pub(super) fn bfs<S: Clone + Debug + Eq + Hash>(
    initial: S,
    edges: impl Fn(&S) -> Vec<Edge<S>>,
    invariant: impl Fn(&S, &str, &S) -> Result<(), &'static str>,
) -> Value {
    let mut seen = HashMap::from([(initial.clone(), 0)]);
    let mut nodes = vec![(initial, None::<(usize, String)>)];
    let mut open = VecDeque::from([0]);
    let mut transitions = 0;
    let mut explored = 0;
    while let Some(index) = open.pop_front() {
        explored += 1;
        for (action, next) in edges(&nodes[index].0) {
            transitions += 1;
            if let Err(reason) = invariant(&nodes[index].0, &action, &next) {
                let mut trace = vec![action];
                let mut current = index;
                while let Some((parent, action)) = &nodes[current].1 {
                    trace.push(action.clone());
                    current = *parent;
                }
                trace.reverse();
                return json!({"states_explored":explored,"transitions_explored":transitions,
                    "violation":reason,"shortest_trace":trace,
                    "before":format!("{:?}",nodes[index].0),"after":format!("{next:?}")});
            }
            let new = nodes.len();
            if let std::collections::hash_map::Entry::Vacant(entry) = seen.entry(next.clone()) {
                entry.insert(new);
                open.push_back(new);
                nodes.push((next, Some((index, action))));
            }
        }
    }
    json!({"states_explored":explored,"transitions_explored":transitions})
}
