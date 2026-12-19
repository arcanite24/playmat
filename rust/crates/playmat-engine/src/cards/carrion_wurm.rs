//! Carrion Wurm: "Whenever Carrion Wurm attacks or blocks, any player may exile three cards from their graveyard. If
//! a player does, Carrion Wurm assigns no combat damage this turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("CarrionWurm.CarrionWurmEffect", apply)];

/// In turn order starting with the controller, each player may exile three cards from their graveyard; the first
/// player who does stops Carrion Wurm from assigning combat damage this turn.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let n = game.seats();
    let message = format!(
        "Exile three cards from your graveyard to have {} assign no combat damage?",
        log::object(game, cx.source_id())
    );
    let rule = item_rule(game, cx.item);
    for i in 0..n {
        let p = (you + i) % n;
        if game.player(p).lost {
            continue;
        }
        let gy: Vec<ObjId> = game.player(p).graveyard.clone();
        if gy.len() < 3 {
            continue;
        }
        if !choose_use(game, d, p, &message)? {
            continue;
        }
        let chosen = choose_cards(game, d, p, &gy, &gy, 3, 3, &rule)?;
        if chosen.len() == 3 {
            for c in chosen {
                game.move_to(c, Zone::Exile);
            }
            if log::kept(game) {
                let line = format!(
                    "{} exiles three cards to have {} assign no combat damage.",
                    log::player(p),
                    log::object(game, cx.source_id())
                );
                log::inform(game, line);
            }
            game.no_combat_damage.push((cx.source.0, cx.source.1, false));
            break;
        }
    }
    Some(())
}
