//! Olorin's Searing Light: "Each opponent exiles a creature with the greatest power among creatures that player
//! controls.
//! Spell mastery - If there are two or more instant and/or sorcery cards in your graveyard, Olorin's Searing Light
//! deals damage to each opponent equal to the power of the creature they exiled."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("OlorinsSearingLight.OlorinsSearingLightEffect", apply)];

/// Has each opponent choose a creature with the greatest power among creatures they control, exiles them all, then
/// deals damage equal to each exiled creature's power to its controller if Spell Mastery holds.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let seats = game.seats();
    let rule = item_rule(game, cx.item);
    let mut to_exile: Vec<(Seat, ObjId, i32)> = Vec::new();
    for offset in 0..seats {
        let opp = (you + offset) % seats;
        if opp == you || game.player(opp).lost {
            continue;
        }
        let creatures: Vec<ObjId> = game
            .battlefield
            .iter()
            .copied()
            .filter(|&p| {
                !game.obj(p).phased_out && game.obj(p).controller == opp && game.has_type(p, CardType::Creature)
            })
            .collect();
        if creatures.is_empty() {
            continue;
        }
        let max_power = creatures.iter().map(|&p| game.power_toughness(p).0).max().unwrap_or(0);
        let greatest: Vec<ObjId> = creatures
            .into_iter()
            .filter(|&p| game.power_toughness(p).0 == max_power)
            .collect();
        let chosen = choose_cards(game, d, opp, &greatest, &greatest, 1, 1, &rule)?;
        if let Some(&perm) = chosen.first() {
            to_exile.push((opp, perm, game.power_toughness(perm).0));
        }
    }
    let mut damage_list: Vec<(Seat, i32)> = Vec::new();
    for (opp, perm, power) in to_exile {
        if game.obj(perm).zone == Zone::Battlefield {
            let ctrl = game.obj(perm).controller;
            let pwr = game.power_toughness(perm).0;
            damage_list.push((ctrl, pwr));
            game.move_to(perm, Zone::Exile);
        } else {
            damage_list.push((opp, power));
        }
    }
    let instant_sorcery_count = game
        .player(you)
        .graveyard
        .iter()
        .filter(|&&c| game.obj(c).is(CardType::Instant) || game.obj(c).is(CardType::Sorcery))
        .count();
    if instant_sorcery_count >= 2 {
        let src = cx.source_id();
        for (opp, amt) in damage_list {
            if amt > 0 && !game.player(opp).lost {
                deal_damage(game, src, Target::Player(opp), amt, false);
            }
        }
    }
    Some(())
}
