//! Moorland Rescuer: "When Moorland Rescuer dies, return any number of other creature cards with total power X or less
//! from your graveyard to the battlefield, where X is Moorland Rescuer's power. Exile Moorland Rescuer."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("MoorlandRescuer.MoorlandRescuerEffect", apply)];

/// Lets the controller choose any number of other creature cards in their graveyard with total power at most Moorland
/// Rescuer's last known power, puts them onto the battlefield, and then exiles Moorland Rescuer from the graveyard.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let (src, src_zcc) = cx.source;
    let x_value = cx.item.lki_power.unwrap_or_else(|| game.power_toughness(src).0);
    let mut chosen: Vec<ObjId> = Vec::new();
    if !game.player(you).graveyard.is_empty() {
        loop {
            let used: i32 = chosen.iter().map(|&c| game.power_toughness(c).0).sum();
            let can: Vec<ObjId> = game
                .player(you)
                .graveyard
                .iter()
                .copied()
                .filter(|&c| {
                    !(c == src && (game.obj(c).zcc == src_zcc || game.obj(c).zcc == src_zcc + 1))
                        && game.has_type(c, CardType::Creature)
                        && !chosen.contains(&c)
                        && used + game.power_toughness(c).0 <= x_value
                })
                .collect();
            let prev_progress = game.target_progress.take();
            game.target_progress = Some(crate::state::TargetProgress {
                chosen_players: Vec::new(),
                chosen_objs: chosen.clone(),
                can_done: true,
            });
            let answer = ask(game, d, you, &Query::Cards { objs: can.clone(), required: false });
            game.target_progress = prev_progress;
            match answer {
                Answer::Obj(o) if chosen.contains(&o) => chosen.retain(|&c| c != o),
                Answer::Obj(o) if can.contains(&o) => {
                    chosen.push(o);
                    let used: i32 = chosen.iter().map(|&c| game.power_toughness(c).0).sum();
                    let any_left = game.player(you).graveyard.iter().copied().any(|c| {
                        !(c == src && (game.obj(c).zcc == src_zcc || game.obj(c).zcc == src_zcc + 1))
                            && game.has_type(c, CardType::Creature)
                            && !chosen.contains(&c)
                            && used + game.power_toughness(c).0 <= x_value
                    });
                    if !any_left {
                        break;
                    }
                }
                Answer::Stop => return None,
                Answer::Obj(_) | Answer::Player(_) => {}
                _ => break,
            }
            if d.stopped() {
                return None;
            }
        }
    }
    if !chosen.is_empty() && !put_cards(game, d, you, &chosen, crate::card::PutCards::Battlefield) {
        return None;
    }
    let o = game.obj(src);
    if o.zone == Zone::Graveyard && (o.zcc == src_zcc || o.zcc == src_zcc + 1) {
        game.move_to(src, Zone::Exile);
    }
    Some(())
}
