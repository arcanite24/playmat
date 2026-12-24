//! Seraphic Greatsword: "Equipped creature gets +2/+2. Whenever equipped creature attacks the player with the most
//! life or tied for most life, create a 4/4 white Angel creature token with flying that's tapped and attacking that
//! player. Equip {4}."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "SeraphicGreatsword.SeraphicGreatswordTriggeredAbility",
        "new AttacksAttachedTriggeredAbility(new SeraphicGreatswordEffect(), AttachmentType.EQUIPMENT, false, SetTargetPointer.PLAYER)",
        check_most_life,
    ),
    Handler::effect("SeraphicGreatsword.SeraphicGreatswordEffect", apply).tokens(&["AngelToken"]),
];

/// Matches attacking a player who has the most life or is tied for the most life.
fn check_most_life(game: &Game, item: &StackItem) -> bool {
    let defender = item
        .targets
        .first()
        .and_then(|g| g.first())
        .and_then(|t| match t {
            Target::Player(p) => Some(*p),
            Target::Obj(_) => None,
        })
        .or_else(|| {
            game.attached(item.card).and_then(|eq| {
                let o = game.obj(eq);
                if o.attacking_pw.is_none() { o.attacking } else { None }
            })
        });
    let Some(defender) = defender else {
        return false;
    };
    let max_life = (0..game.seats())
        .filter(|&p| !game.player(p).lost)
        .map(|p| game.player(p).life)
        .max()
        .unwrap_or(0);
    game.player(defender).life >= max_life
}

/// Creates a 4/4 white Angel creature token with flying, tapped and attacking that player.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(token) = cx.tokens.first() else {
        return Some(());
    };
    let eff = EffectDef::CreateTokenEffect {
        token: token.clone(),
        amount: crate::card::Amount::Fixed(1),
        tapped_and_attacking: true,
        tapped: false,
        attacking: false,
        sacrifice_at_end_of_combat: false,
        sacrifice_at_next_end_step: false,
        haste_until_end_of_turn: false,
        also: None,
        additional_tokens: Vec::new(),
        attach_source: None,
    };
    cx.run(game, d, &[eff]);
    Some(())
}
