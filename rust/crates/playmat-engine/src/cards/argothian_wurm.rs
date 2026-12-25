//! Argothian Wurm: "When Argothian Wurm enters, any player may sacrifice a land. If a player does, put Argothian
//! Wurm on top of its owner's library."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ArgothianWurm.ArgothianWurmEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let rule = item_rule(game, cx.item);
    let mut paid = false;
    for offset in 0..game.seats() {
        let p = (you + offset) % game.seats();
        if game.player(p).lost {
            continue;
        }
        let lands: Vec<ObjId> = game
            .battlefield
            .iter()
            .copied()
            .filter(|&id| !game.obj(id).phased_out && game.obj(id).controller == p && game.has_type(id, CardType::Land))
            .collect();
        if lands.is_empty() {
            continue;
        }
        if !choose_use(game, d, p, "Sacrifice a land?")? {
            continue;
        }
        let chosen = choose_cards(game, d, p, &lands, &lands, 1, 1, &rule)?;
        if let Some(&land) = chosen.first() {
            if game.obj(land).zone == Zone::Battlefield {
                sacrifice(game, land);
                paid = true;
            }
        }
    }
    if paid && cx.source_on_battlefield(game) {
        let owner = game.obj(src).owner;
        game.move_to(src, Zone::Library);
        game.player_mut(owner).library.retain(|&c| c != src);
        game.player_mut(owner).library.insert(0, src);
    }
    Some(())
}
