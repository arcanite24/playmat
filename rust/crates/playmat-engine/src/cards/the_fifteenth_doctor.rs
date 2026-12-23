//! The Fifteenth Doctor: "Whenever The Fifteenth Doctor enters or attacks, mill three cards. You may put an artifact
//! card with mana value 2 or 3 from among them into your hand."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("TheFifteenthDoctor.TheFifteenthDoctorEffect", apply),
    Handler::predicate("TheFifteenthDoctor.TheFifteenthDoctorCastSpellPredicate", first_nonartifact),
];

/// Mills three cards and lets the controller put an artifact card with mana value 2 or 3 from among them into their
/// hand.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let top: Vec<ObjId> = game.player(you).library.iter().take(3).copied().collect();
    if !top.is_empty() {
        note(game, EventKind::Milled, Some(you), None, None, top.len() as i32);
    }
    for c in &top {
        game.move_to(*c, Zone::Graveyard);
    }
    let milled: Vec<ObjId> = top.into_iter().filter(|&c| game.obj(c).zone == Zone::Graveyard).collect();
    if milled.is_empty() {
        return Some(());
    }
    let matching: Vec<ObjId> = milled
        .iter()
        .copied()
        .filter(|&c| {
            let mv = game.obj(c).def.mana_value();
            game.has_type(c, CardType::Artifact) && (mv == 2 || mv == 3)
        })
        .collect();
    let rule = item_rule(game, cx.item);
    if let Some(&card) = choose_cards(game, d, you, &milled, &matching, 0, 1, &rule)?.first() {
        game.move_to(card, Zone::Hand);
    }
    Some(())
}

fn first_nonartifact(game: &Game, you: Seat, _source: Option<ObjId>, id: ObjId) -> bool {
    if game.obj(id).def.is(CardType::Artifact) || game.has_type(id, CardType::Artifact) {
        return false;
    }
    !game.watch.spells.iter().any(|s| {
        s.caster == you && !game.obj(s.card).def.is(CardType::Artifact) && !game.has_type(s.card, CardType::Artifact)
    })
}
