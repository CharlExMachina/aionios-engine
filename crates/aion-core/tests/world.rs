use aion_core::world::{
    Actor, Actors, Assembly, Catalog, Edit, Error, Instance, InstancePath, Placement, PrefabId,
    Prefabs, Scene, SceneId,
};
use serde::Serialize;
use std::collections::BTreeMap;

#[derive(Clone, Debug, Serialize, Eq, PartialEq)]
enum Kind {
    Rack,
    Crate,
}

#[derive(Clone, Debug, Serialize)]
struct Prop {
    kind: Kind,
    hits: u8,
    #[serde(skip)]
    color: u8,
}

enum Change {
    Paint(u8),
    Hits(u8),
}

impl Actor for Prop {
    type Edit = Change;
    type Kind = Kind;
    fn kind(&self) -> Kind {
        self.kind.clone()
    }
    fn edit(&mut self, edit: &Change) -> Result<(), Error> {
        match *edit {
            Change::Hits(n) if self.kind == Kind::Crate => self.hits = n,
            Change::Paint(color) => self.color = color,
            _ => return Err(Error("wrong property".into())),
        }
        Ok(())
    }
    fn validate(&self) -> Result<(), Error> {
        if self.hits == 0 {
            return Err(Error("empty".into()));
        }
        Ok(())
    }
}

impl aion_core::Game for Prop {
    const TICK_HZ: u32 = 120;
    const RULES: &'static str = "damage/1";
    type State = u8;
    type Command = u8;
    type Event = u8;

    fn step(&self, state: &mut u8, commands: &[u8], events: &mut Vec<u8>) {
        *state = state.saturating_sub(commands.iter().sum());
        if *state == 0 {
            events.push(self.hits);
        }
    }
}

fn wood(hits: u8) -> Prop {
    Prop {
        kind: Kind::Crate,
        hits,
        color: 1,
    }
}
fn key(path: &str) -> InstancePath {
    InstancePath::new(path).unwrap()
}
fn at(id: &PrefabId, name: &str, x: i64) -> Placement<Prop> {
    Placement::new(name, id, [x, 0, 0]).unwrap()
}

#[test]
fn variants_and_per_field_overrides_apply_to_every_copy_on_rebuild() -> Result<(), Error> {
    let build = |hits, color, local| {
        let mut prefabs = Prefabs::default();
        let wood = prefabs.define(
            "wood",
            Prop {
                color,
                ..wood(hits)
            },
        )?;
        let blue = prefabs.variant("paint/blue", &wood, vec![Edit::root(Change::Paint(2))])?;
        let reinforced = prefabs.variant("fortified", &blue, vec![Edit::root(Change::Hits(9))])?;
        let mut gate = at(&blue, "gate", 3);
        if let Some(value) = local {
            gate = gate.with(Change::Hits(value));
        }
        prefabs.resolve(
            &Assembly::default()
                .place(at(&wood, "entry", 0))
                .place(at(&blue, "pier", 1))
                .place(at(&reinforced, "port", 2))
                .place(gate),
        )
    };
    let original = build(3, 1, Some(3))?;
    let edited = build(5, 4, Some(3))?;
    let cleared = build(5, 4, None)?;
    for (id, color, hits) in [
        ("entry", 4, 5),
        ("pier", 2, 5),
        ("port", 2, 9),
        ("gate", 2, 3),
    ] {
        let prop = &edited[&key(id)].actor;
        assert_eq!((prop.color, prop.hits), (color, hits));
    }
    assert_eq!(cleared[&key("gate")].actor.hits, 5);
    let gameplay = |p: &Prop| {
        Scene::new("player", "docks", p.clone())
            .unwrap()
            .identity()
            .gameplay
    };
    let before = &original[&key("gate")].actor;
    assert_eq!(gameplay(before), gameplay(&edited[&key("gate")].actor));
    assert_ne!(gameplay(before), gameplay(&cleared[&key("gate")].actor));
    assert_eq!(
        gameplay(before),
        gameplay(&Prop {
            color: 44,
            ..before.clone()
        })
    );
    Ok(())
}

