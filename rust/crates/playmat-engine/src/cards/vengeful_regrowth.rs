//! Vengeful Regrowth: "Return up to three target land cards from your graveyard to the battlefield tapped. Create
//! that many 4/2 green Plant Warrior creature tokens with reach. Flashback {6}{G}{G}."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("VengefulRegrowth.VengefulRegrowthEffect", apply).tokens(&["PlantWarriorToken"]),
];

/// Returns the targeted land cards still in your graveyard to the battlefield tapped, then creates a 4/2 Plant
/// Warrior token with reach for each card returned this way.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let targets: Vec<ObjId> = cx.objs(0).into_iter().filter(|&c| game.obj(c).zone == Zone::Graveyard).collect();
    if targets.is_empty() {
        return Some(());
    }
    if !put_cards(game, d, you, &targets, crate::card::PutCards::BattlefieldTapped) {
        return None;
    }
    let returned = targets.iter().filter(|&&c| game.obj(c).zone == Zone::Battlefield).count() as i32;
    if returned > 0 {
        if let Some(token) = cx.tokens.first() {
            cx.create_tokens(game, d, token, returned);
            if d.stopped() {
                return None;
            }
        }
    }
    Some(())
}
