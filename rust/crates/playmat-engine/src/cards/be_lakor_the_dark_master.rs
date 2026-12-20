//! Be'lakor, the Dark Master: "Lord of Torment - Whenever another Demon you control enters, it deals damage equal to its
//! power to any target."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("BelakorTheDarkMaster.BelakorTheDarkMasterEffect", apply)];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(entering) = cx.item.entering else { return Some(()) };
    let power = if game.obj(entering).zone == Zone::Battlefield {
        game.power_toughness(entering).0
    } else {
        game.obj(entering).power_lki.unwrap_or_else(|| game.power_toughness(entering).0)
    };
    if power < 1 {
        return Some(());
    }
    let Some(target) = cx.target(0) else { return Some(()) };
    deal_damage(game, entering, target, power, false);
    Some(())
}
