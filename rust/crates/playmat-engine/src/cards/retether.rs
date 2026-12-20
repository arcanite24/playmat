//! Retether: "Return each Aura card from your graveyard to the battlefield. Only creatures can be enchanted this way."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Retether.RetetherEffect", apply)];

/// Returns each Aura card in the controller's graveyard that can legally enchant a creature to the battlefield
/// attached to a chosen creature.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let auras: Vec<ObjId> = game
        .player(you)
        .graveyard
        .iter()
        .copied()
        .filter(|&c| game.obj(c).def.types.contains(&CardType::Enchantment) && game.obj(c).def.has_subtype("Aura"))
        .collect();
    let mut aura_map: Vec<(ObjId, ObjId, u32)> = Vec::new();
    for aura in auras {
        let fits: Vec<ObjId> = game
            .battlefield
            .iter()
            .copied()
            .filter(|&p| {
                !game.obj(p).phased_out
                    && game.has_type(p, CardType::Creature)
                    && !game.protected_from(p, aura)
                    && can_attach(game, you, aura, p)
            })
            .collect();
        if fits.is_empty() {
            if log::kept(game) {
                log::inform(game, format!("No valid creature targets for {}", log::object(game, aura)));
            }
            continue;
        }
        if let Some(&to) = choose_cards_rounds(game, d, you, &fits, 1, 1)?.first() {
            if game.obj(to).zone == Zone::Battlefield && !game.protected_from(to, aura) {
                aura_map.push((aura, to, game.obj(to).zcc));
            }
        }
    }
    for (aura, to, to_zcc) in aura_map {
        if game.obj(aura).zone == Zone::Graveyard
            && game.obj(to).zone == Zone::Battlefield
            && game.obj(to).zcc == to_zcc
        {
            game.attach_entering = Some((aura, to, to_zcc));
            put_onto_battlefield(game, d, aura, you);
            if game.attach_entering.is_some_and(|(a, _, _)| a == aura) {
                game.attach_entering = None;
            }
            if d.stopped() {
                return None;
            }
        }
    }
    Some(())
}

/// Checks whether an Aura card's spell target filter matches `to`.
fn can_attach(game: &Game, you: Seat, card: ObjId, to: ObjId) -> bool {
    game.obj(card).def.spell.targets.iter().any(|t| match t {
        TargetDef::TargetPermanent { filter, .. } => game.filter_matches(filter, you, Some(card), to),
        t => possible_targets(game, you, t, Some(card)).1.contains(&to),
    })
}
