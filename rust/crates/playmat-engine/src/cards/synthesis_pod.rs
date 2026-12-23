//! Synthesis Pod: "{1}{U/P}, {T}, Exile a spell you control: Target opponent reveals cards from the top of
//! their library until they reveal a card with mana value equal to 1 plus the exiled spell's mana value. Exile
//! that card, then that player shuffles. You may cast that exiled card without paying its mana cost."
//! (`SynthesisPodCost`, `SynthesisPodEffect`)

use super::*;
use crate::state::Revealed;

pub const HANDLERS: &[Handler] = &[
    Handler::pay_cost("SynthesisPod.SynthesisPodCost", can_pay, pay),
    Handler::effect("SynthesisPod.SynthesisPodEffect", apply),
];

const MV_KEY: &str = "SynthesisPod.exiledMV";

fn your_spells(game: &Game, seat: Seat) -> Vec<ObjId> {
    game.stack
        .iter()
        .filter(|i| i.controller == seat && i.ability.is_none() && i.delayed.is_none())
        .map(|i| i.card)
        .collect()
}

fn can_pay(game: &Game, cx: &PayCostCx) -> bool {
    !your_spells(game, cx.seat).is_empty()
}

fn pay(game: &mut Game, d: &mut dyn Decider, cx: &PayCostCx) -> Option<bool> {
    let spells = your_spells(game, cx.seat);
    if spells.is_empty() {
        return Some(false);
    }
    let chosen = choose_cards(game, d, cx.seat, &spells, &spells, 1, 1, "Exile a spell you control")?;
    let Some(&spell_id) = chosen.first() else { return Some(false) };
    let mv = game.obj(spell_id).def.mana_value() as i32;
    if let Some(entry) = game.watch.card_watch.iter_mut().find(|(k, id, _)| k == MV_KEY && *id == cx.source) {
        entry.2 = mv;
    } else {
        game.watch.card_watch.push((MV_KEY.to_string(), cx.source, mv));
    }
    Arc::make_mut(&mut game.stack).retain(|i| i.card != spell_id || i.ability.is_some());
    game.move_to(spell_id, Zone::Exile);
    Some(true)
}

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(opp) = cx.player(0) else { return Some(()) };
    let src = cx.source_id();
    let Some(exiled_mv) = game
        .watch
        .card_watch
        .iter()
        .find(|(k, id, _)| k == MV_KEY && *id == src)
        .map(|(_, _, v)| *v)
    else {
        return Some(());
    };
    let lib = game.player(opp).library.clone();
    let mut revealed: Vec<ObjId> = Vec::new();
    let mut found: Option<ObjId> = None;
    for card in lib {
        revealed.push(card);
        if game.obj(card).def.mana_value() as i32 == exiled_mv + 1 {
            found = Some(card);
            break;
        }
    }
    if !revealed.is_empty() {
        let zcc = game.obj(src).zcc;
        let cards = revealed.iter().map(|&c| (c, Zone::Library)).collect();
        game.revealed.push(Revealed { source: src, zcc, paren: false, cards });
    }
    if let Some(card) = found {
        game.move_to(card, Zone::Exile);
    }
    let mut shuffled = std::mem::take(&mut game.player_mut(opp).library);
    game.rng.shuffle(&mut shuffled);
    game.player_mut(opp).library = shuffled;
    if let Some(card) = found {
        if game.obj(card).zone == Zone::Exile {
            super::breaching_dragonstorm::cast_for_free(game, d, you, card, |_, _| true)?;
        }
    }
    Some(())
}
