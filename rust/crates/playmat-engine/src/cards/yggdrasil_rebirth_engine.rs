//! Yggdrasil, Rebirth Engine: "When Yggdrasil enters, exile all creature cards from your graveyard. {T}: Exile the
//! top three cards of your library. {4}, {T}: Put a creature card exiled with Yggdrasil onto the battlefield under your
//! control. It gains haste until end of turn. Activate only as a sorcery."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("YggdrasilRebirthEngine.YggdrasilRebirthEngineExileAllCreaturesGraveyardEffect", exile_all),
    Handler::effect("YggdrasilRebirthEngine.YggdrasilRebirthEngineReturnCreatureEffect", return_creature),
];

/// Exiles all creature cards from your graveyard into Yggdrasil's linked exile zone.
fn exile_all(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let (src, zcc) = cx.source;
    let cards: Vec<ObjId> = game
        .player(you)
        .graveyard
        .iter()
        .copied()
        .filter(|&c| game.has_type(c, CardType::Creature))
        .collect();
    if cards.is_empty() {
        return Some(());
    }
    for c in cards {
        game.move_to(c, Zone::Exile);
        if game.obj(c).zone == Zone::Exile {
            game.obj_mut(c).exiled_with = Some((src, zcc));
            game.exiled_for_source.push((src, zcc, c));
        }
    }
    Some(())
}

/// Puts a creature card exiled with Yggdrasil onto the battlefield under your control with haste until end of turn.
fn return_creature(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let (src, zcc) = cx.source;
    let mut exile: Vec<ObjId> = Vec::new();
    for (s, z, c) in game.exiled_for_source.iter().copied() {
        if s == src && z == zcc && game.obj(c).zone == Zone::Exile && !game.obj(c).token && !exile.contains(&c) {
            exile.push(c);
        }
    }
    for c in game.exile.iter().copied() {
        if game.obj(c).exiled_with == Some((src, zcc)) && !game.obj(c).token && !exile.contains(&c) {
            exile.push(c);
        }
    }
    if exile.is_empty() {
        return Some(());
    }
    let possible: Vec<ObjId> = exile.iter().copied().filter(|&c| game.has_type(c, CardType::Creature)).collect();
    if possible.is_empty() {
        return Some(());
    }
    let rule = item_rule(game, cx.item);
    let chosen = choose_cards(game, d, you, &exile, &possible, 1, 1, &rule)?;
    let Some(&card) = chosen.first() else { return Some(()) };
    enter_battlefield(game, d, card, you, false);
    if d.stopped() {
        return None;
    }
    if game.obj(card).zone == Zone::Battlefield {
        grant(game, card, &AbilityDef::HasteAbility);
    }
    Some(())
}
