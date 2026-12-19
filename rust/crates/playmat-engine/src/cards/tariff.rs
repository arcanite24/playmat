//! Tariff: "Each player sacrifices the creature they control with the highest mana value unless they pay that creature's
//! mana cost. If two or more creatures a player controls are tied for highest, that player chooses one."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Tariff.TariffEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let start = game.active.unwrap_or(cx.controller());
    let seats = game.seats();
    let src_name = game.obj(cx.source_id()).name().to_string();
    let rule = item_rule(game, cx.item);
    for offset in 0..seats {
        let p = (start + offset) % seats;
        if game.player(p).lost {
            continue;
        }
        let creatures: Vec<ObjId> = game
            .battlefield
            .iter()
            .copied()
            .filter(|id| game.obj(*id).controller == p && game.has_type(*id, CardType::Creature))
            .collect();
        let Some(max_mv) = creatures.iter().map(|id| game.obj(*id).def.mana_value()).max() else {
            continue;
        };
        let highest: Vec<ObjId> =
            creatures.into_iter().filter(|id| game.obj(*id).def.mana_value() == max_mv).collect();
        let creature = if highest.len() == 1 {
            highest[0]
        } else {
            let picked = choose_cards(game, d, p, &highest, &highest, 1, 1, &rule)?;
            let Some(&c) = picked.first() else { continue };
            c
        };
        let mut cost = game.obj(creature).def.cost.clone();
        cost.x = 0;
        cost.text = cost.text.replace("{X}", "");
        let name = game.obj(creature).name().to_string();
        let msg = format!("Pay {} (otherwise sacrifice {name})?", cost.text);
        let wants_pay = choose_use(game, d, p, &msg)?;
        if wants_pay && pay_mana(game, d, p, &cost) {
            if log::kept(game) {
                log::inform(game, format!("{src_name}: {} has paid", log::player(p)));
            }
            continue;
        }
        if d.stopped() {
            return None;
        }
        if log::kept(game) {
            log::inform(game, format!("{src_name}: {} hasn't paid", log::player(p)));
        }
        sacrifice(game, creature);
    }
    Some(())
}
