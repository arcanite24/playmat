//! Agatha's Soul Cauldron:
//! "You may spend mana as though it were mana of any color to activate abilities of creatures you control.
//! Creatures you control with +1/+1 counters on them have all activated abilities of all creature cards exiled
//! with Agatha's Soul Cauldron.
//! {T}: Exile target card from a graveyard. When a creature card is exiled this way, put a +1/+1 counter on
//! target creature you control."

use super::*;

const REFLEXIVE_HANDLER: &str = "AgathasSoulCauldron.AgathasSoulCauldronReflexiveEffect";

pub const HANDLERS: &[Handler] = &[
    Handler::as_though(
        "AgathasSoulCauldron.AgathasSoulCauldronManaEffect",
        AsThough::SpendManaAsAnyColor(spend_any_for_your_creature),
    ),
    Handler::continuous(
        "AgathasSoulCauldron.AgathasSoulCauldronAbilityEffect",
        your_creature_with_p1p1,
        Layer::Ability(exiled_activated_abilities),
    ),
    Handler::effect("AgathasSoulCauldron.AgathasSoulCauldronExileEffect", exile_from_gy),
    Handler::effect("AgathasSoulCauldron.AgathasSoulCauldronReflexiveEffect", reflexive_counter),
];

fn spend_any_for_your_creature(game: &Game, cx: &StaticCx, seat: Seat, id: ObjId) -> bool {
    if seat != cx.controller {
        return false;
    }
    let o = game.obj(id);
    o.zone == Zone::Battlefield && o.controller == cx.controller && game.has_type(id, CardType::Creature)
}

fn your_creature_with_p1p1(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    let o = game.obj(id);
    o.zone == Zone::Battlefield
        && o.controller == cx.controller
        && game.has_type(id, CardType::Creature)
        && o.counter("+1/+1") > 0
}

fn exiled_activated_abilities(game: &Game, cx: &StaticCx, _id: ObjId) -> Vec<AbilityDef> {
    let src = cx.source;
    let src_zcc = game.obj(src).zcc;
    let mut out = Vec::new();
    for &card in game.exile.iter() {
        let o = game.obj(card);
        if o.zone == Zone::Exile
            && o.exiled_with == Some((src, src_zcc))
            && o.def.types.contains(&CardType::Creature)
        {
            for ab in &o.def.abilities {
                if ab.activated().is_some() {
                    out.push(ab.clone());
                }
            }
        }
    }
    out
}

fn exile_from_gy(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(card) = cx.obj(0) else { return Some(()) };
    if game.obj(card).zone != Zone::Graveyard {
        return Some(());
    }
    let (src, zcc) = cx.source;
    game.move_to(card, Zone::Exile);
    if game.obj(card).zone != Zone::Exile {
        return Some(());
    }
    game.obj_mut(card).exiled_with = Some((src, zcc));
    if !game.obj(card).token {
        game.exiled_for_source.push((src, zcc, card));
    }
    if !game.obj(card).def.types.contains(&CardType::Creature) {
        return Some(());
    }
    let Ok(effect) = serde_json::from_value::<EffectDef>(serde_json::json!({
        "class": "CardEffect",
        "handler": REFLEXIVE_HANDLER,
    })) else {
        return Some(());
    };
    let delayed = Delayed {
        rule: "put a +1/+1 counter on target creature you control.".into(),
        sacrifice: Vec::new(),
        warp_exile: Vec::new(),
        effects: vec![effect],
        source_zcc: zcc,
        fixed: Vec::new(),
        return_tapped: Vec::new(),
        targets: Vec::new(),
        condition: None,
    };
    game.pending.push(StackItem { delayed: Some(Arc::new(delayed)), ..StackItem::spell(src, you) });
    Some(())
}

fn reflexive_counter(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let possible: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| {
            let o = game.obj(id);
            !o.phased_out && o.controller == you && game.has_type(id, CardType::Creature)
        })
        .collect();
    if possible.is_empty() {
        return Some(());
    }
    let chosen = choose_cards(game, d, you, &possible, &possible, 1, 1, "target creature you control")?;
    if let Some(&target) = chosen.first() {
        if game.obj(target).zone == Zone::Battlefield {
            put_counters(game, target, "+1/+1", 1, you);
        }
    }
    Some(())
}
