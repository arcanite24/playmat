//! Descent into Madness: "At the beginning of your upkeep, put a despair counter on Descent into Madness, then each
//! player exiles X permanents they control and/or cards from their hand, where X is the number of despair counters
//! on Descent into Madness."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("DescentIntoMadness.DescentIntoMadnessEffect", apply)];

fn players_in_range(game: &Game, you: Seat) -> Vec<Seat> {
    let n = game.seats();
    (0..n).map(|i| (you + i) % n).filter(|&p| !game.player(p).lost).collect()
}

/// Adds a despair counter if still on the battlefield, reads the despair counter count (from battlefield or LKI),
/// lets each player in turn order select that many permanents and/or cards from their hand, then exiles them.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let count: i32 = if cx.source_on_battlefield(game) {
        add_counters_by(game, src, "despair", 1, Some(you));
        game.obj(src).counters.iter().filter(|(k, _)| k == "despair").map(|(_, n)| *n).sum()
    } else {
        game.obj(src).lki_counters.iter().filter(|(k, _)| k == "despair").map(|(_, n)| *n).sum()
    };
    if count <= 0 {
        return Some(());
    }

    let rule = item_rule(game, cx.item);
    let mut selected: Vec<ObjId> = Vec::new();
    for p in players_in_range(game, you) {
        if game.player(p).lost {
            continue;
        }
        select_cards(game, d, p, &mut selected, count as usize, &rule)?;
    }

    for id in selected {
        let zone = game.obj(id).zone;
        if zone == Zone::Battlefield || zone == Zone::Hand {
            game.move_to(id, Zone::Exile);
        }
    }
    Some(())
}

fn select_cards(
    game: &mut Game,
    d: &mut dyn Decider,
    player: Seat,
    selected: &mut Vec<ObjId>,
    count: usize,
    rule: &str,
) -> Option<()> {
    let hand_len = game.player(player).hand.len();
    let perm_len = game.battlefield.iter().filter(|&&o| game.obj(o).controller == player).count();
    let mut amount = count.min(hand_len + perm_len);
    let mut cards_from_hand = 0usize;

    while !game.player(player).lost && amount > 0 {
        loop {
            let perms: Vec<ObjId> = game
                .battlefield
                .iter()
                .copied()
                .filter(|&o| game.obj(o).controller == player && !selected.contains(&o))
                .collect();
            let chosen = choose_cards(game, d, player, &perms, &perms, 0, 1, rule)?;
            let mut picked = false;
            for id in chosen {
                if !selected.contains(&id) && game.obj(id).zone == Zone::Battlefield {
                    amount -= 1;
                    if log::kept(game) {
                        let line = format!("{} selects {} from battlefield", log::player(player), log::object(game, id));
                        log::inform(game, line);
                    }
                    selected.push(id);
                    picked = true;
                }
            }
            if amount == 0 || !picked || game.player(player).lost {
                break;
            }
        }
        if amount > 0 {
            loop {
                let hand = game.player(player).hand.clone();
                if hand.is_empty() {
                    break;
                }
                let possible: Vec<ObjId> = hand.iter().copied().filter(|c| !selected.contains(c)).collect();
                let chosen = choose_cards(game, d, player, &hand, &possible, 0, 1, rule)?;
                let mut picked = false;
                if let Some(&id) = chosen.first() {
                    if game.obj(id).zone == Zone::Hand && !selected.contains(&id) {
                        selected.push(id);
                        amount -= 1;
                        cards_from_hand += 1;
                        picked = true;
                    }
                }
                if amount == 0 || !picked || game.player(player).lost {
                    break;
                }
            }
        }
        let has_perm =
            game.battlefield.iter().any(|&o| game.obj(o).controller == player && !selected.contains(&o));
        let has_hand = game.player(player).hand.iter().any(|c| !selected.contains(c));
        if !has_perm && !has_hand {
            break;
        }
    }

    if cards_from_hand > 0 && log::kept(game) {
        let noun = if cards_from_hand == 1 { "card" } else { "cards" };
        let line = format!("{} selects {cards_from_hand} {noun} from their hand", log::player(player));
        log::inform(game, line);
    }
    Some(())
}
