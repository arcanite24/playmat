//! Finale of Promise: "You may cast up to one target instant card and/or up to one target sorcery card from your
//! graveyard each with mana value X or less without paying their mana costs. If a card cast this way would be put into
//! your graveyard this turn, exile it instead. If X is 10 or more, copy each of those spells twice. You may choose new
//! targets for the copies."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("FinaleOfPromise.FinaleOfPromiseEffect", apply)];

/// Deduplicates targets (a split card may occupy both slots), lets the controller keep or reverse the cast order when
/// two cards remain, offers a free cast of each with exile-instead-of-graveyard, and copies each resulting spell twice
/// when X is 10 or more.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let mut cards_to_cast: Vec<ObjId> = Vec::new();
    for i in 0..cx.legal.len() {
        for id in cx.objs(i) {
            if !cards_to_cast.contains(&id) {
                cards_to_cast.push(id);
            }
        }
    }
    if cards_to_cast.is_empty() {
        return Some(());
    }
    if cards_to_cast.len() > 1 {
        let order = cards_to_cast
            .iter()
            .map(|id| game.obj(*id).def.name.as_str())
            .collect::<Vec<_>>()
            .join(" -> ");
        if !choose_use(game, d, you, &format!("Cast cards by chosen order: {order}?"))? {
            cards_to_cast.reverse();
        }
    }
    for &card in &cards_to_cast {
        let e = EffectDef::MayCastTargetCardEffect { any_mana: false, free: true, then_exile: true };
        cx.run_on(game, d, &[e], vec![Target::Obj(card)]);
        if d.stopped() {
            return None;
        }
    }
    if cx.item.x >= 10 {
        for card in cards_to_cast {
            let original = game
                .stack
                .iter()
                .find(|i| i.card == card && i.ability.is_none() && i.delayed.is_none())
                .cloned();
            if let Some(original) = original {
                for _ in 0..2 {
                    copy_spell_with(game, d, &original, you, true, false)?;
                }
            }
        }
    }
    Some(())
}
