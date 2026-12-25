use rand::{Rng, SeedableRng};
use rand_chacha::ChaCha8Rng;
use std::cmp::Reverse;
use std::collections::{BTreeMap, HashSet};

const N: usize = 10_000;
const M: usize = 50_000;
const GROUP_SIZE: usize = 500;
const GRAPH_SEED: u64 = 3106;
const SAMPLE_SEED: u64 = 2026;
const SOURCES: usize = 128;
const TARGETS: usize = 128;
const REMOVED: usize = 20;
const UNREACHED: usize = usize::MAX;

type Arc = (usize, usize);

fn index(rng: &mut ChaCha8Rng, size: usize) -> usize {
    rng.gen_range(0..size as u32) as usize
}

fn generate(within_percent: Option<usize>, hub_weight: usize) -> HashSet<Arc> {
    let mut rng = ChaCha8Rng::seed_from_u64(GRAPH_SEED);
    let mut arcs = HashSet::with_capacity(M);
    while arcs.len() < M {
        let source = index(&mut rng, N);
        let destination = if let Some(within) = within_percent {
            let group = if index(&mut rng, 100) < within {
                source / GROUP_SIZE
            } else {
                index(&mut rng, N / GROUP_SIZE)
            };
            let ticket = index(&mut rng, GROUP_SIZE - 1 + hub_weight);
            let offset = if ticket < hub_weight {
                0
            } else {
                ticket - hub_weight + 1
            };
            group * GROUP_SIZE + offset
        } else {
            index(&mut rng, N)
        };
        if source != destination {
            arcs.insert((source, destination));
        }
    }
    arcs
}

fn project(arcs: &HashSet<Arc>) -> (Vec<Vec<usize>>, Vec<usize>) {
    let mut neighbors = vec![Vec::new(); N];
    let mut degrees = vec![0; N];
    for &(a, b) in arcs {
        neighbors[a].push(b);
        neighbors[b].push(a);
        degrees[a] += 1;
        degrees[b] += 1;
    }
    for row in &mut neighbors {
        row.sort_unstable();
        row.dedup();
    }
    (neighbors, degrees)
}

fn bfs(
    neighbors: &[Vec<usize>],
    root: usize,
    removed: &[bool],
    distance: &mut [usize],
) -> Vec<usize> {
    let mut queue = vec![root];
    distance[root] = 0;
    let mut next = 0;
    while next < queue.len() {
        let a = queue[next];
        next += 1;
        for &b in &neighbors[a] {
            if distance[b] == UNREACHED && !removed[b] {
                distance[b] = distance[a] + 1;
                queue.push(b);
            }
        }
    }
    queue
}

struct Diameter {
    upper: Vec<usize>,
    lower: usize,
    witness: (usize, usize),
}

impl Diameter {
    fn observe(&mut self, source: usize, reachable: &[usize], distance: &[usize]) {
        let farthest = reachable
            .iter()
            .copied()
            .max_by_key(|&v| (distance[v], Reverse(v)))
            .unwrap();
        let eccentricity = distance[farthest];
        for &v in reachable {
            self.upper[v] = self.upper[v].min(distance[v] + eccentricity);
        }
        if eccentricity > self.lower {
            self.lower = eccentricity;
            self.witness = (source, farthest);
        }
    }

    fn largest_bound(&self, vertices: &[usize]) -> (usize, usize) {
        let vertex = vertices
            .iter()
            .copied()
            .max_by_key(|&v| self.upper[v])
            .unwrap();
        (vertex, self.upper[vertex])
    }
}

fn measure(neighbors: &[Vec<usize>], removed: &[bool], exact: bool) {
    let vertices: Vec<_> = (0..N).filter(|&vertex| !removed[vertex]).collect();
    let mut distance = vec![UNREACHED; N];
    let mut diameter = Diameter {
        upper: vec![0; N],
        lower: 0,
        witness: (vertices[0], vertices[0]),
    };
    let mut sizes = Vec::new();
    for &root in &vertices {
        if distance[root] != UNREACHED {
            continue;
        }
        let group = bfs(neighbors, root, removed, &mut distance);
        for &vertex in &group {
            diameter.upper[vertex] = group.len() - 1;
        }
        sizes.push(group.len());
    }

    let mut rng = ChaCha8Rng::seed_from_u64(SAMPLE_SEED);
    let (mut near, mut disconnected) = (0, 0);
    for _ in 0..SOURCES {
        let position = index(&mut rng, vertices.len());
        let source = vertices[position];
        distance.fill(UNREACHED);
        let reachable = bfs(neighbors, source, removed, &mut distance);
        diameter.observe(source, &reachable, &distance);

        for _ in 0..TARGETS {
            let target = index(&mut rng, vertices.len() - 1);
            let target = vertices[target + usize::from(target >= position)];
            let length = distance[target];
            near += usize::from((1..=6).contains(&length));
            disconnected += usize::from(length == UNREACHED);
        }
    }

    let mut refinements = 0;
    let upper = loop {
        let (source, bound) = diameter.largest_bound(&vertices);
        if !exact || bound == diameter.lower {
            break bound;
        }
        distance.fill(UNREACHED);
        let reachable = bfs(neighbors, source, removed, &mut distance);
        diameter.observe(source, &reachable, &distance);
        refinements += 1;
    };

    let largest = sizes.iter().max().unwrap();
    let Diameter { lower, witness, .. } = diameter;
    let mut distribution = BTreeMap::new();
    for size in sizes.iter() {
        *distribution.entry(*size).or_insert(0usize) += 1;
    }
    println!(
        "компоненты {distribution:?}; крупнейшая {largest}/{}; диаметр [{lower}, {upper}]; свидетель {witness:?}; в 6 шагах {near}/{}; без цепочки {disconnected}; уточняющих BFS {refinements}",
        vertices.len(), SOURCES * TARGETS,
    );
}

fn main() {
    for (label, within, weight) in [
        ("группы, хабы", Some(80), 120),
        ("слабее группы", Some(40), 120),
        ("без веса хабов", Some(80), 1),
        ("равномерная модель", None, 1),
    ] {
        let arcs = generate(within, weight);
        assert!(arcs.len() == M && arcs.iter().all(|(a, b)| a != b));
        let (neighbors, degrees) = project(&arcs);
        let inside = arcs
            .iter()
            .filter(|&&(a, b)| a / GROUP_SIZE == b / GROUP_SIZE)
            .count();
        let mut hubs: Vec<_> = (0..N).collect();
        hubs.sort_unstable_by_key(|&vertex| (Reverse(degrees[vertex]), vertex));
        println!(
            "{label}: внутри групп {inside}/{M}, степени удалённых {}…{}",
            degrees[hubs[0]],
            degrees[hubs[REMOVED - 1]],
        );
        let mut removed = vec![false; N];
        measure(&neighbors, &removed, within == Some(80) && weight == 120);
        for &hub in &hubs[..REMOVED] {
            removed[hub] = true;
        }
        measure(&neighbors, &removed, within == Some(80) && weight == 120);
    }
}
