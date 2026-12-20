//! Hashaton, Scarab's Fist: "Whenever you discard a creature card, you may pay {2}{U}. If you do, create a tapped
//! token that's a copy of that card, except it's a 4/4 black Zombie."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("HashatonScarabsFist.HashatonScarabsFistEffect", apply)];

/// Creates a tapped token copy of the discarded creature card, except it is a 4/4 black Zombie.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(card) = cx.item.discarded else { return Some(()) };
    if !game.obj(card).def.types.contains(&CardType::Creature) {
        return Some(());
    }
    let mut def = (*game.obj(card).copiable()).clone();
    def.remove_pt_cda();
    def.power = 4;
    def.toughness = 4;
    def.colors = vec![Color::B];
    def.subtypes = vec!["Zombie".into()];
    def.all_creature_types = false;
    let def = Arc::new(def);
    let controller = cx.controller();
    for _ in 0..token_copies(game, controller, &def) {
        let token_def = made_token(game, controller, def.clone());
        let id = game.create_obj(token_def, controller, Zone::Library);
        let o = game.obj_mut(id);
        o.token = true;
        o.trigger_order = (1 << 32) + id.0 as u64;
        enter_battlefield(game, d, id, controller, false);
        if game.obj(id).zone == Zone::Battlefield {
            game.obj_mut(id).tapped = true;
        }
    }
    Some(())
}
