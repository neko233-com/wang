//! Deterministic stable-version search over already admitted releases.
//! Only the parent module may assemble the catalog. No I/O, checkout,
//! host hooks, lock writer or authority is involved in search.
use super::{portable_name, GitModuleRoute, PortableHttpsOrigin, ReleasePin};
use std::{collections::{BTreeMap, BTreeSet, VecDeque}, fmt, str::FromStr};

pub(super) const MAX_CANDIDATES: usize = 64;
const MAX_PER_MODULE: usize = 16;
const MAX_EDGES: usize = 1024;
const MAX_STATES: usize = 4096;

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(super) struct Version(u64, u64, u64);

impl FromStr for Version {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, String> {
        fn component(value: Option<&str>) -> Option<u64> {
            let s = value?;
            (!s.is_empty() && s.len() <= 20 && s.bytes().all(|b| b.is_ascii_digit())
                && (s == "0" || !s.starts_with('0'))).then(|| s.parse().ok()).flatten()
        }
        let parse = || {
            let mut parts = s.split('.');
            let result = Self(component(parts.next())?, component(parts.next())?, component(parts.next())?);
            parts.next().is_none().then_some(result)
        };
        parse().ok_or_else(|| "expected canonical stable major.minor.patch (no prerelease or metadata)".into())
    }
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { write!(f, "{}.{}.{}", self.0, self.1, self.2) }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Predicate { Eq(Version), Gt(Version), Ge(Version), Lt(Version), Le(Version) }

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Requirement {
    text: String,
    predicates: Vec<Predicate>,
}

impl FromStr for Requirement {
    type Err = String;
    // Bare version or '=' is exact. A comma is AND, never OR. Caret holds
    // the leftmost nonzero component; tilde holds major/minor. Upper bounds
    // that cannot be represented are refused, never wrapped or widened.
    fn from_str(s: &str) -> Result<Self, String> {
        use Predicate::*;
        let invalid = || "invalid stable version requirement (expected exact, ^, ~, or comma-separated comparisons)".to_owned();
        let overflow = || "version requirement upper bound overflows".to_owned();
        if s.is_empty() || s.len() > 256 { return Err(invalid()); }
        let mut predicates = Vec::new();
        let mut terms = Vec::new();
        for term in s.split(',') {
            if terms.len() == 8 { return Err(invalid()); }
            let term = term.trim_matches([' ', '\t']);
            let (op, arg) = [">=", "<=", "=", ">", "<", "^", "~"].into_iter()
                .find_map(|op| term.strip_prefix(op).map(|arg| (op, arg.trim_matches([' ', '\t']))))
                .unwrap_or(("=", term));
            let v: Version = arg.parse()?;
            match op {
                "=" => predicates.push(Eq(v)),
                ">" => predicates.push(Gt(v)),
                ">=" => predicates.push(Ge(v)),
                "<" => predicates.push(Lt(v)),
                "<=" => predicates.push(Le(v)),
                "^" | "~" => {
                    let Version(m, n, p) = v;
                    let upper = if op == "~" || (m == 0 && n != 0) {
                        Version(m, n.checked_add(1).ok_or_else(overflow)?, 0)
                    } else if m != 0 {
                        Version(m.checked_add(1).ok_or_else(overflow)?, 0, 0)
                    } else {
                        Version(0, 0, p.checked_add(1).ok_or_else(overflow)?)
                    };
                    predicates.extend([Ge(v), Lt(upper)]);
                }
                _ => return Err(invalid()),
            }
            terms.push(format!("{op}{v}"));
        }
        Ok(Self { text: terms.join(","), predicates })
    }
}

impl fmt::Display for Requirement {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { f.write_str(&self.text) }
}

impl Requirement {
    pub(super) fn matches(&self, v: Version) -> bool {
        self.predicates.iter().all(|p| match *p {
            Predicate::Eq(x) => v == x, Predicate::Gt(x) => v > x, Predicate::Ge(x) => v >= x,
            Predicate::Lt(x) => v < x, Predicate::Le(x) => v <= x,
        })
    }
}

/// The import alias is not a module identity.
#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(crate) struct ModuleKey {
    origin: PortableHttpsOrigin,
    subdir: String,
    module: String,
}

