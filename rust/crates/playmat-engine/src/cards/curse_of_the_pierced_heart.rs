//! Curse of the Pierced Heart: "At the beginning of enchanted player's upkeep, Curse of the Pierced Heart deals 1
//! damage to that player or a planeswalker that player controls."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("CurseOfThePiercedHeart.CurseOfThePiercedHeartEffect", apply)];

/// Deals 1 damage to the enchanted player, or lets the controller redirect it to a planeswalker that player controls.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(opponent) = cx.player(0) else { return Some(()) };
    let src = cx.source_id();
    let planeswalkers: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| {
            let o = game.obj(id);
            !o.phased_out && o.controller == opponent && game.has_type(id, CardType::Planeswalker)
        })
        .collect();
    if planeswalkers.is_empty() {
        deal_damage(game, src, Target::Player(opponent), 1, false);
        return Some(());
    }
    let msg = format!("Redirect to a planeswalker controlled by {}?", log::player(opponent));
    if !choose_use(game, d, you, &msg)? {
        deal_damage(game, src, Target::Player(opponent), 1, false);
        return Some(());
    }
    let chosen = choose_cards(game, d, you, &planeswalkers, &planeswalkers, 1, 1, "")?;
    if let Some(&pw) = chosen.first() {
        deal_damage(game, src, Target::Obj(pw), 1, false);
    } else {
        deal_damage(game, src, Target::Player(opponent), 1, false);
    }
    Some(())
}