#[test]
fn nested_edits_references_and_runtime_state_are_local() -> Result<(), Error> {
    for hits in [3, 5] {
        let mut prefabs = Prefabs::default();
        let item = prefabs.define("wood", wood(hits))?;
        let rack = prefabs.composite(
            "rack",
            Prop {
                kind: Kind::Rack,
                ..wood(1)
            },
            Assembly::default()
                .place(at(&item, "upper", 5))
                .place(at(&item, "lower", 2))
                .connect("lower", "pair", "upper", Kind::Crate)?,
        )?;
        let scene = Assembly::default()
            .place(at(&rack, "west", 100))
            .place(at(&rack, "east", 200).override_child("upper", Change::Paint(7))?)
            .connect("east", "neighbor", "west", Kind::Rack)?;
        let plan = prefabs.resolve(&scene)?;
        assert_eq!(plan[&key("east")].references["neighbor"], key("west"));
        for (name, x, color) in [("west", 105, 1), ("east", 205, 7)] {
            let id = key(&format!("{name}/upper"));
            let prop = &plan[&id];
            assert_eq!(prop.position[0], x);
            assert_eq!((prop.actor.hits, prop.actor.color), (hits, color));
            assert_eq!(plan[&key(&format!("{name}/lower"))].references["pair"], id);
        }
        let mut actors = Actors::new(
            plan.into_iter()
                .map(|(path, p)| (path, p.actor.hits))
                .collect(),
        );
        actors.update(|id, state, _| {
            if *id == Instance::Placed(key("east/upper")) {
                *state -= 1
            }
        });
        assert_eq!(actors.states()[&Instance::Placed(key("west/upper"))], hits);
        assert_eq!(
            actors.states()[&Instance::Placed(key("east/upper"))],
            hits - 1
        );
    }
    Ok(())
}

#[test]
fn every_definition_and_link_is_validated_including_unused_ones() -> Result<(), Error> {
    let mut book = Prefabs::default();
    let item = book.define("box", wood(2))?;
    assert!(book.define("box", wood(1)).is_err());
    let assembly = || Assembly::default().place(at(&item, "a", 1));
    assert!(book.resolve(&assembly().place(at(&item, "a", 2))).is_err());
    assert!(
        book.resolve(&assembly().connect("a", "holder", "a", Kind::Rack)?)
            .is_err()
    );
    assert!(
        book.resolve(&assembly().connect("a", "source", "missing", Kind::Crate)?)
            .is_err()
    );
    let rack = book.composite(
        "rack",
        Prop {
            kind: Kind::Rack,
            ..wood(1)
        },
        assembly(),
    )?;
    assert!(
        book.resolve(&assembly().place(at(&rack, "b", i64::MAX)))
            .is_err()
    );
    assert!(
        book.resolve(&assembly().place(at(&rack, "b", 0).with(Change::Hits(2))))
            .is_err()
    );
    assert!(
        book.resolve(
            &assembly().place(at(&rack, "b", 0).override_child("missing", Change::Paint(2))?)
        )
        .is_err()
    );
    book.variant("bad", &item, vec![Edit::root(Change::Hits(0))])?;
    assert!(book.resolve(&assembly()).is_err());
    let mut book = Prefabs::<Prop>::default();
    let parent = book.variant("orphan", &PrefabId::new("parent")?, vec![])?;
    assert!(book.resolve(&Assembly::default()).is_err());
    book.variant("parent", &parent, vec![])?;
    assert!(book.resolve(&Assembly::default()).is_err());
    Ok(())
}

#[test]
fn selection_has_one_exact_default_and_reports_both_duplicate_locations() -> Result<(), Error> {
    let scene = |id| Scene::new("player", id, wood(3));
    for bad in ["", "X", "bad/", "a//b", "-scene", "a_b", "a/..", "a.b"] {
        assert!(SceneId::new(bad).is_err());
    }
    let mut catalog = Catalog::new("player", "city/docks")?;
    catalog.add(scene("city/docks")?)?;
    catalog.add(scene("lab/docks")?)?;
    assert_eq!(
        catalog.resolve(None)?.identity().scene.as_str(),
        "city/docks"
    );
    let err = catalog.resolve(Some("docks")).err().unwrap().to_string();
    assert!(err.contains("city/docks") && err.contains("lab/docks"));
    catalog.add(scene("docks")?)?;
    assert_eq!(
        catalog.resolve(Some("docks"))?.identity().scene.as_str(),
        "docks"
    );
    let err = catalog.add(scene("docks")?).unwrap_err().to_string();
    assert_eq!(err.matches("world.rs:").count(), 2);
    assert!(catalog.add(Scene::new("other", "third", wood(1))?).is_err());
    Ok(())
}

#[test]
fn ordered_spawns_begin_next_tick_and_restoring_does_not_recycle_handles() {
    let mut actors = Actors::new(BTreeMap::from([(key("jasper"), 1u8)]));
    actors.update(|id, state, changes| {
        *state += 1;
        changes.remove(id.clone());
        assert_eq!(changes.spawn(0).unwrap(), Instance::Spawned(0));
    });
    assert_eq!(actors.states()[&Instance::Spawned(0)], 0);
    let bytes = postcard::to_stdvec(&actors).unwrap();
    let mut copy: Actors<u8> = postcard::from_bytes(&bytes).unwrap();
    for a in [&mut actors, &mut copy] {
        a.update(|_, state, changes| {
            *state += 1;
            assert_eq!(changes.spawn(7).unwrap(), Instance::Spawned(1));
        });
        assert_eq!(a.states()[&Instance::Spawned(0)], 1);
        assert_eq!(a.states()[&Instance::Spawned(1)], 7);
    }
}
