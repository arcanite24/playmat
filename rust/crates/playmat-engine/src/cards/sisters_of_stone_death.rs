//! Sisters of Stone Death: "{2}{B}: Put a creature card exiled with Sisters of Stone Death onto the battlefield under
//! your control."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("SistersOfStoneDeath.SistersOfStoneDeathEffect", apply)];

/// Chooses a creature card exiled with the source and puts it onto the battlefield under the controller's control.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let (src, zcc) = cx.source;
    let mut all_in_exile: Vec<ObjId> = Vec::new();
    for (s, z, c) in game.exiled_for_source.iter().copied() {
        if s == src && z == zcc && game.obj(c).zone == Zone::Exile && !all_in_exile.contains(&c) {
            all_in_exile.push(c);
        }
    }
    for c in game.exile.iter().copied() {
        if game.obj(c).exiled_with == Some((src, zcc)) && !all_in_exile.contains(&c) {
            all_in_exile.push(c);
        }
    }
    if all_in_exile.is_empty() {
        return Some(());
    }
    let creatures: Vec<ObjId> =
        all_in_exile.iter().copied().filter(|c| game.has_type(*c, CardType::Creature)).collect();
    if creatures.is_empty() {
        return Some(());
    }
    let chosen = choose_cards(game, d, you, &all_in_exile, &creatures, 1, 1, "")?;
    if let Some(&card) = chosen.first() {
        enter_battlefield(game, d, card, you, false);
        if d.stopped() {
            return None;
        }
    }
    Some(())
}
