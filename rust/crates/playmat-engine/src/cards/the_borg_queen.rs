//! The Borg Queen: "Whenever The Borg Queen enters or attacks, target opponent exiles cards from the top of their
//! library until they exile a creature card. Assimilate that card. They put the rest on the bottom in a random order."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("TheBorgQueen.TheBorgQueenEffect", apply)];

/// Exiles cards from the top of target opponent's library until a creature card is exiled, assimilates that creature
/// card (under the controller's control with a +1/+1 counter as a Borg artifact creature losing other creature types),
/// and puts the rest of the exiled cards on the bottom of that opponent's library in a random order.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(opp) = cx.player(0) else { return Some(()) };
    let (src, zcc) = cx.source;
    let mut exiled: Vec<ObjId> = Vec::new();
    let mut creature: Option<ObjId> = None;
    while let Some(&top) = game.player(opp).library.first() {
        game.move_to(top, Zone::Exile);
        exiled.push(top);
        if game.has_type(top, CardType::Creature) {
            creature = Some(top);
            break;
        }
    }
    if exiled.is_empty() {
        return Some(());
    }
    let shown = exiled.iter().copied().map(|c| (c, Zone::Exile)).collect();
    game.revealed.push(crate::state::Revealed { source: src, zcc, paren: false, cards: shown });
    if let Some(card) = creature {
        if game.obj(card).zone == Zone::Exile {
            exiled.retain(|&c| c != card);
            enter_battlefield(game, d, card, you, false);
            if d.stopped() {
                return None;
            }
            if game.obj(card).zone == Zone::Battlefield {
                let o = game.obj_mut(card);
                if o.printed_def.is_none() {
                    o.printed_def = Some(o.def.clone());
                }
                let mut def = (*o.def).clone();
                if !def.types.contains(&CardType::Artifact) {
                    def.types.push(CardType::Artifact);
                }
                if !def.types.contains(&CardType::Creature) {
                    def.types.push(CardType::Creature);
                }
                def.all_creature_types = false;
                o.def = Arc::new(def);
                o.creature_types = Some(vec!["Borg".into()]);
                put_counters(game, card, "+1/+1", 1, you);
            }
        }
    }
    let rest: Vec<ObjId> = exiled.into_iter().filter(|&c| game.obj(c).zone == Zone::Exile).collect();
    if !put_on_library(game, d, opp, &rest, false, false) {
        return None;
    }
    Some(())
}
