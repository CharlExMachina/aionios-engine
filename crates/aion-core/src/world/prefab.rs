use super::{Error, InstancePath, PrefabId, segment};
use std::{collections::BTreeMap, fmt::Debug, panic::Location};

const MAX_DEPTH: usize = 64;
const MAX_ACTORS: usize = 65_536;

pub trait Actor: Clone {
    type Edit;
    type Kind: Eq + Debug;

    fn kind(&self) -> Self::Kind;
    fn edit(&mut self, edit: &Self::Edit) -> Result<(), Error>;
    fn validate(&self) -> Result<(), Error>;
}

pub struct Edit<E> {
    child: Option<InstancePath>,
    value: E,
}

impl<E> Edit<E> {
    pub fn root(value: E) -> Self {
        Self { child: None, value }
    }

    pub fn child(path: &str, value: E) -> Result<Self, Error> {
        Ok(Self {
            child: Some(InstancePath::new(path)?),
            value,
        })
    }
}

pub struct Placement<A: Actor> {
    key: String,
    prefab: PrefabId,
    position: [i64; 3],
    edits: Vec<Edit<A::Edit>>,
}

impl<A: Actor> Placement<A> {
    pub fn new(key: &str, prefab: &PrefabId, position: [i64; 3]) -> Result<Self, Error> {
        if !segment(key) {
            return Err(Error(format!("invalid placement key {key:?}")));
        }
        Ok(Self {
            key: key.into(),
            prefab: prefab.clone(),
            position,
            edits: Vec::new(),
        })
    }

    pub fn with(mut self, edit: A::Edit) -> Self {
        self.edits.push(Edit::root(edit));
        self
    }

    pub fn override_child(mut self, path: &str, edit: A::Edit) -> Result<Self, Error> {
        self.edits.push(Edit::child(path, edit)?);
        Ok(self)
    }
}

struct Link<K> {
    from: InstancePath,
    port: String,
    to: InstancePath,
    kind: K,
}

pub struct Assembly<A: Actor> {
    placements: Vec<Placement<A>>,
    links: Vec<Link<A::Kind>>,
}

impl<A: Actor> Default for Assembly<A> {
    fn default() -> Self {
        Self {
            placements: Vec::new(),
            links: Vec::new(),
        }
    }
}

impl<A: Actor> Assembly<A> {
    pub fn place(mut self, placement: Placement<A>) -> Self {
        self.placements.push(placement);
        self
    }

    pub fn connect(
        mut self,
        from: &str,
        port: &str,
        to: &str,
        kind: A::Kind,
    ) -> Result<Self, Error> {
        if !segment(port) {
            return Err(Error(format!("invalid port {port:?}")));
        }
        self.links.push(Link {
            from: InstancePath::new(from)?,
            port: port.into(),
            to: InstancePath::new(to)?,
            kind,
        });
        Ok(self)
    }
}

enum Definition<A: Actor> {
    Base(A, Assembly<A>),
    Variant(PrefabId, Vec<Edit<A::Edit>>),
}

struct Source<A: Actor> {
    definition: Definition<A>,
    location: &'static Location<'static>,
}

pub struct Prefabs<A: Actor> {
    definitions: BTreeMap<PrefabId, Source<A>>,
}

impl<A: Actor> Default for Prefabs<A> {
    fn default() -> Self {
        Self {
            definitions: BTreeMap::new(),
        }
    }
}

#[derive(Clone, Debug)]
pub struct Resolved<A> {
    pub actor: A,
    pub position: [i64; 3],
    pub references: BTreeMap<String, InstancePath>,
}

type Plan<A> = BTreeMap<InstancePath, Resolved<A>>;

fn joined(parent: Option<&InstancePath>, key: &str) -> Result<InstancePath, Error> {
    match parent {
        Some(parent) => InstancePath::new(format!("{parent}/{key}")),
        None => InstancePath::new(key),
    }
}

fn apply<A: Actor>(
    plan: &mut Plan<A>,
    path: &InstancePath,
    edits: &[Edit<A::Edit>],
) -> Result<(), Error> {
    for edit in edits {
        let key = match &edit.child {
            Some(child) => joined(Some(path), child.as_str())?,
            None => path.clone(),
        };
        let actor = &mut plan
            .get_mut(&key)
            .ok_or_else(|| Error(format!("missing edited actor {key}")))?
            .actor;
        let kind = actor.kind();
        actor
            .edit(&edit.value)
            .map_err(|e| Error(format!("{key} edit failed. {e}")))?;
        if kind != actor.kind() {
            return Err(Error(format!("edit changed the kind of {key}")));
        }
        actor
            .validate()
            .map_err(|e| Error(format!("{key} is invalid. {e}")))?;
    }
    Ok(())
}

