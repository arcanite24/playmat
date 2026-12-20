//! `BalanceEffect`: "Each player chooses a number of lands they control equal to the number of lands controlled by
//! the player who controls the fewest, then sacrifices the rest. Players discard cards and sacrifice creatures the
//! same way." (Balance, Magus of the Balance, Restore Balance)

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("BalanceEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let seats = game.seats();
    let players: Vec<Seat> =
        (0..seats).map(|i| (you + i) % seats).filter(|&p| !game.player(p).lost).collect();
    if players.is_empty() {
        return Some(());
    }

    balance_permanents(game, d, &players, CardType::Land, "lands to keep")?;
    balance_permanents(game, d, &players, CardType::Creature, "creatures to keep")?;

    let lowest_hand = players.iter().map(|&p| game.player(p).hand.len()).min().unwrap_or(0);
    let mut to_discard: Vec<(Seat, Vec<ObjId>)> = Vec::new();
    for &p in &players {
        let hand = game.player(p).hand.clone();
        let keep = if lowest_hand == 0 || hand.is_empty() {
            Vec::new()
        } else {
            let prev = game.player(p).auto_target_off;
            game.player_mut(p).auto_target_off = true;
            let res = choose_cards(game, d, p, &hand, &hand, lowest_hand, lowest_hand, "cards to keep");
            game.player_mut(p).auto_target_off = prev;
            res?
        };
        let disc: Vec<ObjId> = hand.into_iter().filter(|c| !keep.contains(c)).collect();
        to_discard.push((p, disc));
    }
    for (p, cards) in to_discard {
        let mut any = false;
        for c in cards {
            if game.obj(c).zone == Zone::Hand {
                discard_card(game, p, c);
                any = true;
            }
        }
        if any {
            game.discarded_cards();
        }
    }

    Some(())
}

fn balance_permanents(
    game: &mut Game,
    d: &mut dyn Decider,
    players: &[Seat],
    card_type: CardType,
    rule: &str,
) -> Option<()> {
    let lowest = players
        .iter()
        .map(|&p| {
            game.battlefield
                .iter()
                .filter(|&&o| {
                    let obj = game.obj(o);
                    obj.controller == p && !obj.phased_out && game.has_type(o, card_type)
                })
                .count()
        })
        .min()
        .unwrap_or(0);

    let mut to_sacrifice: Vec<ObjId> = Vec::new();
    for &p in players {
        let all: Vec<ObjId> = game
            .battlefield
            .iter()
            .copied()
            .filter(|&o| {
                let obj = game.obj(o);
                obj.controller == p && !obj.phased_out && game.has_type(o, card_type)
            })
            .collect();
        let keep = if lowest == 0 || all.is_empty() {
            Vec::new()
        } else {
            let prev = game.player(p).auto_target_off;
            game.player_mut(p).auto_target_off = true;
            let res = choose_cards(game, d, p, &all, &all, lowest, lowest, rule);
            game.player_mut(p).auto_target_off = prev;
            res?
        };
        let player_sacs: Vec<ObjId> = all.into_iter().filter(|o| !keep.contains(o)).collect();
        if !player_sacs.is_empty() && log::kept(game) {
            let names: Vec<String> = player_sacs.iter().map(|&o| log::object(game, o)).collect();
            log::inform(
                game,
                format!("{} chose permanents to be sacrificed: {}", log::player(p), names.join(", ")),
            );
        }
        to_sacrifice.extend(player_sacs);
    }

    for o in to_sacrifice {
        if game.obj(o).zone == Zone::Battlefield {
            sacrifice(game, o);
        }
    }
    Some(())
}
