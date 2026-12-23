//! Hit // Run (Hit): "Target player sacrifices an artifact or creature. Hit deals damage to that player equal to that
//! permanent's mana value."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("HitRun.HitEffect", apply),
    Handler::effect("HitRun.RunEffect", run_effect),
];

/// The targeted player chooses and sacrifices an artifact or creature they control, then takes damage equal to its MV.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(p) = cx.player(0) else { return Some(()) };
    let possible: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&o| {
            game.obj(o).controller == p
                && !game.obj(o).phased_out
                && (game.has_type(o, crate::card::CardType::Artifact)
                    || game.has_type(o, crate::card::CardType::Creature))
        })
        .collect();
    if possible.is_empty() {
        return Some(());
    }
    let rule = item_rule(game, cx.item);
    let chosen = choose_cards(game, d, p, &possible, &possible, 1, 1, &rule)?;
    if let Some(&perm) = chosen.first() {
        if game.obj(perm).zone == Zone::Battlefield {
            let mv = game.obj(perm).def.mana_value() as i32;
            sacrifice(game, perm);
            if mv > 0 {
                deal_damage(game, cx.source_id(), Target::Player(p), mv, false);
            }
        }
    }
    Some(())
}

/// Attacking creatures you control get +1/+0 until end of turn for each other attacking creature.
fn run_effect(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let mine: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| {
            let o = game.obj(id);
            o.controller == you && o.attacking.is_some() && game.has_type(id, CardType::Creature)
        })
        .collect();
    if mine.len() <= 1 {
        return Some(());
    }
    let boost = (mine.len() - 1) as i32;
    let e = EffectDef::BoostTargetEffect {
        power: crate::card::Amount::Fixed(boost),
        toughness: crate::card::Amount::Fixed(0),
        duration: crate::card::Duration::EndOfTurn,
    };
    for id in mine {
        cx.run_on(game, d, std::slice::from_ref(&e), vec![Target::Obj(id)]);
    }
    Some(())
}
