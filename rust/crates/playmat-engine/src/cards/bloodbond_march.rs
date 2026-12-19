//! Bloodbond March: "Whenever a player casts a creature spell, each player returns all cards with the same name as
//! that spell from their graveyard to the battlefield."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("BloodbondMarch.BloodbondMarchEffect", apply)];

/// In turn order starting with the controller, each player returns all cards in their graveyard with the same name
/// as the triggering spell to the battlefield.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(Target::Obj(spell)) = cx.item.targets.first().and_then(|ts| ts.first()).copied() else {
        return Some(());
    };
    let o = game.obj(spell);
    let spell_name = if o.zone == Zone::Stack {
        o.def.name.clone()
    } else {
        o.lki_def.as_ref().unwrap_or(&o.def).name.clone()
    };
    if spell_name.is_empty() {
        return Some(());
    }
    let n = game.seats();
    for offset in 0..n {
        let p = (you + offset) % n;
        if game.player(p).lost {
            continue;
        }
        let cards: Vec<ObjId> = game
            .player(p)
            .graveyard
            .iter()
            .copied()
            .filter(|&c| game.obj(c).name() == spell_name)
            .collect();
        for c in cards {
            if game.obj(c).zone == Zone::Graveyard {
                put_onto_battlefield(game, d, c, p);
                if d.stopped() {
                    return None;
                }
            }
        }
    }
    Some(())
}
