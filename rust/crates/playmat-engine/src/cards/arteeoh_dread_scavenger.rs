//! Arteeoh, Dread Scavenger: "Whenever Arteeoh deals combat damage to a player, you may exchange control of two other
//! target artifacts. When you do, create a token that's a copy of target artifact you don't control, except it's a 1/1
//! green Squirrel creature token in addition to its other colors and types."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("ArteeohDreadScavenger.ArteeohDreadScavengerEffect", apply),
    Handler::effect("ArteeohDreadScavenger.CopyEffect", copy_effect),
];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let objs = cx.objs(0);
    if objs.len() != 2 {
        return Some(());
    }
    let (a, b) = (objs[0], objs[1]);
    if game.obj(a).zone != Zone::Battlefield || game.obj(b).zone != Zone::Battlefield {
        return Some(());
    }
    let ca = game.obj(a).controller;
    let cb = game.obj(b).controller;
    if ca != cb {
        let za = game.obj(a).zcc;
        let zb = game.obj(b).zcc;
        game.control_changes.push(crate::state::ControlChange {
            target: a,
            zcc: za,
            to: cb,
            before: ca,
            until: crate::state::ControlUntil::Forever,
        });
        set_controller(game, a, cb);
        game.control_changes.push(crate::state::ControlChange {
            target: b,
            zcc: zb,
            to: ca,
            before: cb,
            until: crate::state::ControlUntil::Forever,
        });
        set_controller(game, b, ca);
    }
    let copy_def: EffectDef = serde_json::from_value(serde_json::json!({
        "class": "CardEffect",
        "handler": "ArteeohDreadScavenger.CopyEffect",
    }))
    .expect("Arteeoh copy effect");
    let delayed = Delayed {
        rule: "When you do, create a token that's a copy of target artifact you don't control, except it's a 1/1 green Squirrel creature token in addition to its other colors and types.".into(),
        sacrifice: Vec::new(),
        warp_exile: Vec::new(),
        effects: vec![copy_def],
        source_zcc: cx.source.1,
        fixed: Vec::new(),
        return_tapped: Vec::new(),
        targets: vec![TargetDef::TargetPermanent {
            filter: Filter(vec![Pred::Type { t: CardType::Artifact }, Pred::Controller { who: "opponent".into() }]),
            min: 1,
            max: 1,
            distribute: None,
            x_count: false,
            count: None,
        }],
        condition: None,
    };
    game.pending.push(StackItem { delayed: Some(Arc::new(delayed)), ..StackItem::spell(cx.source_id(), cx.controller()) });
    Some(())
}

fn copy_effect(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else { return Some(()) };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let mods = |def: &mut CardDef| {
        if !def.types.contains(&CardType::Creature) {
            def.types.push(CardType::Creature);
        }
        def.remove_pt_cda();
        def.power = 1;
        def.toughness = 1;
        if !def.colors.contains(&Color::G) {
            def.colors.push(Color::G);
        }
        if !def.subtypes.iter().any(|s| s == "Squirrel") {
            def.subtypes.push("Squirrel".into());
        }
    };
    token_copy_modified(game, d, target, cx.controller(), 1, &mods);
    Some(())
}
