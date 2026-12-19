//! Shadow Kin: "Flash. At the beginning of your upkeep, each player mills three cards. You may exile a creature
//! card from among the cards milled this way. If you do, Shadow Kin becomes a copy of that card, except it has this
//! ability."

use super::*;

const EFFECT: &str = "ShadowKin.ShadowKinEffect";

pub const HANDLERS: &[Handler] = &[Handler::effect("ShadowKin.ShadowKinEffect", apply)];

/// Each player mills three cards; the controller may exile a creature card from among the milled cards, and if they
/// do while Shadow Kin is still on the battlefield, Shadow Kin becomes a copy of that card with this upkeep ability.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let seats = game.seats();
    let mut milled: Vec<ObjId> = Vec::new();
    for offset in 0..seats {
        let p = (you + offset) % seats;
        if game.player(p).lost {
            continue;
        }
        let top: Vec<ObjId> = game.player(p).library.iter().take(3).copied().collect();
        if !top.is_empty() {
            note(game, EventKind::Milled, Some(p), None, None, top.len() as i32);
        }
        for c in top {
            game.move_to(c, Zone::Graveyard);
            if game.obj(c).zone == Zone::Graveyard {
                milled.push(c);
            }
        }
    }
    if milled.is_empty() {
        return Some(());
    }
    let possible: Vec<ObjId> = milled.iter().copied().filter(|&c| game.has_type(c, CardType::Creature)).collect();
    let rule = item_rule(game, cx.item);
    let chosen = choose_cards(game, d, you, &milled, &possible, 0, 1, &rule)?;
    let Some(&card) = chosen.first() else {
        return Some(());
    };
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let mine = |a: &AbilityDef| match a {
        AbilityDef::TriggeredAbility { effects, .. } => {
            effects.iter().any(|e| matches!(e, EffectDef::CardEffect { handler, .. } if handler.java() == EFFECT))
        }
        _ => false,
    };
    let Some(ability) = game.obj(src).def.abilities.iter().find(|a| mine(a)).cloned() else {
        return Some(());
    };
    game.move_to(card, Zone::Exile);
    let mut copy = (*game.obj(card).copiable()).clone();
    copy.abilities.push(ability);
    let copy = Arc::new(copy);
    let o = game.obj_mut(src);
    if o.printed_def.is_none() {
        o.printed_def = Some(o.def.clone());
    }
    o.copied_def = Some(copy.clone());
    o.def = copy;
    Some(())
}
