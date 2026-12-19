//! Dread Slaver: "Whenever a creature dealt damage by Dread Slaver this turn dies, return it to the battlefield under
//! your control. That creature is a black Zombie in addition to its other colors and types."

use super::*;
use crate::card::Color;

pub const HANDLERS: &[Handler] = &[Handler::effect("DreadSlaver.DreadSlaverEffect", apply)];

/// Returns the targeted dead creature card(s) from the graveyard to the battlefield under your control as black
/// Zombies in addition to their other colors and types.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let cards: Vec<ObjId> = cx
        .objs(0)
        .into_iter()
        .filter(|&c| game.obj(c).zone == Zone::Graveyard)
        .collect();
    if cards.is_empty() {
        return Some(());
    }
    for c in cards {
        if game.obj(c).zone != Zone::Graveyard {
            continue;
        }
        enter_battlefield(game, d, c, you, false);
        if d.stopped() {
            return None;
        }
        if game.obj(c).zone == Zone::Battlefield {
            let zcc = game.obj(c).zcc;
            game.subtypes_while_there.push((c, zcc, "Zombie".into()));
            if !game.obj(c).def.colors.contains(&Color::B) {
                let old = game.obj(c).def.clone();
                let mut def = (*old).clone();
                def.colors.push(Color::B);
                def.colors.sort();
                let ob = game.obj_mut(c);
                if ob.printed_def.is_none() {
                    ob.printed_def = Some(ob.until_end_of_turn_def.clone().unwrap_or(old));
                }
                ob.def = Arc::new(def);
            }
        }
    }
    Some(())
}
