//! The Meep: "Ward-Pay 3 life. Whenever The Meep attacks, you may sacrifice another creature. If you do, creatures
//! you control have base power and toughness X/X until end of turn, where X is the sacrificed creature's mana value."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("TheMeep.TheMeepEffect", apply)];

/// Optionally sacrifices another creature controlled by the controller; if one is sacrificed, sets the base power and
/// toughness of all creatures currently controlled by the controller to X/X until end of turn, where X is the
/// sacrificed creature's mana value.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let others: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&p| {
            p != src && !game.obj(p).phased_out && game.obj(p).controller == you && game.has_type(p, CardType::Creature)
        })
        .collect();
    if others.is_empty() {
        return Some(());
    }
    if !choose_use(game, d, you, "Sacrifice another creature?")? {
        return Some(());
    }
    let rule = item_rule(game, cx.item);
    let chosen = choose_cards(game, d, you, &others, &others, 0, 1, &rule)?;
    let Some(&sac) = chosen.first() else { return Some(()) };
    if game.obj(sac).zone != Zone::Battlefield {
        return Some(());
    }
    let x = game.obj(sac).def.mana_value() as i32;
    sacrifice(game, sac);
    let creatures: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&p| game.obj(p).controller == you && game.has_type(p, CardType::Creature))
        .collect();
    let at = game.timestamp();
    for o in creatures {
        let zcc = game.obj(o).zcc;
        game.base_pt_until_eot.push((o, zcc, x, x, at));
    }
    Some(())
}
