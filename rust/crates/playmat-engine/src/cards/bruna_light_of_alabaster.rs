//! Bruna, Light of Alabaster: "Flying, vigilance. Whenever Bruna, Light of Alabaster attacks or blocks, you may
//! attach to it any number of Auras on the battlefield and you may put onto the battlefield attached to it any number
//! of Aura cards that could enchant it from your graveyard and/or hand."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("BrunaLightOfAlabaster.BrunaLightOfAlabasterEffect", apply)];

/// Whether `aura` is an Aura that can legally enchant `target`.
fn aura_can_enchant(game: &Game, aura: ObjId, you: Seat, target: ObjId) -> bool {
    if !game.has_type(aura, CardType::Enchantment) || !game.has_subtype(aura, "Aura") {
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

/// Lets the controller choose Auras from the battlefield, then hand, then graveyard to attach to Bruna.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let src_zcc = cx.source.1;
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let mut from_bf: Vec<ObjId> = Vec::new();
    loop {
        let pool: Vec<ObjId> = game
            .battlefield
            .iter()
            .copied()
            .filter(|&a| {
                !from_bf.contains(&a)
                    && game.obj(a).attached_to.map(|(o, _)| o) != Some(src)
                    && aura_can_enchant(game, a, you, src)
            })
            .collect();
        if pool.is_empty() || !choose_use(game, d, you, "Attach an Aura from the battlefield?")? {
            break;
        }
        let picked = choose_cards(game, d, you, &pool, &pool, 1, 1, "")?;
        if let Some(&aura) = picked.first() {
            from_bf.push(aura);
        }
    }
    let mut from_zones: Vec<ObjId> = Vec::new();
    loop {
        let pool: Vec<ObjId> = game
            .player(you)
            .hand
            .iter()
            .copied()
            .filter(|&a| !from_zones.contains(&a) && aura_can_enchant(game, a, you, src))
            .collect();
        if pool.is_empty() || !choose_use(game, d, you, "Attach an Aura from your hand?")? {
            break;
        }
        let picked = choose_cards(game, d, you, &pool, &pool, 1, 1, "")?;
        match picked.first() {
            Some(&aura) => from_zones.push(aura),
            None => break,
        }
    }
    loop {
        let pool: Vec<ObjId> = game
            .player(you)
            .graveyard
            .iter()
            .copied()
            .filter(|&a| !from_zones.contains(&a) && aura_can_enchant(game, a, you, src))
            .collect();
        if pool.is_empty() || !choose_use(game, d, you, "Attach an Aura from your graveyard?")? {
            break;
        }
        let picked = choose_cards(game, d, you, &pool, &pool, 1, 1, "")?;
        match picked.first() {
            Some(&aura) => from_zones.push(aura),
            None => break,
        }
    }
    for aura in from_bf {
        if game.obj(aura).zone == Zone::Battlefield && cx.source_on_battlefield(game) {
            game.attach_to(aura, src, src_zcc);
        }
    }
    for aura in from_zones {
        let zone = game.obj(aura).zone;
        if (zone == Zone::Hand || zone == Zone::Graveyard) && cx.source_on_battlefield(game) {
            game.attach_entering = Some((aura, src, src_zcc));
            enter_battlefield(game, d, aura, you, false);
            if game.attach_entering.is_some_and(|(a, _, _)| a == aura) {
                game.attach_entering = None;
            }
            if d.stopped() {
                return None;
            }
            if game.obj(aura).zone == Zone::Battlefield
                && game.obj(aura).attached_to.map(|(o, _)| o) != Some(src)
                && cx.source_on_battlefield(game)
            {
                game.attach_to(aura, src, src_zcc);
            }
        }
    }
    Some(())
}
