//! Chandra, Legacy of Fire: "+1: Add {R} for each planeswalker you control."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("ChandraLegacyOfFire.ChandraLegacyOfFireManaEffect", apply),
    Handler::effect("ChandraLegacyOfFire.ChandraLegacyOfFireExileEffect", exile_effect),
];

/// Adds {R} to the controller's mana pool for each planeswalker they control.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let count = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| {
            !game.obj(id).phased_out
                && game.obj(id).controller == you
                && game.has_type(id, CardType::Planeswalker)
        })
        .count() as u32;
    if count > 0 {
        let snow = game.is_snow(cx.source_id());
        let mana = Mana::of(Color::R, count);
        game.player_mut(you).add_pool_mana(mana, snow, false);
    }
    Some(())
}

/// Removes a loyalty counter from each of any number of permanents you control, exiles that many cards from the top
/// of your library, and lets you play them this turn.
fn exile_effect(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let eligible: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| game.obj(id).controller == you && game.obj(id).counter("loyalty") > 0)
        .collect();
    if eligible.is_empty() {
        return Some(());
    }
    let chosen = choose_cards(
        game,
        d,
        you,
        &eligible,
        &eligible,
        0,
        eligible.len(),
        "permanents to remove a loyalty counter from",
    )?;
    let mut count = 0usize;
    for id in chosen {
        if game.obj(id).zone == Zone::Battlefield && game.obj(id).counter("loyalty") > 0 {
            game.obj_mut(id).add_counters("loyalty", -1);
            count += 1;
        }
    }
    if count == 0 {
        return Some(());
    }
    let top: Vec<ObjId> = game.player(you).library.iter().take(count).copied().collect();
    let turn = game.turn;
    for card in top {
        game.move_to(card, Zone::Exile);
        if game.obj(card).zone == Zone::Exile {
            let o = game.obj_mut(card);
            o.may_play = Some((you, turn));
            o.may_play_end_step = false;
            o.may_play_while = None;
        }
    }
    Some(())
}
