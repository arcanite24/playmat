//! Journey for the Elixir: "Search your library and graveyard for a basic land card and a card named Jiang Yanggu,
//! reveal them, put them into your hand, then shuffle."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("JourneyForTheElixir.JourneyForTheElixirEffect", apply)];

const TARGET_NAME: &str = "Jiang Yanggu";

fn is_basic_land(game: &Game, id: ObjId) -> bool {
    let o = game.obj(id);
    o.is(CardType::Land) && o.def.supertypes.iter().any(|s| s == "BASIC")
}

fn is_jiang_yanggu(game: &Game, id: ObjId) -> bool {
    game.obj(id).name() == TARGET_NAME
}

fn pick_pair(game: &mut Game, d: &mut dyn Decider, you: Seat, all_cards: &[ObjId]) -> Option<Vec<ObjId>> {
    let mut chosen: Vec<ObjId> = Vec::new();
    while chosen.len() < 2 {
        let has_land = chosen.iter().any(|&c| is_basic_land(game, c));
        let has_jiang = chosen.iter().any(|&c| is_jiang_yanggu(game, c));
        let left: Vec<ObjId> = all_cards
            .iter()
            .copied()
            .filter(|&c| {
                !chosen.contains(&c)
                    && ((!has_land && is_basic_land(game, c)) || (!has_jiang && is_jiang_yanggu(game, c)))
            })
            .collect();
        if let Some((_, so_far)) = &mut game.searching {
            so_far.clone_from(&chosen);
        }
        let prev_progress = game.target_progress.take();
        game.target_progress = Some(crate::state::TargetProgress {
            chosen_players: Vec::new(),
            chosen_objs: chosen.clone(),
            can_done: chosen.len() >= 2 || left.is_empty(),
        });
        let answer = ask(game, d, you, &Query::Cards { objs: left.clone(), required: !left.is_empty() });
        game.target_progress = prev_progress;
        match answer {
            Answer::Obj(o) if chosen.contains(&o) => chosen.retain(|c| *c != o),
            Answer::Obj(o) if left.contains(&o) => chosen.push(o),
            Answer::Stop => return None,
            Answer::Obj(_) | Answer::Player(_) | Answer::Unknown => {}
            _ => break,
        }
        if d.stopped() {
            return None;
        }
    }
    if chosen.len() < 2 {
        return Some(Vec::new());
    }
    Some(chosen)
}

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let mut all_cards: Vec<ObjId> = game.player(you).library.clone();
    all_cards.extend(game.player(you).graveyard.iter().copied());
    if all_cards.is_empty() {
        return Some(());
    }
    game.searching = Some((all_cards.clone(), Vec::new()));
    let chosen = pick_pair(game, d, you, &all_cards);
    game.searching = None;
    let chosen = chosen?;
    if chosen.len() != 2 {
        return Some(());
    }
    let cards = chosen.iter().map(|&c| (c, game.obj(c).zone)).collect();
    game.revealed.push(crate::state::Revealed {
        source: cx.source_id(),
        zcc: cx.source.1,
        paren: false,
        cards,
    });
    for c in chosen {
        game.move_to(c, Zone::Hand);
    }
    let mut library = game.player(you).library.clone();
    game.rng.shuffle(&mut library);
    game.player_mut(you).library = library;
    Some(())
}
