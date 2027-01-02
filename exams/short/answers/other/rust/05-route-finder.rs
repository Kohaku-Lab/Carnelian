use std::cmp::Reverse;
use std::collections::{BTreeMap, BinaryHeap, HashMap, HashSet};
use std::io;

struct Edge {
    weight: i64,
    blocked: bool,
}

#[derive(Default)]
struct Station<'a> {
    closed: bool,
    outgoing: BTreeMap<&'a str, Edge>,
}

type Network<'a> = HashMap<&'a str, Station<'a>>;
type Distances<'a> = HashMap<&'a str, i64>;

fn distances<'a>(graph: &Network<'a>, src: &'a str, budget: i64) -> Distances<'a> {
    let mut best = HashMap::new();
    if graph[src].closed {
        return best;
    }
    let mut queue = BinaryHeap::new();
    best.insert(src, 0_i64);
    queue.push(Reverse((0_i64, src)));
    while let Some(Reverse((cost, u))) = queue.pop() {
        if best[u] != cost {
            continue;
        }
        for (&v, edge) in &graph[u].outgoing {
            if edge.blocked || graph[v].closed || edge.weight > budget - cost {
                continue;
            }
            let candidate = cost + edge.weight;
            if best.get(v).is_none_or(|&old| candidate < old) {
                best.insert(v, candidate);
                queue.push(Reverse((candidate, v)));
            }
        }
    }
    best
}

fn route<'a>(graph: &Network<'a>, src: &'a str, dst: &'a str) {
    let best = distances(graph, src, i64::MAX);
    let Some(&cost) = best.get(dst) else {
        println!("NO ROUTE {src} -> {dst}");
        return;
    };

    // Ordered DFS on shortest-path edges breaks ties even in zero-cost cycles.
    let mut seen = HashSet::new();
    let mut path = Vec::new();
    let mut stack = vec![(src, 0)];
    while let Some((u, depth)) = stack.pop() {
        if !seen.insert(u) {
            continue;
        }
        path.truncate(depth);
        path.push(u);
        if u == dst {
            println!("ROUTE {src} -> {dst}: cost={cost} path={}", path.join(" -> "));
            return;
        }
        for (&v, edge) in graph[u].outgoing.iter().rev() {
            if edge.blocked || seen.contains(v) {
                continue;
            }
            if let Some(&d) = best.get(v) {
                if d <= cost && d - best[u] == edge.weight {
                    stack.push((v, depth + 1));
                }
            }
        }
    }
}

fn reachable<'a>(graph: &Network<'a>, src: &'a str, budget: i64) {
    let mut stops: Vec<_> = distances(graph, src, budget).into_iter()
        .filter(|&(name, _)| name != src)
        .map(|(name, cost)| (cost, name))
        .collect();
    stops.sort_unstable();
    print!("REACHABLE {src} (<={budget}): ");
    if stops.is_empty() {
        println!("NONE");
    } else {
        let labels: Vec<_> = stops.iter().map(|(c, n)| format!("{n}({c})")).collect();
        println!("{}", labels.join(", "));
    }
}

fn process<'a>(graph: &mut Network<'a>, args: &[&'a str]) -> Result<(), String> {
    let u = args[1];
    match args[0] {
        "EDGE" => {
            let v = args[2];
            let weight: i64 = args[3].parse().unwrap();
            if weight < 0 {
                return Err("negative weight".into());
            }
            graph.entry(v).or_default();
            graph.entry(u).or_default().outgoing.insert(v, Edge { weight, blocked: false });
        }
        "BLOCK" | "UNBLOCK" => {
            let v = args[2];
            let edge = graph.get_mut(u).and_then(|s| s.outgoing.get_mut(v))
                .ok_or_else(|| format!("unknown edge {u} -> {v}"))?;
            edge.blocked = args[0] == "BLOCK";
        }
        _ if !graph.contains_key(u) => return Err(format!("unknown node {u}")),
        "CLOSE" | "OPEN" => graph.get_mut(u).unwrap().closed = args[0] == "CLOSE",
        "ROUTE" => {
            let v = args[2];
            if !graph.contains_key(v) {
                return Err(format!("unknown node {v}"));
            }
            route(graph, u, v);
        }
        "REACHABLE" => {
            let budget = args[2].parse().unwrap();
            if budget < 0 {
                return Err("negative budget".into());
            }
            reachable(graph, u, budget);
        }
        _ => unreachable!(),
    }
    Ok(())
}

fn main() -> io::Result<()> {
    let input = io::read_to_string(io::stdin())?;
    let mut graph = Network::new();
    for line in input.lines().map(str::trim) {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let args: Vec<_> = line.split_whitespace().collect();
        if let Err(e) = process(&mut graph, &args) {
            println!("ERROR: {e}");
        }
    }
    Ok(())
}
