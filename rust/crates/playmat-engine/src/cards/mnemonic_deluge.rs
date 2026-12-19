//! Mnemonic Deluge: "Exile target instant or sorcery card from a graveyard. Copy that card three times. You may cast
//! the copies without paying their mana costs. Exile Mnemonic Deluge."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("MnemonicDeluge.MnemonicDelugeEffect", apply)];

/// Exiles the targeted instant or sorcery card from a graveyard, creates three copies of it in exile, offers to cast
/// each copy without paying its mana cost, and removes uncast copies from exile.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(card) = cx.obj(0) else {
        return Some(());
    };
    if game.obj(card).zone != Zone::Graveyard {
        return Some(());
    }
    game.move_to(card, Zone::Exile);
    let def = game.obj(card).def.clone();
    let mut copies = Vec::with_capacity(3);
    for _ in 0..3 {
        let copy = game.create_obj(def.clone(), you, Zone::Exile);
        Arc::make_mut(&mut game.exile).push(copy);
        game.obj_mut(copy).token = true;
        copies.push(copy);
    }
    for &copy in &copies {
        if choose_use(game, d, you, "Cast the copied card?")? {
            cast_free_face(game, d, you, copy);
            if d.stopped() {
                return None;
            }
        }
    }
    Arc::make_mut(&mut game.exile).retain(|id| !copies.contains(id));
    Some(())
}
