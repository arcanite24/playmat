//! Raiding Party: "Sacrifice an Orc: Each player may tap any number of untapped white creatures they control. For each
//! creature tapped this way, that player chooses up to two Plains. Then destroy all Plains that weren't chosen this
//! way by any player."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("RaidingParty.RaidingPartyEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let seats = game.seats();
    let controller = cx.controller();
    let mut plains_to_save: Vec<ObjId> = Vec::new();
    for k in 0..seats {
        let player = (controller + k) % seats;
        let creatures: Vec<ObjId> = game
            .battlefield
            .iter()
            .copied()
            .filter(|&p| {
                game.obj(p).controller == player
                    && !game.obj(p).tapped
                    && game.has_type(p, CardType::Creature)
                    && game.colors(p).contains(&Color::W)
            })
            .collect();
        let chosen = choose_cards(game, d, player, &creatures, &creatures, 0, usize::MAX, "untapped white creatures")?;
        let tapped_count = chosen.len();
        for c in chosen {
            if game.obj(c).zone == Zone::Battlefield {
                tap(game, c);
            }
        }
        if tapped_count > 0 {
            let plains: Vec<ObjId> =
                game.battlefield.iter().copied().filter(|&p| game.has_subtype(p, "Plains")).collect();
            let saved = choose_cards(game, d, player, &plains, &plains, 0, tapped_count * 2, "Plains")?;
            for pl in saved {
                if !plains_to_save.contains(&pl) {
                    plains_to_save.push(pl);
                }
                if log::kept(game) {
                    let src_name = log::object(game, cx.source_id());
                    log::inform(
                        game,
                        format!(
                            "{} chose {} to not be destroyed by {}",
                            log::player(player),
                            log::object(game, pl),
                            src_name
                        ),
                    );
                }
            }
        }
    }
    let to_destroy: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&p| game.has_subtype(p, "Plains") && !plains_to_save.contains(&p))
        .collect();
    for pl in to_destroy {
        if game.obj(pl).zone == Zone::Battlefield {
            destroy(game, pl);
        }
    }
    Some(())
}
