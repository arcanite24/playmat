//! Altar of the Wretched: "When this artifact enters, you may sacrifice a nontoken creature. If you do, draw X cards,
//! then mill X cards, where X is that creature's power."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("AltarOfTheWretched.AltarOfTheWretchedEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let controller = cx.controller();
    let possible: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&p| {
            game.obj(p).controller == controller
                && game.has_type(p, CardType::Creature)
                && !game.obj(p).token
                && !game.obj(p).phased_out
        })
        .collect();
    if possible.is_empty() {
        return Some(());
    }
    let rule_text = item_rule(game, cx.item);
    let chosen = choose_cards(game, d, controller, &possible, &possible, 1, 1, &rule_text)?;
    let Some(&sac) = chosen.first() else {
        return Some(());
    };
    let power = game.power_toughness(sac).0;
    sacrifice(game, sac);
    if power > 0 {
        let n = power as usize;
        dredge_or_draw(game, d, controller, n);
        let top: Vec<ObjId> = game.player(controller).library.iter().take(n).copied().collect();
        note(game, EventKind::Milled, Some(controller), None, None, top.len() as i32);
        for c in top {
            game.move_to(c, Zone::Graveyard);
        }
    }
    Some(())
}
