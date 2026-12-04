//! The order services start and stop in.
//!
//! `requires = ["b"]` on `a` means `a` needs `b`: starting `a` starts `b`
//! first, and stopping `b` stops `a` first. `after = ["b"]` only orders:
//! when both start together, `b` starts first (and, when both stop, `a`
//! stops first), but starting `a` does not start `b`.

use std::collections::{BTreeMap, BTreeSet};

/// The edges of one service.
#[derive(Debug, Clone, Default)]
pub struct Node {
    pub requires: Vec<String>,
    pub after: Vec<String>,
}

pub type Graph = BTreeMap<String, Node>;

/// `targets` and everything they require, transitively, in an order where
/// each service comes after what it requires and what it is `after`.
pub fn start_order(graph: &Graph, targets: &[String]) -> Result<Vec<String>, String> {
    let mut set = BTreeSet::new();
    let mut queue: Vec<String> = targets.to_vec();
    while let Some(name) = queue.pop() {
        if !set.insert(name.clone()) {
            continue;
        }
        let node = graph
            .get(&name)
            .ok_or_else(|| format!("no service named `{name}`"))?;
        for required in &node.requires {
            if !graph.contains_key(required) {
                return Err(format!(
                    "`{name}` requires `{required}`, which is not defined"
                ));
            }
            queue.push(required.clone());
        }
    }
    sort(graph, &set)
}

/// `targets` and every service that requires them, transitively.
pub fn dependents(graph: &Graph, targets: &[String]) -> BTreeSet<String> {
    let mut set: BTreeSet<String> = targets.iter().cloned().collect();
    loop {
        let more: Vec<String> = graph
            .iter()
            .filter(|(name, node)| {
                !set.contains(*name) && node.requires.iter().any(|r| set.contains(r))
            })
            .map(|(name, _)| name.clone())
            .collect();
        if more.is_empty() {
            return set;
        }
        set.extend(more);
    }
}

/// `set` in the order to stop it: the reverse of the start order. A cycle
/// cannot stop anything from stopping, so it is broken arbitrarily.
pub fn stop_order(graph: &Graph, set: &BTreeSet<String>) -> Vec<String> {
    let mut order = sort(graph, set).unwrap_or_else(|_| set.iter().cloned().collect());
    order.reverse();
    order
}

/// Topological sort of `set`, by `requires` and `after` edges within it;
/// ties in name order.
fn sort(graph: &Graph, set: &BTreeSet<String>) -> Result<Vec<String>, String> {
    #[derive(Clone, Copy, PartialEq)]
    enum Mark {
        Visiting,
        Done,
    }
    fn visit(
        name: &str,
        graph: &Graph,
        set: &BTreeSet<String>,
        marks: &mut BTreeMap<String, Mark>,
        path: &mut Vec<String>,
        order: &mut Vec<String>,
    ) -> Result<(), String> {
        match marks.get(name) {
            Some(Mark::Done) => return Ok(()),
            Some(Mark::Visiting) => {
                let start = path.iter().position(|n| n == name).unwrap_or(0);
                let mut cycle = path[start..].to_vec();
                cycle.push(name.to_string());
                return Err(format!("dependency cycle: {}", cycle.join(" -> ")));
            }
            None => {}
        }
        marks.insert(name.to_string(), Mark::Visiting);
        path.push(name.to_string());
        if let Some(node) = graph.get(name) {
            let mut before: Vec<&String> = node
                .requires
                .iter()
                .chain(&node.after)
                .filter(|n| set.contains(*n))
                .collect();
            before.sort();
            before.dedup();
            for other in before {
                visit(other, graph, set, marks, path, order)?;
            }
        }
        path.pop();
        marks.insert(name.to_string(), Mark::Done);
        order.push(name.to_string());
        Ok(())
    }

    let mut marks = BTreeMap::new();
    let mut order = Vec::new();
    for name in set {
        visit(name, graph, set, &mut marks, &mut Vec::new(), &mut order)?;
    }
    Ok(order)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn graph(edges: &[(&str, &[&str], &[&str])]) -> Graph {
        let strings = |list: &[&str]| list.iter().map(|s| s.to_string()).collect();
        edges
            .iter()
            .map(|(name, requires, after)| {
                (
                    name.to_string(),
                    Node {
                        requires: strings(requires),
                        after: strings(after),
                    },
                )
            })
            .collect()
    }

    fn names(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn requirements_start_first() {
        let g = graph(&[
            ("web", &["db", "cache"], &[]),
            ("db", &[], &[]),
            ("cache", &[], &["db"]),
            ("worker", &["db"], &["web"]),
            ("other", &[], &[]),
        ]);
        assert_eq!(
            start_order(&g, &names(&["web"])).unwrap(),
            ["db", "cache", "web"]
        );
        // `after` orders without pulling in: `web` is not started for `worker`.
        assert_eq!(
            start_order(&g, &names(&["worker"])).unwrap(),
            ["db", "worker"]
        );
        assert_eq!(
            start_order(&g, &names(&["worker", "web"])).unwrap(),
            ["db", "cache", "web", "worker"]
        );
        assert_eq!(
            start_order(&g, &names(&["nope"])).unwrap_err(),
            "no service named `nope`"
        );
    }

    #[test]
    fn dependents_stop_first() {
        let g = graph(&[
            ("web", &["db"], &[]),
            ("db", &[], &[]),
            ("api", &["web"], &[]),
            ("other", &[], &[]),
        ]);
        let set = dependents(&g, &names(&["db"]));
        assert_eq!(set.iter().collect::<Vec<_>>(), ["api", "db", "web"]);
        assert_eq!(stop_order(&g, &set), ["api", "web", "db"]);
    }

    #[test]
    fn missing_requirements_and_cycles_are_errors() {
        let g = graph(&[("a", &["b"], &[]), ("b", &["c"], &[]), ("c", &[], &["a"])]);
        assert_eq!(
            start_order(&g, &names(&["a"])).unwrap_err(),
            "dependency cycle: a -> b -> c -> a"
        );
        let g = graph(&[("a", &["ghost"], &[])]);
        assert_eq!(
            start_order(&g, &names(&["a"])).unwrap_err(),
            "`a` requires `ghost`, which is not defined"
        );
    }
}
