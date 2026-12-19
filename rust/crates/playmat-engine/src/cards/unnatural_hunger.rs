//! Unnatural Hunger: "At the beginning of the upkeep of enchanted creature's controller, Unnatural Hunger deals
//! damage to that player equal to that creature's power unless they sacrifice another creature."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("UnnaturalHunger.UnnaturalHungerEffect", apply)];

/// Lets the enchanted creature's controller sacrifice another creature to prevent damage equal to the enchanted
/// creature's power; otherwise deals that much damage to that player from the Aura.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let src = cx.source_id();
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let Some((attached_to, attached_zcc)) = game.obj(src).attached_to else {
        return Some(());
    };
    if game.obj(attached_to).zone != Zone::Battlefield || game.obj(attached_to).zcc != attached_zcc {
        return Some(());
    }
    let victim = game.obj(attached_to).controller;
    let dmg = game.power_toughness(attached_to).0;
    let others: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&o| {
            !game.obj(o).phased_out
                && o != attached_to
                && game.obj(o).controller == victim
                && game.has_type(o, CardType::Creature)
        })
        .collect();
    let mut paid = false;
    if !others.is_empty() {
        let msg = format!("Sacrifice another creature to prevent {dmg} damage?");
        if choose_use(game, d, victim, &msg)? {
            let chosen = choose_cards(game, d, victim, &others, &others, 1, 1, &item_rule(game, cx.item))?;
            if let Some(&creature) = chosen.first() {
                sacrifice(game, creature);
                paid = true;
            }
        }
    }
    if !paid && dmg > 0 {
        deal_damage(game, src, Target::Player(victim), dmg, false);
    }
    Some(())
}
