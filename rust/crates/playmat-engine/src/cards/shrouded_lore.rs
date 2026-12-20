//! Shrouded Lore: "Target opponent chooses a card in your graveyard. You may pay {B}. If you do, repeat this process
//! except that opponent can't choose a card already chosen for Shrouded Lore. Then put the last chosen card into your
//! hand."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ShroudedLore.ShroudedLoreEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(opp) = cx.player(0) else { return Some(()) };
    let rule = item_rule(game, cx.item);
    let Ok(cost) = crate::card::ManaCost::parse("{B}") else { return Some(()) };
    let mut chosen_so_far: Vec<ObjId> = Vec::new();
    let mut last_chosen: Option<ObjId> = None;
    loop {
        let pool: Vec<ObjId> =
            game.player(you).graveyard.iter().copied().filter(|c| !chosen_so_far.contains(c)).collect();
        if pool.is_empty() {
            break;
        }
        let picked = choose_cards(game, d, opp, &pool, &pool, 1, 1, &rule)?;
        if let Some(&c) = picked.first() {
            chosen_so_far.push(c);
            last_chosen = Some(c);
            if log::kept(game) {
                let line = format!("Shrouded Lore: {} has chosen {}", log::player(opp), log::object(game, c));
                log::inform(game, line);
            }
        }
        if !choose_use(game, d, you, "Pay {B} to choose a different card ?")? {
            break;
        }
        if !pay_mana(game, d, you, &cost) {
            break;
        }
    }
    if let Some(c) = last_chosen {
        if game.obj(c).zone == Zone::Graveyard {
            game.move_to(c, Zone::Hand);
        }
    }
    Some(())
}
