mod actors;
mod prefab;

pub use actors::{Actors, Changes, Instance};
pub use prefab::{Actor, Assembly, Edit, Placement, Prefabs, Resolved};

use crate::{Game, replay::Digest};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, fmt, panic::Location, sync::Arc};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Error(pub String);

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

impl std::error::Error for Error {}

fn segment(name: &str) -> bool {
    !name.is_empty()
        && !name.starts_with('-')
        && name
            .bytes()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
}

macro_rules! identifier {
    ($name:ident) => {
        #[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize, Deserialize)]
        #[serde(try_from = "String")]
        pub struct $name(String);

        impl $name {
            pub fn new(id: impl Into<String>) -> Result<Self, Error> {
                let id = id.into();
                if id.len() > 512 || !id.split('/').all(segment) {
                    return Err(Error(format!("invalid {} {id:?}", stringify!($name))));
                }
                Ok(Self(id))
            }
            pub fn as_str(&self) -> &str {
                &self.0
            }
        }

        impl TryFrom<String> for $name {
            type Error = Error;
            fn try_from(id: String) -> Result<Self, Self::Error> {
                Self::new(id)
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                self.0.fmt(f)
            }
        }
    };
}

identifier!(TargetId);
identifier!(SceneId);
identifier!(PrefabId);
identifier!(AssetId);
identifier!(InstancePath);

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Identity {
    pub target: TargetId,
    pub scene: SceneId,
    pub gameplay: Digest,
    pub rules: String,
    pub hz: u32,
    pub seed: u64,
    pub options: Vec<u8>,
}

impl Identity {
    pub(crate) fn valid(&self) -> bool {
        self.hz > 0
            && !self.rules.is_empty()
            && self.rules.len() <= 512
            && self.options.len() <= 4096
    }
}

pub fn fingerprint(value: &impl Serialize) -> Result<Digest, Error> {
    let bytes = postcard::to_stdvec(value).map_err(|e| Error(e.to_string()))?;
    Ok(*blake3::hash(&bytes).as_bytes())
}

pub struct Scene<G>(Arc<Plan<G>>);

struct Plan<G> {
    game: G,
    identity: Identity,
}

impl<G> Clone for Scene<G> {
    fn clone(&self) -> Self {
        Self(Arc::clone(&self.0))
    }
}

impl<G: Game + Serialize> Scene<G> {
    pub fn new(target: &str, scene: &str, game: G) -> Result<Self, Error> {
        Self::configured(target, scene, game, 0, &())
    }

    pub fn configured(
        target: &str,
        scene: &str,
        game: G,
        seed: u64,
        options: &impl Serialize,
    ) -> Result<Self, Error> {
        let identity = Identity {
            target: TargetId::new(target)?,
            scene: SceneId::new(scene)?,
            rules: G::RULES.to_owned(),
            hz: G::TICK_HZ,
            gameplay: fingerprint(&game)?,
            seed,
            options: postcard::to_stdvec(options).map_err(|e| Error(e.to_string()))?,
        };
        if !identity.valid() {
            return Err(Error(format!(
                "invalid rules, tick rate or start options for {scene}"
            )));
        }
        Ok(Self(Arc::new(Plan { game, identity })))
    }
}

impl<G> Scene<G> {
    pub fn game(&self) -> &G {
        &self.0.game
    }
    pub fn identity(&self) -> &Identity {
        &self.0.identity
    }
}

pub trait Entry {
    fn identity(&self) -> &Identity;
}

impl<G> Entry for Scene<G> {
    fn identity(&self) -> &Identity {
        self.identity()
    }
}

pub struct Catalog<E> {
    target: TargetId,
    default: SceneId,
    entries: Vec<E>,
    index: BTreeMap<SceneId, (usize, &'static Location<'static>)>,
}

impl<E: Entry> Catalog<E> {
    pub fn new(target: &str, default: &str) -> Result<Self, Error> {
        Ok(Self {
            target: TargetId::new(target)?,
            default: SceneId::new(default)?,
            entries: Vec::new(),
            index: BTreeMap::new(),
        })
    }

    #[track_caller]
    pub fn add(&mut self, entry: E) -> Result<(), Error> {
        let identity = entry.identity();
        let id = &identity.scene;
        if identity.target != self.target {
            return Err(Error(format!(
                "scene {id} belongs to {} instead of {}",
                identity.target, self.target
            )));
        }
        let source = Location::caller();
        if let Some((_, first)) = self.index.get(id) {
            return Err(Error(format!(
                "duplicate scene {id} at {first} and {source}"
            )));
        }
        self.index.insert(id.clone(), (self.entries.len(), source));
        self.entries.push(entry);
        Ok(())
    }

    pub fn target(&self) -> &TargetId {
        &self.target
    }

    pub fn default_id(&self) -> &SceneId {
        &self.default
    }

    pub fn entries(&self) -> &[E] {
        &self.entries
    }

    pub fn resolve(&self, query: Option<&str>) -> Result<&E, Error> {
        let id = query.unwrap_or(self.default.as_str());
        let key = SceneId::new(id)?;
        if let Some((i, _)) = self.index.get(&key) {
            return Ok(&self.entries[*i]);
        }
        let suffix = format!("/{id}");
        let choices = self
            .index
            .keys()
            .map(SceneId::as_str)
            .filter(|k| k.ends_with(&suffix))
            .collect::<Vec<_>>();
        let choices = if choices.is_empty() {
            self.index.keys().map(SceneId::as_str).collect::<Vec<_>>()
        } else {
            choices
        };
        Err(Error(format!(
            "unknown scene {id:?} for {}. Choose an exact ID from {}",
            self.target,
            choices.join(", ")
        )))
    }
}
