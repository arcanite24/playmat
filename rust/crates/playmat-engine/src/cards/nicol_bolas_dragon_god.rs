//! Nicol Bolas, Dragon-God: "Nicol Bolas, Dragon-God has all loyalty abilities of all other planeswalkers on the
//! battlefield. +1: You draw a card. Each opponent exiles a card from their hand or a permanent they control.
//! -3: Destroy target creature or planeswalker. -8: Each opponent who doesn't control a legendary creature or
//! planeswalker loses the game."

use super::*;
use std::cell::Cell;

pub const HANDLERS: &[Handler] = &[
    Handler::continuous(
        "NicolBolasDragonGod.NicolBolasDragonGodGainAbilitiesEffect",
        affects_self,
        Layer::Ability(other_loyalty_abilities),
    ),
    Handler::effect("NicolBolasDragonGod.NicolBolasDragonGodPlusOneEffect", plus_one),
    Handler::effect("NicolBolasDragonGod.NicolBolasDragonGodMinus8Effect", minus_eight),
];

fn affects_self(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    id == cx.source && game.obj(id).zone == Zone::Battlefield
}

/// Copies all loyalty abilities from other planeswalkers on the battlefield (guarded against re-entrancy when two
/// Nicol Bolas, Dragon-God are on the battlefield).
fn other_loyalty_abilities(game: &Game, cx: &StaticCx, _id: ObjId) -> Vec<AbilityDef> {
    thread_local!(static INSIDE: Cell<bool> = const { Cell::new(false) });
    if INSIDE.with(|f| f.replace(true)) {
        return Vec::new();
    }
    let mut out = Vec::new();
    for &pw in game.battlefield.iter() {
        if pw == cx.source || !game.has_type(pw, CardType::Planeswalker) {
            continue;
        }
        for ab in &game.obj(pw).def.abilities {
            if matches!(ab, AbilityDef::LoyaltyAbility { .. }) {
                out.push(ab.clone());
            }
        }
    }
    INSIDE.with(|f| f.set(false));
    out
}

fn plus_one(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    draw(game, you, 1);
    let mut opponents = Vec::new();
    for i in 1..game.seats() {
        let opp = (you + i) % game.seats();
        if !game.player(opp).lost {
            opponents.push(opp);
        }
    }
    let mut to_exile: Vec<ObjId> = Vec::new();
    for opp in opponents {
        let hand: Vec<ObjId> = game.player(opp).hand.clone();
        let perms: Vec<ObjId> = game
            .battlefield
            .iter()
            .copied()
            .filter(|&id| game.obj(id).controller == opp)
            .collect();
        let pick_hand = match (!hand.is_empty(), !perms.is_empty()) {
            (true, true) => choose_use(game, d, opp, "Exile a card in your hand or a permanent you control?")?,
            (true, false) => true,
            (false, true) => false,
            (false, false) => continue,
        };
        if pick_hand {
            let chosen = choose_cards(game, d, opp, &hand, &hand, 1, 1, "card from your hand to exile")?;
            if let Some(&c) = chosen.first() {
                to_exile.push(c);
            }
        } else {
            let chosen = pick_objects(game, d, opp, &perms, 1, 1)?;
            if let Some(&p) = chosen.first() {
                to_exile.push(p);
            }
        }
    }
    for id in to_exile {
        let z = game.obj(id).zone;
        if z == Zone::Hand || z == Zone::Battlefield {
            game.move_to(id, Zone::Exile);
        }
    }
    Some(())
}

fn minus_eight(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let mut losers = Vec::new();
    for i in 1..game.seats() {
        let opp = (you + i) % game.seats();
        if game.player(opp).lost {
            continue;
        }
        let has_legendary = game.battlefield.iter().copied().any(|id| {
            game.obj(id).controller == opp
                && game.has_supertype(id, "LEGENDARY")
                && (game.has_type(id, CardType::Creature) || game.has_type(id, CardType::Planeswalker))
        });
        if !has_legendary {
            losers.push(opp);
        }
    }
    for opp in losers {
        game.player_mut(opp).lost = true;
    }
    Some(())
}
