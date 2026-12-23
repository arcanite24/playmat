//! Floodgate: "Defender. When Floodgate has flying, sacrifice it. When Floodgate leaves the battlefield, it deals
//! damage equal to half the number of Islands you control, rounded down, to each nonblue creature without flying."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "Floodgate.FloodgateHasFlyingStateTriggeredAbility",
        "StateTriggeredAbility",
        has_flying,
    )
    .effects(&["new SacrificeSourceEffect()"]),
    Handler::effect("Floodgate.FloodgateDamageEffect", deal_floodgate_damage)
        .filters(&[
            "new FilterCreaturePermanent()",
            "new FilterControlledPermanent(SubType.ISLAND)",
        ]),
];

fn has_flying(game: &Game, item: &StackItem) -> bool {
    game.obj(item.card).zone == Zone::Battlefield
        && game.has_ability(item.card, &AbilityDef::FlyingAbility)
}

fn deal_floodgate_damage(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let islands = game
        .battlefield
        .iter()
        .filter(|&&id| {
            let o = game.obj(id);
            !o.phased_out && o.controller == you && game.has_subtype(id, "Island")
        })
        .count() as i32;
    let amount = islands / 2;
    if amount <= 0 {
        return Some(());
    }
    let targets: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| {
            !game.obj(id).phased_out
                && game.has_type(id, CardType::Creature)
                && !game.colors(id).contains(&Color::U)
                && !game.has_ability(id, &AbilityDef::FlyingAbility)
        })
        .collect();
    for t in targets {
        deal_damage(game, src, Target::Obj(t), amount, false);
    }
    Some(())
}
