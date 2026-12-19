//! Lazotep Quarry: "{X}{2}, {T}, Sacrifice a Desert: Exile target creature card with mana value X from your graveyard.
//! Create a token that's a copy of it, except it's a 4/4 black Zombie. Activate only as a sorcery."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("LazotepQuarry.LazotepQuarryTargetEffect", apply)];

/// Exiles the targeted creature card from the controller's graveyard and creates a 4/4 black Zombie token copy of it.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(card) = cx.obj(0) else { return Some(()) };
    game.move_to(card, Zone::Exile);
    token_copy_modified(game, d, card, you, 1, &|def: &mut CardDef| {
        def.remove_pt_cda();
        def.power = 4;
        def.toughness = 4;
        def.subtypes.retain(|x| crate::card::NON_CREATURE_TYPES.contains(&x.as_str()));
        def.all_creature_types = false;
        let can_gain = def.types.contains(&CardType::Creature) || def.types.contains(&CardType::Kindred);
        if can_gain && !def.subtypes.iter().any(|s| s == "Zombie") {
            def.subtypes.push("Zombie".into());
        }
        def.colors = vec![crate::card::Color::B];
    });
    if d.stopped() {
        return None;
    }
    Some(())
}
