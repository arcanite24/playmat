//! Grab the Reins: "Choose one: Until end of turn, you gain control of target creature and it gains haste. Or
//! sacrifice a creature. Grab the Reins deals damage equal to that creature's power to any target. Entwine {2}{R}."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("GrabTheReins.GrabTheReinsEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let can: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| {
            game.obj(id).controller == you
                && game.has_type(id, CardType::Creature)
                && !cant_be_sacrificed(game, id)
        })
        .collect();
    if can.is_empty() {
        return Some(());
    }
    let chosen = choose_cards(game, d, you, &can, &can, 1, 1, "creature to sacrifice")?;
    let Some(&perm) = chosen.first() else {
        return Some(());
    };
    let power = game.power_toughness(perm).0;
    sacrifice(game, perm);
    if power > 0 {
        if let Some(target) = cx.target(0) {
            deal_damage(game, cx.source_id(), target, power, false);
        }
    }
    Some(())
}
