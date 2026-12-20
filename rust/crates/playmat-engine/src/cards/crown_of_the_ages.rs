//! Crown of the Ages: "{4}, {T}: Attach target Aura attached to a creature to another creature."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("CrownOfTheAges.CrownOfTheAgesEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(aura) = cx.obj(0) else { return Some(()) };
    if game.obj(aura).zone != Zone::Battlefield {
        return Some(());
    }
    let Some(old) = game.attached(aura) else { return Some(()) };
    let candidates: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|p| *p != old && !game.obj(*p).phased_out && game.has_type(*p, CardType::Creature))
        .collect();
    if candidates.is_empty() {
        return Some(());
    }
    let chosen = choose_cards(game, d, cx.controller(), &candidates, &candidates, 1, 1, "")?;
    if let Some(&to) = chosen.first().filter(|&&to| {
        game.obj(to).zone == Zone::Battlefield
            && game.obj(aura).zone == Zone::Battlefield
            && !game.protected_from(to, aura)
    }) {
        let zcc = game.obj(to).zcc;
        game.attach_to(aura, to, zcc);
    }
    Some(())
}
