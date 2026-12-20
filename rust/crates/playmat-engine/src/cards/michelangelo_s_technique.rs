//! Michelangelo's Technique: "Look at the top eight cards of your library. Put up to two creature cards with total
//! mana value 6 or less from among them onto the battlefield and the rest on the bottom of your library in a random
//! order. Sneak {3}{G}"

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("MichelangelosTechnique.MichelangelosTechniqueEffect", apply)];

/// `MichelangelosTechniqueTarget` (0 to 2 creature cards, total mana value 6 or less) chosen from the top 8 cards of
/// your library, put onto the battlefield; the rest go on the bottom of your library in a random order.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let cards: Vec<ObjId> = game.player(you).library.iter().take(8).copied().collect();
    let mut chosen: Vec<ObjId> = Vec::new();
    if !cards.is_empty() {
        let fits = |game: &Game, chosen: &[ObjId], c: ObjId| {
            let used: u32 = chosen.iter().map(|x| game.obj(*x).def.mana_value()).sum();
            let o = game.obj(c);
            o.def.types.contains(&CardType::Creature) && used + o.def.mana_value() <= 6
        };
        loop {
            let left: Vec<ObjId> = if chosen.len() < 2 {
                cards.iter().copied().filter(|c| !chosen.contains(c) && fits(game, &chosen, *c)).collect()
            } else {
                Vec::new()
            };
            if chosen.len() >= 2 || (!chosen.is_empty() && left.is_empty()) {
                break;
            }
            match ask(game, d, you, &Query::Cards { objs: left.clone(), required: false }) {
                Answer::Obj(o) if chosen.contains(&o) => chosen.retain(|c| *c != o),
                Answer::Obj(o) if left.contains(&o) => chosen.push(o),
                Answer::Stop => return None,
                Answer::Obj(_) | Answer::Player(_) | Answer::Unknown => {}
                _ => break,
            }
            if d.stopped() {
                return None;
            }
        }
    }
    if !chosen.is_empty() && !put_cards(game, d, you, &chosen, crate::card::PutCards::Battlefield) {
        return None;
    }
    let rest: Vec<ObjId> = cards.into_iter().filter(|c| game.obj(*c).zone == Zone::Library).collect();
    if !put_on_library(game, d, you, &rest, false, false) {
        return None;
    }
    Some(())
}