impl fmt::Display for ModuleKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}#{} ({})", self.origin.as_str(),
            if self.subdir.is_empty() { "/" } else { &self.subdir }, self.module)
    }
}

impl ModuleKey {
    pub(super) fn new(origin: &str, subdir: &str, module: &str) -> Result<Self, String> {
        let origin = PortableHttpsOrigin::parse(origin).map_err(|_| "invalid offline module origin")?;
        let route = GitModuleRoute::new(origin, subdir, module, "0.0.0")
            .map_err(|_| "invalid exact offline module identity")?;
        Ok(Self::from_route(&route))
    }

    pub(super) fn from_route(route: &GitModuleRoute) -> Self {
        Self { origin: route.origin().clone(), subdir: route.subdir().into(), module: route.module().into() }
    }

    pub(super) fn coordinates(&self) -> (&str, &str, &str) {
        (self.origin.as_str(), &self.subdir, &self.module)
    }
}

#[derive(Clone, Debug)]
pub(super) struct Edge {
    pub(super) target: ModuleKey,
    pub(super) requirement: Requirement,
}

#[derive(Clone, Debug)]
pub(super) struct Candidate {
    pub(super) version: Version,
    pub(super) release: ReleasePin,
    pub(super) manifest_sha256: [u8; 32],
    pub(super) dependencies: BTreeMap<String, Edge>,
}

/// Entire release transcript is kept, including the raw annotated tag,
/// peeled commit and content identity. A matching SemVer is not a pin.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Pin {
    pub(super) version: Version,
    pub(super) release: ReleasePin,
    pub(super) manifest_sha256: [u8; 32],
}

impl Pin {
    pub(crate) fn release(&self) -> &ReleasePin { &self.release }
    pub(crate) fn manifest_sha256(&self) -> &[u8; 32] { &self.manifest_sha256 }
}

impl Candidate {
    fn pin(&self) -> Pin {
        Pin { version: self.version, release: self.release.clone(), manifest_sha256: self.manifest_sha256 }
    }
}

pub(super) type CandidateCatalog = BTreeMap<ModuleKey, Vec<Candidate>>;
pub(super) type ExistingPins = BTreeMap<ModuleKey, Pin>;

enum Refusal { Conflict(String), Hard(String) }

impl Refusal {
    fn message(self) -> String { match self { Self::Conflict(text) | Self::Hard(text) => text } }
}

struct Need<'a> {
    owner: Option<&'a ModuleKey>,
    alias: &'a str,
    requirement: &'a Requirement,
}

struct Search<'a> {
    catalog: BTreeMap<&'a ModuleKey, Vec<&'a Candidate>>,
    old: &'a ExistingPins,
    update: bool,
    states: usize,
}

// Breadth-first alias order supplies the shortest deterministic importer
// routes while retaining every outgoing requirement of a reachable module.
type Paths<'a> = BTreeMap<&'a ModuleKey, (Option<&'a ModuleKey>, &'a str)>;
type Needs<'a> = BTreeMap<&'a ModuleKey, Vec<Need<'a>>>;

fn requirements<'a>(
    root: &'a BTreeMap<String, Edge>, selected: &BTreeMap<&ModuleKey, &'a Candidate>,
) -> (Paths<'a>, Needs<'a>) {
    let mut paths = Paths::new();
    let mut needs = Needs::new();
    let mut queue = VecDeque::from([(None, root)]);
    while let Some((owner, edges)) = queue.pop_front() {
        for (alias, edge) in edges {
            if let std::collections::btree_map::Entry::Vacant(row) = paths.entry(&edge.target) {
                row.insert((owner, alias));
                if let Some(candidate) = selected.get(&edge.target) {
                    queue.push_back((Some(&edge.target), &candidate.dependencies));
                }
            }
            needs.entry(&edge.target).or_default().push(Need { owner, alias, requirement: &edge.requirement });
        }
    }
    (paths, needs)
}

