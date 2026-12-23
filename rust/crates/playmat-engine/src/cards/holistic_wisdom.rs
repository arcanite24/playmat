//! Holistic Wisdom: "{2}, Exile a card from your hand: Return target card from your graveyard to your hand if it
//! shares a card type with the card exiled this way."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("HolisticWisdom.HolisticWisdomEffect", apply)];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else { return Some(()) };
    if game.obj(target).zone != Zone::Graveyard {
        return Some(());
    }
    let Some(&exiled) = cx.item.cost_exiled.first() else { return Some(()) };
    let exiled_types = game.obj(exiled).def.types.clone();
    let target_types = game.obj(target).def.types.clone();
    if target_types.iter().any(|t| exiled_types.contains(t)) {
        game.move_to(target, Zone::Hand);
    }
    Some(())
}
