//! Gimbal, Gremlin Prodigy: "At the beginning of your end step, create a 0/0 red Gremlin artifact creature token. Put X
//! +1/+1 counters on it, where X is the number of differently named artifact tokens you control."

use super::*;
use std::collections::HashSet;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("GimbalGremlinProdigy.GimbalGremlinProdigyEffect", apply).tokens(&["GremlinArtifactToken"]),
];

/// Creates a 0/0 Gremlin artifact creature token and puts +1/+1 counters on it equal to the number of differently
/// named artifact tokens you control.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let before = game.objs.len();
    cx.create_tokens(game, d, &cx.tokens[0], 1);
    if d.stopped() {
        return None;
    }
    let made: Vec<ObjId> = (before..game.objs.len())
        .map(|i| ObjId(i as u32))
        .filter(|o| game.obj(*o).token && game.obj(*o).zone == Zone::Battlefield)
        .collect();
    let count = {
        let mut names: HashSet<&str> = HashSet::new();
        for &o in game.battlefield.iter() {
            let obj = game.obj(o);
            if obj.controller == you && obj.token && game.has_type(o, CardType::Artifact) {
                let name = obj.name();
                if !name.is_empty() {
                    names.insert(name);
                }
            }
        }
        names.len() as i32
    };
    if count > 0 {
        for t in made {
            if game.obj(t).zone == Zone::Battlefield {
                put_counters(game, t, "+1/+1", count, you);
            }
        }
    }
    Some(())
}
