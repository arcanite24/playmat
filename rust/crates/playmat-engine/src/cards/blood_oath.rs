//! Blood Oath: "Choose a card type. Target opponent reveals their hand. Blood Oath deals 3 damage to that player for
//! each card of the chosen type revealed this way."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("BloodOath.BloodOathEffect", apply)];

const CARD_TYPES: &[(&str, CardType)] = &[
    ("Artifact", CardType::Artifact),
    ("Creature", CardType::Creature),
    ("Enchantment", CardType::Enchantment),
    ("Instant", CardType::Instant),
    ("Land", CardType::Land),
    ("Planeswalker", CardType::Planeswalker),
    ("Sorcery", CardType::Sorcery),
    ("Kindred", CardType::Kindred),
];

/// Prompts the controller to choose a card type, reveals the target opponent's hand, and deals 3 damage to that
/// opponent for each card of the chosen type in their hand.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(opp) = cx.player(0) else { return Some(()) };
    let choices: Vec<String> = CARD_TYPES.iter().map(|(name, _)| (*name).to_string()).collect();
    let q = Query::Choice { message: "Choose a card type".into(), choices };
    let chosen_type = loop {
        match ask(game, d, you, &q) {
            Answer::Text(t) => {
                if let Some((_, ty)) = CARD_TYPES.iter().find(|(name, _)| *name == t) {
                    break *ty;
                }
            }
            Answer::Stop => return None,
            _ => {}
        }
        if d.stopped() {
            return None;
        }
    };
    let hand = game.player(opp).hand.clone();
    if log::kept(game) {
        let names = hand.iter().map(|&c| game.obj(c).name().to_string()).collect::<Vec<_>>().join(", ");
        log::inform(game, format!("{} reveals their hand: {}", log::player(opp), names));
    }
    let count = hand.iter().filter(|&&c| game.has_type(c, chosen_type)).count();
    let damage = count as i32 * 3;
    if log::kept(game) {
        let amount = if damage == 0 { "no".to_string() } else { damage.to_string() };
        log::inform(
            game,
            format!("{} deals {} damage to {}", log::object(game, cx.source_id()), amount, log::player(opp)),
        );
    }
    if damage > 0 {
        deal_damage(game, cx.source_id(), Target::Player(opp), damage, false);
    }
    Some(())
}
