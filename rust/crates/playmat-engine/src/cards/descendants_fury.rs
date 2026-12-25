//! Descendants' Fury: "Whenever one or more creatures you control deal combat damage to a player, you may sacrifice
//! one of them. If you do, reveal cards from the top of your library until you reveal a creature card that shares a
//! creature type with the sacrificed creature. Put that card onto the battlefield and the rest on the bottom of your
//! library in a random order."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::pay_cost("DescendantsFury.DescendantsFurySacrificeCost", can_pay, pay),
    Handler::effect("DescendantsFury.DescendantsFuryEffect", apply),
];

fn eligible_damagers(game: &Game, seat: Seat) -> Vec<ObjId> {
    let damaged_player = game
        .resolving_item
        .as_ref()
        .and_then(|item| item.targets.first())
        .and_then(|g| g.first())
        .and_then(|t| if let Target::Player(p) = t { Some(*p) } else { None })
        .unwrap_or_else(|| game.opponent(seat));
    let mut out: Vec<ObjId> = Vec::new();
    for seen in &game.watch.damage {
        if !seen.combat || seen.source_controller != seat || seen.to != Target::Player(damaged_player) {
            continue;
        }
        let o = game.obj(seen.source);
        if o.zone == Zone::Battlefield
            && o.zcc == seen.source_zcc
            && o.controller == seat
            && !cant_be_sacrificed(game, seen.source)
            && !out.contains(&seen.source)
        {
            out.push(seen.source);
        }
    }
    out
}

fn can_pay(game: &Game, cx: &PayCostCx) -> bool {
    !eligible_damagers(game, cx.seat).is_empty()
}

fn pay(game: &mut Game, d: &mut dyn Decider, cx: &PayCostCx) -> Option<bool> {
    let eligible = eligible_damagers(game, cx.seat);
    if eligible.is_empty() {
        return Some(false);
    }
    let chosen = choose_cards(game, d, cx.seat, &eligible, &eligible, 0, 1, "creature to sacrifice")?;
    let Some(&id) = chosen.first() else {
        return Some(false);
    };
    let zcc = game.obj(id).zcc;
    sacrifice(game, id);
    Some(game.obj(id).zone != Zone::Battlefield || game.obj(id).zcc != zcc)
}

fn shares_type(game: &Game, sac: ObjId, card: ObjId) -> bool {
    let sac_obj = game.obj(sac);
    let sac_def = sac_obj.lki_def.as_ref().unwrap_or(&sac_obj.def);
    let card_def = &game.obj(card).def;
    if sac_def.all_creature_types || card_def.all_creature_types {
        return !card_def.subtypes.is_empty() || card_def.all_creature_types;
    }
    sac_def.subtypes.iter().any(|s| card_def.subtypes.contains(s))
}

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(&(_, sac, _)) = game.watch.sacrificed_objs.iter().rev().find(|(s, _, _)| *s == you) else {
        return Some(());
    };
    let lib = game.player(you).library.clone();
    let mut revealed: Vec<ObjId> = Vec::new();
    let mut found: Option<ObjId> = None;
    let mut rest: Vec<ObjId> = Vec::new();
    for c in lib {
        revealed.push(c);
        if game.obj(c).def.types.contains(&CardType::Creature) && shares_type(game, sac, c) {
            found = Some(c);
            break;
        }
        rest.push(c);
    }
    if !revealed.is_empty() {
        let cards: Vec<(ObjId, Zone)> = revealed.iter().map(|&c| (c, Zone::Library)).collect();
        game.revealed.push(crate::state::Revealed {
            source: cx.source_id(),
            zcc: cx.source.1,
            paren: false,
            cards,
        });
    }
    if let Some(hit) = found {
        put_onto_battlefield(game, d, hit, you);
    }
    if !rest.is_empty() {
        game.rng.shuffle(&mut rest);
        let p = game.player_mut(you);
        p.library.retain(|c| !rest.contains(c));
        p.library.extend(rest);
    }
    Some(())
}
