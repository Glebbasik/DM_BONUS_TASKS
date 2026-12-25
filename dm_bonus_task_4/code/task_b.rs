use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};
use std::env;
use std::fmt;
use std::fs;
use std::process::ExitCode;
use std::str::FromStr;

#[derive(Clone, Debug, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(try_from = "String")]
struct Version(Vec<u32>);

impl FromStr for Version {
    type Err = String;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        text.split('.')
            .map(|part| {
                part.parse()
                    .map_err(|_| format!("некорректная версия {text}"))
            })
            .collect::<Result<Vec<_>, _>>()
            .map(Self)
    }
}

impl TryFrom<String> for Version {
    type Error = String;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        text.parse()
    }
}

impl fmt::Display for Version {
    fn fmt(&self, output: &mut fmt::Formatter<'_>) -> fmt::Result {
        let components: Vec<_> = self.0.iter().map(u32::to_string).collect();
        output.write_str(&components.join("."))
    }
}

type Revision = (String, Version);
type Assembly<'a> = BTreeMap<&'a str, &'a Version>;

#[derive(Deserialize)]
struct Constraint {
    name: String,
    eq: Option<Version>,
    min: Option<Version>,
    max: Option<Version>,
}

impl Constraint {
    fn holds(&self, assembly: &Assembly<'_>) -> bool {
        let Some(&value) = assembly.get(self.name.as_str()) else {
            return false;
        };
        self.eq.as_ref().is_none_or(|v| value == v)
            && self.min.as_ref().is_none_or(|v| value >= v)
            && self.max.as_ref().is_none_or(|v| value <= v)
    }
}

#[derive(Deserialize)]
struct Rule {
    id: String,
    #[serde(rename = "if")]
    source: Revision,
    #[serde(default)]
    requires: Vec<Constraint>,
    #[serde(default)]
    forbids: Vec<Constraint>,
}

impl Rule {
    fn holds(&self, assembly: &Assembly<'_>) -> bool {
        let (name, version) = &self.source;
        assembly.get(name.as_str()) != Some(&version)
            || (self.requires.iter().all(|need| need.holds(assembly))
                && !self.forbids.iter().any(|ban| ban.holds(assembly)))
    }
}

#[derive(Deserialize)]
struct Book {
    revisions: BTreeMap<String, Vec<Version>>,
    rules: Vec<Rule>,
}

impl Book {
    fn verify(&self, query: &Query) -> Result<(), String> {
        let mut ids = BTreeSet::new();
        for (name, versions) in &self.revisions {
            if versions.iter().collect::<BTreeSet<_>>().len() != versions.len() {
                return Err(format!("повторная ревизия чертежа {name}"));
            }
        }
        for rule in &self.rules {
            if !ids.insert(&rule.id) {
                return Err(format!("повторный идентификатор записи {}", rule.id));
            }
            for constraint in rule.requires.iter().chain(&rule.forbids) {
                if !self.revisions.contains_key(&constraint.name) {
                    return Err(format!("неизвестный чертёж {}", constraint.name));
                }
            }
        }
        for (name, version) in query
            .required
            .iter()
            .chain(&query.forbidden)
            .chain(self.rules.iter().map(|rule| &rule.source))
        {
            if !self
                .revisions
                .get(name)
                .is_some_and(|items| items.contains(version))
            {
                return Err(format!("неизвестная ревизия {name}={version}"));
            }
        }
        Ok(())
    }
}

#[derive(Default)]
struct Query {
    required: Vec<Revision>,
    forbidden: Vec<Revision>,
    limit: Option<usize>,
}

struct Candidate<'a> {
    assembly: Assembly<'a>,
    satisfied: Vec<bool>,
}

fn collect_candidates<'a>(
    remaining: &[(&'a str, &'a [Version])],
    book: &Book,
    query: &Query,
    current: &mut Assembly<'a>,
    candidates: &mut Vec<Candidate<'a>>,
) {
    if query.limit.is_some_and(|limit| current.len() > limit) {
        return;
    }
    if let Some((&(name, versions), tail)) = remaining.split_first() {
        for version in versions {
            current.insert(name, version);
            collect_candidates(tail, book, query, current, candidates);
        }
        current.remove(name);
        collect_candidates(tail, book, query, current, candidates);
    } else if query
        .required
        .iter()
        .all(|(name, version)| current.get(name.as_str()) == Some(&version))
        && query
            .forbidden
            .iter()
            .all(|(name, version)| current.get(name.as_str()) != Some(&version))
    {
        candidates.push(Candidate {
            assembly: current.clone(),
            satisfied: book.rules.iter().map(|rule| rule.holds(current)).collect(),
        });
    }
}

