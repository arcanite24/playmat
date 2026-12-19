//! Liberated Livestock: "When this creature dies, create a 1/1 white Cat creature token with lifelink, a 1/1 white
//! Bird creature token with flying, and a 2/4 white Ox creature token. For each of those tokens, you may put an Aura
//! card from your hand and/or graveyard onto the battlefield attached to it."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("LiberatedLivestock.LiberatedLivestockEffect", apply)
    .tokens(&["Cat11LifelinkToken", "BirdToken", "OxToken"])];

/// Whether `aura` is an Aura card whose enchant restriction allows it to attach to `target`.
fn aura_can_enchant(game: &Game, aura: ObjId, you: Seat, target: ObjId) -> bool {
    if !game.has_subtype(aura, "Aura") {
        return false;
    }
    if game.obj(target).zone == Zone::Battlefield && game.protected_from(target, aura) {
        return false;
    }
    let Some(tdef) = game.obj(aura).def.spell.targets.first() else {
        return false;
    };
    match tdef {
        TargetDef::TargetPermanent { filter, .. } | TargetDef::TargetPermanentOrPlayer { filter, .. } => {
            game.filter_matches(filter, you, Some(aura), target)
        }
        _ => false,
    }
}

/// Creates the three tokens, then for each still on the battlefield lets the controller attach an Aura from their
/// hand or graveyard to it.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let mut created: Vec<ObjId> = Vec::new();
    for token in cx.tokens {
        let before: Vec<ObjId> = game.battlefield.iter().copied().collect();
        cx.create_tokens(game, d, token, 1);
        if d.stopped() {
            return None;
        }
        for id in game.battlefield.iter().copied() {
            if !before.contains(&id) && game.obj(id).token && !created.contains(&id) {
                created.push(id);
            }
        }
    }
    for tok in created {
        if game.obj(tok).zone != Zone::Battlefield {
            continue;
        }
        let mut auras: Vec<ObjId> = Vec::new();
        for &c in game.player(you).hand.iter().chain(game.player(you).graveyard.iter()) {
            if aura_can_enchant(game, c, you, tok) {
                auras.push(c);
            }
        }
        if auras.is_empty() {
            continue;
        }
        let prompt = format!("Aura from your hand or graveyard that can attach to {}", game.obj(tok).name());
        let picked = choose_cards(game, d, you, &auras, &auras, 0, 1, &prompt)?;
        if let Some(&aura) = picked.first() {
            if game.obj(tok).zone == Zone::Battlefield && !game.protected_from(tok, aura) {
                let tok_zcc = game.obj(tok).zcc;
                game.attach_entering = Some((aura, tok, tok_zcc));
                enter_battlefield(game, d, aura, you, false);
                if game.attach_entering.is_some_and(|(a, _, _)| a == aura) {
                    game.attach_entering = None;
                }
                if d.stopped() {
                    return None;
                }
            }
        }
    }
    Some(())
}
