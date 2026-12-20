use super::{Error, InstancePath};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Debug, Serialize, Deserialize, Eq, Ord, PartialEq, PartialOrd)]
pub enum Instance {
    Placed(InstancePath),
    Spawned(u64),
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Actors<S> {
    next: u64,
    states: BTreeMap<Instance, S>,
}

pub struct Changes<S> {
    next: u64,
    ordered: Vec<(Instance, Option<S>)>,
}

impl<S> Changes<S> {
    pub fn spawn(&mut self, state: S) -> Result<Instance, Error> {
        let id = Instance::Spawned(self.next);
        self.next = self
            .next
            .checked_add(1)
            .ok_or_else(|| Error("spawn counter exhausted".into()))?;
        self.ordered.push((id.clone(), Some(state)));
        Ok(id)
    }

    pub fn remove(&mut self, id: Instance) {
        self.ordered.push((id, None));
    }
}

impl<S> Actors<S> {
    pub fn new(placed: BTreeMap<InstancePath, S>) -> Self {
        let states = placed
            .into_iter()
            .map(|(path, state)| (Instance::Placed(path), state))
            .collect();
        Self { next: 0, states }
    }

    pub fn states(&self) -> &BTreeMap<Instance, S> {
        &self.states
    }

    pub fn update(&mut self, mut tick: impl FnMut(&Instance, &mut S, &mut Changes<S>)) {
        let mut changes = Changes {
            next: self.next,
            ordered: Vec::new(),
        };
        for (id, actor) in &mut self.states {
            tick(id, actor, &mut changes);
        }
        for (id, state) in changes.ordered {
            match state {
                Some(actor) => {
                    self.states.insert(id, actor);
                }
                None => {
                    self.states.remove(&id);
                }
            }
        }
        self.next = changes.next;
    }
}
