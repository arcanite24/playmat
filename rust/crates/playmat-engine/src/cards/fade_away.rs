//! Fade Away: "For each creature, its controller sacrifices a permanent unless they pay {1}."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("FadeAway.FadeAwayEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let controller = cx.controller();
    let seats = game.seats();
    for offset in 0..seats {
        let player = (controller + offset) % seats;
        if game.player(player).lost {
            continue;
        }
        let creatures = game
            .battlefield
            .iter()
            .filter(|&&p| game.obj(p).controller == player && game.has_type(p, CardType::Creature))
            .count();
        if creatures == 0 {
            if log::kept(game) {
                log::inform(game, format!("{} has no creatures", log::player(player)));
            }
            continue;
        }
        let mut pay_amount = 0usize;
        let mut paid = false;
        while !paid {
            let n = loop {
                match ask(game, d, player, &Query::Amount { min: 0, max: creatures as i32 }) {
                    Answer::Int(v) if (0..=creatures as i32).contains(&v) => break v as usize,
                    Answer::Stop => return None,
                    _ => {}
                }
                if d.stopped() {
                    return None;
                }
            };
            pay_amount = n;
            if pay_amount == 0 {
                paid = true;
            } else {
                // FadeAway.java explicitly uses cost.payOrRollback here.
                let before = game.clone();
                let cost = ManaCost {
                    generic: pay_amount as u32,
                    text: format!("{{{pay_amount}}}"),
                    ..ManaCost::default()
                };
                if pay_mana(game, d, player, &cost) {
                    paid = true;
                } else {
                    if d.stopped() {
                        return None;
                    }
                    *game = before;
                }
            }
        }
        let sacrifice_number = creatures - pay_amount;
        if log::kept(game) {
            let suffix = if sacrifice_number == 1 { "" } else { "s" };
            log::inform(
                game,
                format!("{} pays {{{pay_amount}}} and sacrifices {sacrifice_number} permanent{suffix}", log::player(player)),
            );
        }
        if sacrifice_number > 0 {
            let perms: Vec<ObjId> = game
                .battlefield
                .iter()
                .copied()
                .filter(|&p| game.obj(p).controller == player)
                .collect();
            let count = sacrifice_number.min(perms.len());
            if count > 0 {
                let chosen = choose_cards(game, d, player, &perms, &perms, count, count, "sacrifice")?;
                for perm in chosen {
                    sacrifice(game, perm);
                }
            }
        }
    }
    Some(())
}
