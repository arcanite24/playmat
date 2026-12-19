//! Nomad Mythmaker: "{W}, {T}: Put target Aura card from a graveyard onto the battlefield under your control
//! attached to a creature you control."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("NomadMythmaker.NomadMythmakerEffect", apply)];

/// Chooses a creature the controller controls (not targeted) and puts the target Aura card from a graveyard onto the
/// battlefield under their control attached to it, if it can attach there.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(aura) = cx.obj(0) else {
        return Some(());
    };
    if game.obj(aura).zone != Zone::Graveyard {
        return Some(());
    }
    let creatures: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| game.obj(id).controller == you && game.has_type(id, CardType::Creature))
        .collect();
    if creatures.is_empty() {
        return Some(());
    }
    let Some(&target) = choose_cards(game, d, you, &creatures, &creatures, 1, 1, "")?.first() else {
        return Some(());
    };
    if game.obj(target).zone == Zone::Battlefield && can_attach(game, you, aura, target) {
        game.attach_entering = Some((aura, target, game.obj(target).zcc));
        put_onto_battlefield(game, d, aura, you);
        game.attach_entering = None;
        return (!d.stopped()).then_some(());
    }
    Some(())
}

/// Checks whether the Aura card's enchant target filter matches `to`.
fn can_attach(game: &Game, you: Seat, card: ObjId, to: ObjId) -> bool {
    if !game.obj(card).is(CardType::Enchantment) {
        return false;
    }
    game.obj(card).def.spell.targets.iter().any(|t| match t {
        TargetDef::TargetPermanent { filter, .. } => game.filter_matches(filter, you, Some(card), to),
        t => possible_targets(game, you, t, Some(card)).1.contains(&to),
    })
}
