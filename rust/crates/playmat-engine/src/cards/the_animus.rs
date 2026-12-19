//! The Animus: "At the beginning of your end step, exile up to one target legendary creature card from a graveyard
//! with a memory counter on it. {T}: Until your next turn, target legendary creature you control becomes a copy of
//! target creature card in exile with a memory counter on it. Activate only as a sorcery."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("TheAnimus.TheAnimusEffect", apply),
    Handler::effect("TheAnimus.TheAnimusCopyEffect", apply_copy),
];

/// Exiles the targeted legendary creature card from a graveyard and puts a memory counter on it.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(card) = cx.obj(0) else { return Some(()) };
    if game.obj(card).zone != Zone::Graveyard {
        return Some(());
    }
    game.move_to(card, Zone::Exile);
    if game.obj(card).zone == Zone::Exile {
        add_counters_by(game, card, "memory", 1, Some(you));
    }
    Some(())
}

/// Makes target legendary creature you control become a copy of target creature card in exile. Matches XMage Java,
/// which creates `new CopyEffect(Duration.EndOfTurn, copyFromPermanent.getMainCard(), target1Id)`.
fn apply_copy(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let Some(target) = cx.obj(0) else { return Some(()) };
    let Some(copy_from) = cx.obj(1) else { return Some(()) };
    if game.obj(target).zone != Zone::Battlefield || game.obj(copy_from).zone != Zone::Exile {
        return Some(());
    }
    let copy_def = game.obj(copy_from).def.clone();
    become_copy_until_end_of_turn(game, target, copy_def);
    Some(())
}
