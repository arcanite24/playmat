//! Nylea's Colossus: "Constellation - Whenever Nylea's Colossus or another enchantment you control enters, double
//! target creature's power and toughness until end of turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("NyleasColossus.NyleasColossusEffect", apply)];

/// Gives the target creature +P/+T until end of turn, where P and T are its current power and toughness.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else {
        return Some(());
    };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let (power, toughness) = game.power_toughness(target);
    let zcc = game.obj(target).zcc;
    Arc::make_mut(&mut game.boosts).push(Boost {
        target,
        zcc,
        power,
        toughness,
        until_end_of_turn: true,
        until_turn_of: None,
        noncreature_too: false,
        switch: false,
    });
    Some(())
}
