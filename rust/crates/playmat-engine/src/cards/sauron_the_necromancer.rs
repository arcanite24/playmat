//! Sauron, the Necromancer: "Menace. Whenever Sauron, the Necromancer attacks, exile target creature card from your
//! graveyard. Create a tapped and attacking token that's a copy of that card, except it's a 3/3 black Wraith with
//! menace. At the beginning of the next end step, exile that token unless Sauron is your Ring-bearer."

use super::*;

const EXILE_UNLESS_RING_BEARER: &str = "SauronTheNecromancer.ExileUnlessRingBearerEffect";

pub const HANDLERS: &[Handler] = &[
    Handler::effect("SauronTheNecromancer.SauronTheNecromancerEffect", apply),
    Handler::effect(EXILE_UNLESS_RING_BEARER, exile_unless_ring_bearer),
];

/// Exiles the targeted creature card from your graveyard, creates a tapped and attacking 3/3 black Wraith token copy
/// with menace, and schedules a next-end-step delayed trigger to exile it unless Sauron is your Ring-bearer.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(card) = cx.obj(0) else { return Some(()) };
    if game.obj(card).zone != Zone::Graveyard {
        return Some(());
    }
    game.move_to(card, Zone::Exile);
    if game.obj(card).zone != Zone::Exile {
        return Some(());
    }
    let mods = |def: &mut CardDef| {
        def.colors = vec![Color::B];
        if !def.subtypes.iter().any(|s| s == "Wraith") {
            def.subtypes.push("Wraith".into());
        }
        def.remove_pt_cda();
        def.power = 3;
        def.toughness = 3;
        if !def.abilities.contains(&AbilityDef::MenaceAbility) {
            def.abilities.push(AbilityDef::MenaceAbility);
        }
    };
    let made = token_copy_modified(game, d, card, you, 1, &mods);
    if d.stopped() {
        return None;
    }
    for &t in &made {
        if game.obj(t).zone == Zone::Battlefield {
            game.obj_mut(t).tapped = true;
        }
    }
    if game.active == Some(you) {
        for &t in &made {
            if game.obj(t).zone != Zone::Battlefield {
                continue;
            }
            let defender = game.opponent(you);
            let pw = choose_defender(game, d, you, defender)?;
            let o = game.obj_mut(t);
            o.attacking = Some(defender);
            o.attacking_pw = pw;
            join_combat(game, t);
        }
    }
    let fixed: Vec<(ObjId, u32)> = made
        .into_iter()
        .filter(|&t| game.obj(t).zone == Zone::Battlefield)
        .map(|t| (t, game.obj(t).zcc))
        .collect();
    let exile_effect: EffectDef = serde_json::from_value(serde_json::json!({
        "class": "CardEffect",
        "handler": EXILE_UNLESS_RING_BEARER,
    }))
    .ok()?;
    let delayed = Delayed {
        rule: "At the beginning of the next end step, exile that token unless {this} is your Ring-bearer.".into(),
        sacrifice: Vec::new(),
        warp_exile: Vec::new(),
        effects: vec![exile_effect],
        source_zcc: cx.source.1,
        fixed,
        return_tapped: Vec::new(),
        targets: Vec::new(),
        condition: None,
    };
    game.at_next_end_step
        .push(StackItem { delayed: Some(Arc::new(delayed)), ..StackItem::spell(cx.source_id(), you) });
    Some(())
}

/// Exiles the fixed tokens unless Sauron is still the same permanent on the battlefield and is your Ring-bearer.
fn exile_unless_ring_bearer(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let src = game.obj(cx.source_id());
    if src.zone == Zone::Battlefield && src.zcc == cx.source.1 && src.ring_bearer {
        return Some(());
    }
    for t in cx.objs(0) {
        if game.obj(t).zone == Zone::Battlefield {
            game.move_to(t, Zone::Exile);
        }
    }
    Some(())
}