impl<A: Actor> Prefabs<A> {
    #[track_caller]
    pub fn define(&mut self, id: &str, actor: A) -> Result<PrefabId, Error> {
        self.composite(id, actor, Assembly::default())
    }

    #[track_caller]
    pub fn composite(
        &mut self,
        id: &str,
        actor: A,
        children: Assembly<A>,
    ) -> Result<PrefabId, Error> {
        self.insert(id, Definition::Base(actor, children))
    }

    #[track_caller]
    pub fn variant(
        &mut self,
        id: &str,
        base: &PrefabId,
        edits: Vec<Edit<A::Edit>>,
    ) -> Result<PrefabId, Error> {
        self.insert(id, Definition::Variant(base.clone(), edits))
    }

    #[track_caller]
    fn insert(&mut self, id: &str, definition: Definition<A>) -> Result<PrefabId, Error> {
        let key = PrefabId::new(id)?;
        let location = Location::caller();
        if let Some(first) = self.definitions.get(&key) {
            return Err(Error(format!(
                "duplicate prefab {key} at {} and {location}",
                first.location
            )));
        }
        self.definitions.insert(
            key.clone(),
            Source {
                definition,
                location,
            },
        );
        Ok(key)
    }

    pub fn resolve(&self, scene: &Assembly<A>) -> Result<Plan<A>, Error> {
        let mut stack = Vec::new();
        let root = InstancePath::new("root")?;
        for id in self.definitions.keys() {
            self.expand(id, &root, [0; 3], &mut stack, &mut Plan::new())?;
        }
        let mut plan = Plan::new();
        self.place(scene, None, [0; 3], &mut stack, &mut plan)?;
        Ok(plan)
    }

    fn expand<'a>(
        &'a self,
        id: &'a PrefabId,
        path: &InstancePath,
        position: [i64; 3],
        stack: &mut Vec<&'a PrefabId>,
        plan: &mut Plan<A>,
    ) -> Result<(), Error> {
        if stack.contains(&id) || stack.len() == MAX_DEPTH {
            return Err(Error(format!(
                "cycle or excessive nesting at {path} in {id}"
            )));
        }
        let source = self
            .definitions
            .get(id)
            .ok_or_else(|| Error(format!("missing prefab {id} at {path}")))?;
        stack.push(id);
        match &source.definition {
            Definition::Base(actor, children) => {
                if plan.len() >= MAX_ACTORS {
                    return Err(Error(format!("actor limit reached at {path}")));
                }
                actor
                    .validate()
                    .map_err(|e| Error(format!("invalid prefab {id}. {e}")))?;
                let resolved = Resolved {
                    actor: actor.clone(),
                    position,
                    references: BTreeMap::new(),
                };
                if plan.insert(path.clone(), resolved).is_some() {
                    return Err(Error(format!("duplicate placement {path}")));
                }
                self.place(children, Some(path), position, stack, plan)?;
            }
            Definition::Variant(parent, edits) => {
                self.expand(parent, path, position, stack, plan)?;
                apply(plan, path, edits)?;
            }
        }
        stack.pop();
        Ok(())
    }

    fn place<'a>(
        &'a self,
        assembly: &'a Assembly<A>,
        parent: Option<&InstancePath>,
        origin: [i64; 3],
        stack: &mut Vec<&'a PrefabId>,
        plan: &mut Plan<A>,
    ) -> Result<(), Error> {
        for placement in &assembly.placements {
            let path = joined(parent, &placement.key)?;
            let mut position = origin;
            for (coordinate, offset) in position.iter_mut().zip(placement.position) {
                *coordinate = coordinate
                    .checked_add(offset)
                    .ok_or_else(|| Error(format!("position overflow at {path}")))?;
            }
            self.expand(&placement.prefab, &path, position, stack, plan)?;
            apply(plan, &path, &placement.edits)?;
        }
        for link in &assembly.links {
            let from = joined(parent, link.from.as_str())?;
            let to = joined(parent, link.to.as_str())?;
            let target = plan
                .get(&to)
                .ok_or_else(|| Error(format!("missing target {to}")))?;
            if target.actor.kind() != link.kind {
                return Err(Error(format!(
                    "{from}/{} expects {:?} at {to}",
                    link.port, link.kind
                )));
            }
            let actor = plan
                .get_mut(&from)
                .ok_or_else(|| Error(format!("missing source {from}")))?;
            if actor.references.insert(link.port.clone(), to).is_some() {
                return Err(Error(format!("duplicate reference {from}/{}", link.port)));
            }
        }
        Ok(())
    }
}
