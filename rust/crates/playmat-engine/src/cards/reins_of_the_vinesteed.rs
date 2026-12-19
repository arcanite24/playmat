//! Reins of the Vinesteed: "Enchant creature. Enchanted creature gets +2/+2. When enchanted creature dies, you may
//! return Reins of the Vinesteed from your graveyard to the battlefield attached to a creature that shares a creature
//! type with that creature."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ReinsOfTheVinesteed.ReinsOfTheVinesteedEffect", apply)];

/// Returns this Aura from the graveyard to the battlefield attached to a chosen creature that shares a creature type
/// with the creature that just died.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let aura = cx.source_id();
    let aura_obj = game.obj(aura);
    if aura_obj.zone != Zone::Graveyard
        || (aura_obj.zcc != cx.source.1 && aura_obj.zcc != cx.source.1 + 1)
    {
        return Some(());
    }
    let Some((dead, _)) = aura_obj.lki_attached_to.or(aura_obj.attached_to) else {
        return Some(());
    };
    let fits: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&p| {
            !game.obj(p).phased_out
                && game.has_type(p, CardType::Creature)
                && !game.protected_from(p, aura)
                && super::invasion_of_new_capenna::share_creature_types(game, dead, p)
        })
        .collect();
    if fits.is_empty() {
        return Some(());
    }
    let chosen = choose_cards(game, d, you, &fits, &fits, 1, 1, "")?;
    let Some(&to) = chosen.first() else {
        return Some(());
    };
    if game.obj(to).zone != Zone::Battlefield || game.protected_from(to, aura) {
        return Some(());
    }
    let to_zcc = game.obj(to).zcc;
    game.attach_entering = Some((aura, to, to_zcc));
    put_onto_battlefield(game, d, aura, you);
    if game.attach_entering.is_some_and(|(a, _, _)| a == aura) {
        game.attach_entering = None;
    }
    if d.stopped() {
        return None;
    }
    Some(())
}
