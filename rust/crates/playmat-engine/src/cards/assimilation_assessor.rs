//! Assimilation Assessor: "When this creature enters, exile target opponent's graveyard.
//! Whenever this creature attacks, assimilate a creature card exiled with it. (Put it onto the battlefield under your
//! control with a +1/+1 counter. It's a Borg artifact creature and loses all other creature types.)"

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("AssimilationAssessor.AssimilationAssessorEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let (src, zcc) = cx.source;
    let zone = if cx.item.ability.is_some() && game.obj(src).zone != Zone::Battlefield {
        (src, zcc.saturating_sub(1))
    } else {
        (src, zcc)
    };
    let mut exiled: Vec<ObjId> = Vec::new();
    for &(s, z, c) in &game.exiled_for_source {
        if s == zone.0
            && z == zone.1
            && game.obj(c).zone == Zone::Exile
            && game.obj(c).is(CardType::Creature)
            && !exiled.contains(&c)
        {
            exiled.push(c);
        }
    }
    for &c in game.exile.iter() {
        if game.obj(c).exiled_with == Some(zone) && game.obj(c).is(CardType::Creature) && !exiled.contains(&c) {
            exiled.push(c);
        }
    }
    if exiled.is_empty() {
        return Some(());
    }
    let card = if exiled.len() == 1 {
        Some(exiled[0])
    } else {
        choose_cards(game, d, you, &exiled, &exiled, 1, 1, "to assimilate")?.first().copied()
    };
    let Some(card) = card else {
        return Some(());
    };
    enter_battlefield(game, d, card, you, false);
    if d.stopped() {
        return None;
    }
    if game.obj(card).zone == Zone::Battlefield {
        let o = game.obj_mut(card);
        if o.printed_def.is_none() {
            o.printed_def = Some(o.def.clone());
        }
        let mut def = (*o.def).clone();
        if !def.types.contains(&CardType::Artifact) {
            def.types.push(CardType::Artifact);
        }
        if !def.types.contains(&CardType::Creature) {
            def.types.push(CardType::Creature);
        }
        def.all_creature_types = false;
        o.def = Arc::new(def);
        o.creature_types = Some(vec!["Borg".into()]);
        put_counters(game, card, "+1/+1", 1, you);
    }
    Some(())
}
