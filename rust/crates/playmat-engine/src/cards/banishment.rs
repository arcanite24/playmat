//! Banishment: "When this enchantment enters, exile target nonland permanent an opponent controls and all other nonland
//! permanents your opponents control with the same name as that permanent until this enchantment leaves the
//! battlefield."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Banishment.BanishmentEffect", apply)];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let Some(targeted) = cx.obj(0) else { return Some(()) };
    if game.obj(targeted).zone != Zone::Battlefield {
        return Some(());
    }
    let name = game.obj(targeted).name().to_string();
    let you = cx.controller();
    let src = cx.source_id();
    let zcc = cx.source.1;
    let to_exile: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&p| {
            let ctrl = game.obj(p).controller;
            !game.has_type(p, CardType::Land)
                && game.obj(p).name() == name
                && ctrl != you
                && !game.is_ally(you, ctrl)
        })
        .collect();
    for p in to_exile {
        game.move_to(p, Zone::Exile);
        if game.obj(p).zone == Zone::Exile {
            game.exiled_until_leaves.push((src, zcc, p));
        }
    }
    Some(())
}
