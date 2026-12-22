//! Powerbalance: "Whenever an opponent casts a spell, you may reveal the top card of your library. If you do, you may
//! cast that card without paying its mana cost if the two spells have the same mana value."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Powerbalance.PowerbalanceEffect", apply)];

/// Reveals the top card of your library and lets you cast it without paying its mana cost if its mana value matches
/// the opponent's spell that triggered Powerbalance.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let controller = cx.controller();
    let Some(Target::Obj(spell_id)) = cx.item.targets.first().and_then(|ts| ts.first()).copied() else {
        return Some(());
    };
    let spell_mv = if let Some(seen) = game.watch.spells.iter().rev().find(|s| s.card == spell_id) {
        seen.mv
    } else {
        let o = game.obj(spell_id);
        let def = o.lki_def.as_ref().unwrap_or(&o.def);
        let base = def.cost.mana_value() as i32;
        let x_add = game
            .stack
            .iter()
            .rev()
            .find(|i| i.card == spell_id && i.ability.is_none())
            .map_or(0, |i| i.x.max(0) * def.cost.x as i32);
        base + x_add
    };
    let Some(top) = game.player(controller).library.first().copied() else {
        return Some(());
    };
    game.revealed.push(crate::state::Revealed {
        source: cx.source_id(),
        zcc: cx.source.1,
        paren: false,
        cards: vec![(top, Zone::Library)],
    });
    log::inform(game, format!("{} reveals {}", game.obj(cx.source_id()).name(), log::object(game, top)));
    let top_mv = game.obj(top).def.cost.mana_value() as i32;
    if top_mv == spell_mv {
        let msg = format!("Cast {} without paying its mana cost?", log::object(game, top));
        if choose_use(game, d, controller, &msg)? {
            cast_allowed_with(game, d, controller, top, true);
            if d.stopped() {
                return None;
            }
        }
    }
    Some(())
}