fn cycle(selected: &BTreeMap<&ModuleKey, &Candidate>) -> Option<String> {
    fn visit<'a>(
        id: &'a ModuleKey, selected: &BTreeMap<&'a ModuleKey, &'a Candidate>,
        done: &mut BTreeSet<&'a ModuleKey>, stack: &mut Vec<&'a ModuleKey>,
    ) -> Option<String> {
        if let Some(start) = stack.iter().position(|key| *key == id) {
            let route = stack[start..].iter().copied().chain(std::iter::once(id))
                .map(ToString::to_string).collect::<Vec<_>>().join(" -> ");
            return Some(format!("Git module dependency cycle: {route}"));
        }
        if !done.insert(id) { return None; }
        stack.push(id);
        for edge in selected.get(id)?.dependencies.values() {
            if let Some(error) = visit(&edge.target, selected, done, stack) { return Some(error); }
        }
        stack.pop();
        None
    }
    let mut done = BTreeSet::new();
    for key in selected.keys() {
        if let Some(error) = visit(key, selected, &mut done, &mut Vec::new()) { return Some(error); }
    }
    None
}

fn conflict(key: &ModuleKey, needs: &[Need<'_>], paths: &Paths<'_>, prefix: &str) -> Refusal {
    let lines = needs.iter().take(2).map(|need| {
        let mut stack = vec![(key, need.alias)];
        let mut parent = need.owner;
        while let Some(id) = parent {
            let Some(&(next, alias)) = paths.get(id) else { break; };
            stack.push((id, alias));
            parent = next;
        }
        let mut chain = String::from("<root>");
        for (id, alias) in stack.into_iter().rev() {
            use std::fmt::Write;
            let _ = write!(chain, " -> {alias} ({id})");
        }
        format!("{chain} requires {}", need.requirement)
    }).collect::<Vec<_>>().join("; ");
    let more = needs.len().saturating_sub(2);
    Refusal::Conflict(format!("{prefix} for {key}: {lines} ({more} additional requirements)"))
}

impl<'a> Search<'a> {
    fn search(
        &mut self, root: &'a BTreeMap<String, Edge>, selected: &mut BTreeMap<&'a ModuleKey, &'a Candidate>,
    ) -> Result<(), Refusal> {
        if self.states == MAX_STATES {
            return Err(Refusal::Hard("Git module version search exceeded its deterministic state budget".into()));
        }
        self.states += 1;
        let (key, choices) = {
            let (paths, needs) = requirements(root, selected);
            for (key, required) in &needs {
                if let Some(chosen) = selected.get(key) {
                    if !required.iter().all(|n| n.requirement.matches(chosen.version)) {
                        let prefix = if self.old.contains_key(*key) && !self.update {
                            "locked version is incompatible; explicitly update the version lock"
                        } else { "incompatible Git module constraints" };
                        return Err(conflict(key, required, &paths, prefix));
                    }
                }
            }
            let Some((key, required)) = needs.into_iter().find(|(key, _)| !selected.contains_key(key)) else {
                return match cycle(selected) { Some(error) => Err(Refusal::Conflict(error)), None => Ok(()) };
            };
            let published = self.catalog.get(key).ok_or_else(|| Refusal::Hard(format!("release catalog is incomplete for {key}")))?;
            let accepts = |candidate: &Candidate| required.iter().all(|n| n.requirement.matches(candidate.version));
            let choices = if let Some(old) = self.old.get(key).filter(|_| !self.update) {
                let pinned = *published.iter().find(|candidate| candidate.version == old.version)
                    .ok_or_else(|| Refusal::Hard(format!("pinned release proof unavailable for {key}")))?;
                if !accepts(pinned) {
                    return Err(conflict(key, &required, &paths, "locked version is incompatible; explicitly update the version lock"));
                }
                vec![pinned]
            } else {
                published.iter().copied().filter(|candidate| accepts(candidate)).collect::<Vec<_>>()
            };
            if choices.is_empty() { return Err(conflict(key, &required, &paths, "no compatible stable release")); }
            (key, choices)
        };
        let mut first_failure = None;
        for choice in choices {
            selected.insert(key, choice);
            match self.search(root, selected) {
                Ok(()) => return Ok(()),
                Err(error @ Refusal::Hard(_)) => return Err(error),
                Err(Refusal::Conflict(text)) => { first_failure.get_or_insert(text); }
            }
            selected.remove(key);
        }
        Err(Refusal::Conflict(first_failure.unwrap_or_else(|| "no compatible graph".into())))
    }
}

fn validate_edges(edges: &BTreeMap<String, Edge>, size: &mut usize) -> Result<(), String> {
    *size = size.checked_add(edges.len()).filter(|&n| n <= MAX_EDGES)
        .ok_or("Git module dependency edge limit exceeded")?;
    for alias in edges.keys() {
        if !portable_name(alias, false) || crate::builtin_packages::lookup(alias).is_some() {
            return Err("expected a bounded non-builtin offline import alias".into());
        }
    }
    Ok(())
}

/// The finite approved snapshot must explicitly supply every referenced
/// module even in nonselected candidates. Missing is not "no compatible
/// version"; it is an incomplete supplied snapshot.
/// Existing lock rows must be re-proven even on update. Ordinary resolution
/// never silently changes a pin; an explicit update alone may select a new
/// release. Modules no longer reachable are omitted from the new selection.
pub(super) fn resolve(
    root: &BTreeMap<String, Edge>, catalog: &CandidateCatalog, previous: &ExistingPins, update: bool,
) -> Result<BTreeMap<ModuleKey, Pin>, String> {
    if catalog.len() > MAX_CANDIDATES || previous.len() > MAX_CANDIDATES {
        return Err("Git module limit exceeded".into());
    }
    let (mut edges, mut total) = (0usize, 0usize);
    validate_edges(root, &mut edges)?;
    let mut ordered = BTreeMap::new();
    for (key, candidates) in catalog {
        total = total.checked_add(candidates.len()).filter(|&n| n <= MAX_CANDIDATES)
            .ok_or("Git release candidate limit exceeded")?;
        if candidates.len() > MAX_PER_MODULE { return Err("Git release per-module candidate limit exceeded".into()); }
        let mut sorted = candidates.iter().collect::<Vec<_>>();
        sorted.sort_unstable_by_key(|candidate| std::cmp::Reverse(candidate.version));
        if sorted.windows(2).any(|w| w[0].version == w[1].version) {
            return Err(format!("ambiguous stable release identity for {key}"));
        }
        for candidate in &sorted {
            if ModuleKey::from_route(candidate.release.route()) != *key
                || candidate.release.route().version().parse::<Version>().ok() != Some(candidate.version)
            {
                return Err(format!("admitted release identity does not match {key}"));
            }
            validate_edges(&candidate.dependencies, &mut edges)?;
        }
        ordered.insert(key, sorted);
    }
    for edge in root.values().chain(catalog.values().flatten().flat_map(|c| c.dependencies.values())) {
        if !ordered.contains_key(&edge.target) {
            return Err(format!("approved snapshot is incomplete for {}", edge.target));
        }
    }
    for (key, taken) in previous {
        let actual = ordered.get(key).and_then(|rows| rows.iter().find(|row| row.version == taken.version))
            .ok_or_else(|| format!("pinned release proof unavailable for {key} at {}", taken.version))?;
        if &actual.pin() != taken {
            return Err(format!("pinned Git release moved or changed proof for {key} at {}", taken.version));
        }
    }
    let mut selected = BTreeMap::new();
    Search { catalog: ordered, old: previous, update, states: 0 }.search(root, &mut selected).map_err(Refusal::message)?;
    Ok(selected.into_iter().map(|(key, candidate)| (key.clone(), candidate.pin())).collect())
}
