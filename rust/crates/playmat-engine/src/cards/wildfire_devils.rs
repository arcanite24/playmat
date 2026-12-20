//! Wildfire Devils: "When Wildfire Devils enters and at the beginning of your upkeep, choose a player at random.
//! That player exiles an instant or sorcery card from their graveyard. Copy that card. You may cast the copy without
//! paying its mana cost."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("WildfireDevils.WildfireDevilsEffect", apply)];

/// Picks a player in range at random, has them exile an instant or sorcery card from their graveyard, creates a copy
/// in exile, and offers the controller to cast that copy without paying its mana cost.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let n = game.seats();
    let players: Vec<Seat> = (0..n).rev().filter(|&p| !game.player(p).lost).collect();
    if players.is_empty() {
        return Some(());
    }
    let idx = game.rng.next_int_bound(players.len() as i32) as usize;
    let random_player = players[idx];
    log::inform(game, format!("The chosen random player is {}", log::player(random_player)));
    let gy = game.player(random_player).graveyard.clone();
    let candidates: Vec<ObjId> = gy
        .iter()
        .copied()
        .filter(|&c| game.obj(c).is(CardType::Instant) || game.obj(c).is(CardType::Sorcery))
        .collect();
    if candidates.is_empty() {
        return Some(());
    }
    let rule = item_rule(game, cx.item);
    let chosen = choose_cards(game, d, random_player, &gy, &candidates, 1, 1, &rule)?;
    let Some(&card) = chosen.first() else {
        return Some(());
    };
    if game.obj(card).zone != Zone::Graveyard {
        return Some(());
    }
    game.move_to(card, Zone::Exile);
    if game.obj(card).zone != Zone::Exile {
        return Some(());
    }
    let def = game.obj(card).def.clone();
    let copy = game.create_obj(def, you, Zone::Exile);
    Arc::make_mut(&mut game.exile).push(copy);
    game.obj_mut(copy).token = true;
    if choose_use(game, d, you, "Cast the copy of the exiled card?")? {
        cast_free(game, d, you, copy);
        if d.stopped() {
            return None;
        }
    }
    Some(())
}