fn collect_cores(
    candidates: &[Candidate<'_>],
    all_rules: usize,
    start: usize,
    to_select: usize,
    active: &mut Vec<usize>,
    cores: &mut Vec<Vec<usize>>,
) {
    if cores
        .iter()
        .any(|core| core.iter().all(|id| active.contains(id)))
    {
        return;
    }
    if to_select == 0 {
        if !candidates
            .iter()
            .any(|candidate| active.iter().all(|&id| candidate.satisfied[id]))
        {
            cores.push(active.clone());
        }
        return;
    }
    for id in start..=all_rules - to_select {
        active.push(id);
        collect_cores(candidates, all_rules, id + 1, to_select - 1, active, cores);
        active.pop();
    }
}

enum Resolution<'a> {
    Assemblies(Vec<Assembly<'a>>),
    Conflicts(Vec<Vec<usize>>),
}

fn resolve<'a>(book: &'a Book, query: &Query) -> Result<Resolution<'a>, String> {
    book.verify(query)?;
    let catalog: Vec<_> = book
        .revisions
        .iter()
        .map(|(name, versions)| (name.as_str(), versions.as_slice()))
        .collect();
    let mut candidates = Vec::new();
    collect_candidates(&catalog, book, query, &mut Assembly::new(), &mut candidates);
    let full = |candidate: &&Candidate<'_>| candidate.satisfied.iter().all(|&ok| ok);
    if let Some(minimum) = candidates
        .iter()
        .filter(full)
        .map(|item| item.assembly.len())
        .min()
    {
        let solutions = candidates
            .iter()
            .filter(full)
            .filter(|item| item.assembly.len() == minimum)
            .map(|item| item.assembly.clone())
            .collect();
        return Ok(Resolution::Assemblies(solutions));
    }
    let mut cores = Vec::new();
    for size in 0..=book.rules.len() {
        collect_cores(
            &candidates,
            book.rules.len(),
            0,
            size,
            &mut Vec::new(),
            &mut cores,
        );
    }
    Ok(Resolution::Conflicts(cores))
}

fn selection(text: &str) -> Result<Revision, String> {
    let (name, version) = text
        .split_once('=')
        .filter(|(name, version)| !name.is_empty() && !version.is_empty())
        .ok_or("ожидается запись вида smelter=1.0")?;
    Ok((name.to_owned(), version.parse()?))
}

const USAGE: &str =
    "task_b КНИГА --require имя=версия [--require имя=версия] [--forbid имя=версия] [--limit K]";

fn run() -> Result<(), String> {
    let mut args = env::args().skip(1);
    let path = args.next().ok_or(USAGE)?;
    if path == "--help" || path == "-h" {
        println!("{USAGE}");
        return Ok(());
    }
    let mut query = Query::default();
    while let Some(flag) = args.next() {
        let value = args
            .next()
            .ok_or_else(|| format!("не указано значение для {flag}"))?;
        match flag.as_str() {
            "--require" => query.required.push(selection(&value)?),
            "--forbid" => query.forbidden.push(selection(&value)?),
            "--limit" => {
                query.limit = Some(
                    value
                        .parse()
                        .map_err(|_| "бюджет должен быть неотрицательным целым")?,
                )
            }
            _ => return Err(format!("неизвестный аргумент {flag}")),
        }
    }
    if query.required.is_empty() {
        return Err("задайте хотя бы одну ревизию через --require".into());
    }
    let text = fs::read_to_string(path).map_err(|error| error.to_string())?;
    let book: Book = serde_json::from_str(&text).map_err(|error| error.to_string())?;
    match resolve(&book, &query)? {
        Resolution::Assemblies(solutions) => {
            for assembly in solutions {
                let parts: Vec<_> = assembly
                    .iter()
                    .map(|(name, version)| format!("{name} {version}"))
                    .collect();
                println!("{}", parts.join(", "));
            }
        }
        Resolution::Conflicts(cores) => {
            for core in cores {
                if core.is_empty() {
                    println!("Конфликт: сам внешний запрос");
                } else {
                    let ids: Vec<_> = core.iter().map(|&i| book.rules[i].id.as_str()).collect();
                    println!("Конфликт: {}", ids.join(", "));
                }
            }
        }
    }
    Ok(())
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}
