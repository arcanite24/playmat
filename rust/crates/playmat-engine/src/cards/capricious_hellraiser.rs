//! Capricious Hellraiser: "When Capricious Hellraiser enters, exile three cards at random from your graveyard.
//! Choose a noncreature, nonland card from among them and copy it. You may cast the copy without paying its mana
//! cost."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("CapriciousHellraiser.CapriciousHellraiserEffect", apply)];

/// Exiles up to three cards at random from the controller's graveyard, lets the controller choose a noncreature,
/// nonland card from among the exiled cards, and if they choose to, creates a copy in exile and casts it without
/// paying its mana cost.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let mut gy = game.player(you).graveyard.to_vec();
    let mut to_exile = Vec::new();
    let mut chooseable = Vec::new();
    for _ in 0..3 {
        if gy.is_empty() {
            break;
        }
        let idx = if gy.len() < 2 { 0 } else { game.rng.next_int_bound(gy.len() as i32) as usize };
        let card = gy.remove(idx);
        if !game.has_type(card, CardType::Creature) && !game.has_type(card, CardType::Land) {
            chooseable.push(card);
        }
        to_exile.push(card);
    }
    for card in to_exile {
        game.move_to(card, Zone::Exile);
    }
    chooseable.retain(|&c| game.obj(c).zone == Zone::Exile);
    if chooseable.is_empty() {
        return Some(());
    }
    let card_to_copy = loop {
        match ask(game, d, you, &Query::Cards { objs: chooseable.clone(), required: true }) {
            Answer::Obj(o) if chooseable.contains(&o) => break o,
            Answer::Stop => return None,
            _ => {}
        }
        if d.stopped() {
            return None;
        }
    };
    let msg = format!("Cast copy of {} without paying its mana cost?", game.obj(card_to_copy).name());
    if !choose_use(game, d, you, &msg)? {
        return Some(());
    }
    let def = game.obj(card_to_copy).def.clone();
    let copy = game.create_obj(def, you, Zone::Exile);
    Arc::make_mut(&mut game.exile).push(copy);
    game.obj_mut(copy).token = true;
    cast_free_face(game, d, you, copy);
    if d.stopped() {
        return None;
    }
    // Uncast copy ceases to exist in exile
    if game.obj(copy).zone == Zone::Exile {
        Arc::make_mut(&mut game.exile).retain(|id| *id != copy);
    }
    Some(())
}
