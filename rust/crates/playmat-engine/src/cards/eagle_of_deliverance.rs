//! Eagle of Deliverance: "When this creature enters, put an indestructible counter on another target creature you
//! control. Draw a card if that creature's power is 2 or less."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("EagleOfDeliverance.EagleOfDeliveranceEffect", apply)];

/// Draws a card if the targeted creature's power (using last known information if it left the battlefield) is 2 or
/// less.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else {
        return Some(());
    };
    let mut power = game.power_toughness(target).0;
    if game.obj(target).zone != Zone::Battlefield {
        let lki = |name: &str| {
            game.obj(target).lki_counters.iter().filter(|(n, _)| n == name).map(|(_, k)| *k).sum::<i32>()
        };
        power += lki("+1/+1") - lki("-1/-1");
    }
    if power <= 2 {
        draw(game, cx.controller(), 1);
    }
    Some(())
}
