//! Funeral March: "When enchanted creature leaves the battlefield, its controller sacrifices a creature."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "FuneralMarch.FuneralMarchTriggeredAbility",
        "new LeavesBattlefieldAllTriggeredAbility(new FuneralMarchEffect(), StaticFilters.FILTER_PERMANENT_CREATURE)",
        is_enchanted_creature,
    ),
    Handler::effect("FuneralMarch.FuneralMarchEffect", sacrifice_for_controller),
];

fn is_enchanted_creature(game: &Game, item: &StackItem) -> bool {
    let aura = game.obj(item.card);
    let attached = if aura.zone == Zone::Battlefield { aura.attached_to } else { aura.lki_attached_to };
    let Some((host, host_zcc)) = attached else {
        return false;
    };
    let Some(left) = item.left else {
        return false;
    };
    left == host && game.watch.left_battlefield.iter().any(|l| l.id == host && l.zcc == host_zcc)
}

fn sacrifice_for_controller(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(left) = cx.item.left else {
        return Some(());
    };
    let ctrl = game
        .watch
        .left_battlefield
        .iter()
        .rev()
        .find(|l| l.id == left)
        .map(|l| l.controller)
        .unwrap_or_else(|| game.obj(left).controller);
    if game.player(ctrl).lost {
        return Some(());
    }
    let creatures: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| {
            let o = game.obj(id);
            !o.phased_out && o.controller == ctrl && game.has_type(id, CardType::Creature) && !cant_be_sacrificed(game, id)
        })
        .collect();
    if creatures.is_empty() {
        return Some(());
    }
    let chosen = choose_cards(game, d, ctrl, &creatures, &creatures, 1, 1, "creature to sacrifice")?;
    if let Some(&id) = chosen.first() {
        if game.obj(id).zone == Zone::Battlefield {
            sacrifice(game, id);
        }
    }
    Some(())
}
