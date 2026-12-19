//! Disciple of Freyalise: "When Disciple of Freyalise enters, you may sacrifice another creature. If you do, you gain X life and draw X cards, where X is that creature's power."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("DiscipleOfFreyalise.DiscipleOfFreyaliseEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let controller = cx.controller();
    let src = cx.source_id();
    let possible: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&o| o != src && game.obj(o).controller == controller && game.has_type(o, CardType::Creature))
        .collect();
    if possible.is_empty() {
        return Some(());
    }
    if !choose_use(game, d, controller, "Sacrifice another creature?")? {
        return Some(());
    }
    let rule = item_rule(game, cx.item);
    let chosen = choose_cards(game, d, controller, &possible, &possible, 1, 1, &rule)?;
    let Some(&sac) = chosen.first() else {
        return Some(());
    };
    let x = game.power_toughness(sac).0;
    sacrifice(game, sac);
    if x > 0 {
        gain_life(game, controller, x);
        dredge_or_draw(game, d, controller, x as usize);
        if d.stopped() {
            return None;
        }
    }
    Some(())
}
