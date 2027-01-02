//! A human's priority stops and "pass until…" keys, as `HumanPlayer.priority` applies them: the engine asks the
//! human at every priority (`Player::every_priority`) and the host answers the ones the player's settings skip.

use playmat_engine::state::{Game, Seat, Step};
use serde_json::Value;

/// `SkipPrioritySteps`: the steps a player stops in, on one side of the turns
#[derive(Clone, Debug, PartialEq)]
pub struct Stops {
    upkeep: bool,
    draw: bool,
    main1: bool,
    before_combat: bool,
    end_of_combat: bool,
    main2: bool,
    end_of_turn: bool,
}

impl Default for Stops {
    fn default() -> Stops {
        Stops {
            upkeep: false,
            draw: false,
            main1: true,
            before_combat: false,
            end_of_combat: false,
            main2: true,
            end_of_turn: false,
        }
    }
}

impl Stops {
    fn parse(v: Option<&Value>) -> Stops {
        let d = Stops::default();
        let Some(v) = v else { return d };
        let b = |k: &str, d: bool| v.get(k).and_then(Value::as_bool).unwrap_or(d);
        Stops {
            upkeep: b("upkeep", d.upkeep),
            draw: b("draw", d.draw),
            main1: b("main1", d.main1),
            before_combat: b("beforeCombat", d.before_combat),
            end_of_combat: b("endOfCombat", d.end_of_combat),
            main2: b("main2", d.main2),
            end_of_turn: b("endOfTurn", d.end_of_turn),
        }
    }

    /// `isPhaseStepSet`: the other steps (combat's) always stop
    fn stops(&self, step: Step) -> bool {
        match step {
            Step::Upkeep => self.upkeep,
            Step::Draw => self.draw,
            Step::PrecombatMain => self.main1,
            Step::BeginCombat => self.before_combat,
            Step::EndCombat => self.end_of_combat,
            Step::PostcombatMain => self.main2,
            Step::EndTurn => self.end_of_turn,
            _ => true,
        }
    }
}

/// The parts of a player's `UserData` the host uses
#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    your_turn: Stops,
    opponent_turn: Stops,
    stop_on_all_end_phases: bool,
    stop_on_stack_new_objects: bool,
    stop_on_blockers_any: bool,
    stop_on_blockers_zero: bool,
    pub pass_after_cast: bool,
    pub pass_after_activation: bool,
    pub fast_resolve_stack: bool,
    /// `autoOrderTrigger`: triggers that look the same go on the stack without asking which is first
    pub auto_order_triggers: bool,
    pub confirm_empty_mana_pool: bool,
    /// `manaPoolAutomatic`: the pool pays by itself
    pub pool_automatic: bool,
    /// `manaPoolAutomaticRestricted`: only once mana was made for the payment
    pub pool_restricted: bool,
    /// `useFirstManaAbility`: a land with several mana abilities uses its first
    pub use_first_mana_ability: bool,
    /// `autoTargetLevel`: 0 never auto-picks targets, 1 auto-picks obvious non-feel-bad single targets, 2 picks all
    pub auto_target_level: u8,
}

impl Settings {
    /// A `MANA_AUTO_PAYMENT_*` or `USE_FIRST_MANA_ABILITY_*` action; false for another
    pub fn press(&mut self, action: &str) -> bool {
        match action {
            "MANA_AUTO_PAYMENT_ON" => self.pool_automatic = true,
            "MANA_AUTO_PAYMENT_OFF" => self.pool_automatic = false,
            "MANA_AUTO_PAYMENT_RESTRICTED_ON" => self.pool_restricted = true,
            "MANA_AUTO_PAYMENT_RESTRICTED_OFF" => self.pool_restricted = false,
            "USE_FIRST_MANA_ABILITY_ON" => self.use_first_mana_ability = true,
            "USE_FIRST_MANA_ABILITY_OFF" => self.use_first_mana_ability = false,
            _ => return false,
        }
        true
    }

    /// The player changed their settings during the game: the stops and what passes by itself follow; false when
    /// those stay the same. The mana pool has its own actions (`press`), and the rest waits for the next game.
    pub fn change(&mut self, user_data: &Value) -> bool {
        let new = Settings::parse(Some(user_data));
        let changed = Settings {
            your_turn: new.your_turn,
            opponent_turn: new.opponent_turn,
            stop_on_all_end_phases: new.stop_on_all_end_phases,
            stop_on_stack_new_objects: new.stop_on_stack_new_objects,
            stop_on_blockers_any: new.stop_on_blockers_any,
            stop_on_blockers_zero: new.stop_on_blockers_zero,
            pass_after_cast: new.pass_after_cast,
            pass_after_activation: new.pass_after_activation,
            fast_resolve_stack: new.fast_resolve_stack,
            ..self.clone()
        };
        let differs = changed != *self;
        *self = changed;
        differs
    }

    pub fn parse(user_data: Option<&Value>) -> Settings {
        let u = user_data.cloned().unwrap_or(Value::Null);
        let skips = u.get("userSkipPrioritySteps");
        let b = |v: Option<&Value>, k: &str, d: bool| v.and_then(|v| v.get(k)).and_then(Value::as_bool).unwrap_or(d);
        Settings {
            your_turn: Stops::parse(skips.and_then(|s| s.get("yourTurn"))),
            opponent_turn: Stops::parse(skips.and_then(|s| s.get("opponentTurn"))),
            stop_on_all_end_phases: b(skips, "stopOnAllEndPhases", true),
            stop_on_stack_new_objects: b(skips, "stopOnStackNewObjects", true),
            stop_on_blockers_any: b(skips, "stopOnDeclareBlockersWithAnyPermanents", true),
            stop_on_blockers_zero: b(skips, "stopOnDeclareBlockersWithZeroPermanents", false),
            pass_after_cast: b(Some(&u), "passPriorityCast", false),
            pass_after_activation: b(Some(&u), "passPriorityActivation", false),
            fast_resolve_stack: b(Some(&u), "fastResolveStack", true),
            auto_order_triggers: b(Some(&u), "autoOrderTrigger", true),
            confirm_empty_mana_pool: b(Some(&u), "confirmEmptyManaPool", true),
            pool_automatic: b(Some(&u), "manaPoolAutomatic", true),
            pool_restricted: b(Some(&u), "manaPoolAutomaticRestricted", true),
            use_first_mana_ability: b(Some(&u), "useFirstManaAbility", false),
            auto_target_level: u.get("autoTargetLevel").and_then(Value::as_u64).unwrap_or(1).min(2) as u8,
        }
    }
}

#[derive(Clone, Debug)]
pub(crate) struct StackEffectKey {
    controller: Seat,
    name: String,
    ability_idx: Option<usize>,
    from_delayed: bool,
    delayed_rule: Option<String>,
    targets: Vec<Vec<playmat_engine::state::Target>>,
    looks: Vec<Vec<playmat_engine::state::TargetLook>>,
}

impl PartialEq for StackEffectKey {
    /// The same targets, or ones that look the same. (Triggers about one creature that grows with each of them,
    /// exalted, have the same target all along, though it looks another.)
    fn eq(&self, other: &StackEffectKey) -> bool {
        self.controller == other.controller
            && self.name == other.name
            && self.ability_idx == other.ability_idx
            && self.from_delayed == other.from_delayed
            && self.delayed_rule == other.delayed_rule
            && (self.targets == other.targets || self.looks == other.looks)
    }
}

#[derive(Clone, Debug)]
struct SameEffectRun {
    key: StackEffectKey,
    seen_len: usize,
    run_bottom: usize,
    turn: u32,
}

pub(crate) fn stack_effect_key(game: &Game, item: &playmat_engine::state::StackItem) -> StackEffectKey {
    let from_delayed = item.delayed.is_some() || item.from_delayed.is_some();
    StackEffectKey {
        controller: item.controller,
        name: game.obj(item.card).def.name.clone(),
        ability_idx: item.ability.map(|(i, _)| i),
        from_delayed,
        delayed_rule: from_delayed.then(|| playmat_engine::view::item_rule(game, item)),
        targets: item.targets.clone(),
        looks: game.target_looks(item),
    }
}

/// Whether `action` is a `PASS_PRIORITY_*` skip or cancel action handled by `Passing::press`.
pub fn is_pass_action(action: &str) -> bool {
    matches!(
        action,
        "PASS_PRIORITY_UNTIL_TURN_END_STEP"
            | "PASS_PRIORITY_UNTIL_END_OF_TURN"
            | "PASS_PRIORITY_UNTIL_NEXT_TURN"
            | "PASS_PRIORITY_UNTIL_NEXT_TURN_SKIP_STACK"
            | "PASS_PRIORITY_UNTIL_NEXT_MAIN_PHASE"
            | "PASS_PRIORITY_UNTIL_MY_NEXT_TURN"
            | "PASS_PRIORITY_UNTIL_STACK_RESOLVED"
            | "PASS_PRIORITY_UNTIL_END_STEP_BEFORE_MY_NEXT_TURN"
            | "PASS_PRIORITY_CANCEL_ALL_ACTIONS"
    )
}

/// The "pass until…" keys the player pressed (`PlayerImpl`'s skip flags)
#[derive(Clone, Debug, Default)]
pub struct Passing {
    /// F4: until the turn's end step
    pub until_end_of_turn: bool,
    /// F5: until the next turn
    pub turn: bool,
    /// F7: until the next main phase
    pub until_next_main: bool,
    /// F9: until the player's own next turn
    pub all_turns: bool,
    /// F10: until the stack resolves
    pub until_stack_resolved: bool,
    /// F11: until the end step before the player's own next turn
    pub until_end_step_before_my_turn: bool,
    skipped_at_least_once: bool,
    /// the stack's size when it was last seen, to notice new objects
    stack_seen: usize,
    /// the turn F5 was pressed in
    turn_pressed: u32,
    /// the turn F9 was pressed in: stops on the player's next turn after this one
    all_turns_pressed: u32,
    /// the player's `turns_begun` when F9 was pressed: clears if Turn 1 had not begun yet
    all_turns_begun: i32,
    /// the turn F4 was pressed in: it ends with that turn (`HumanPlayer.endOfTurn`)
    end_of_turn_pressed: u32,
    /// the turn F11 was pressed in
    end_step_before_my_turn_pressed: u32,
    /// the player's `turns_begun` when F11 was pressed
    end_step_before_my_turn_begun: i32,
    /// HOLD_PRIORITY: no pass after casting
    pub holding: bool,
    /// armed after passing priority on a contiguous top-of-stack run of identical effects
    same_effect_run: Option<SameEffectRun>,
}

impl Passing {
    /// Current standing pass flags for `PlayerView` (`passed*` fields), excluding expired turn/stack flags.
    pub fn pass_flags(&self, game: &Game, seat: Seat) -> playmat_engine::view::PassFlags {
        let active = game.active == Some(seat);
        let step = game.step.unwrap_or(Step::Upkeep);
        let next_turn = |pressed: u32, begun: i32| {
            active && step != Step::Untap && (game.turn > pressed || game.player(seat).turns_begun > begun)
        };
        playmat_engine::view::PassFlags {
            passed_turn: self.turn && game.turn == self.turn_pressed,
            passed_until_end_of_turn: self.until_end_of_turn && game.turn == self.end_of_turn_pressed,
            passed_until_next_main: self.until_next_main,
            passed_until_stack_resolved: self.until_stack_resolved && !game.stack.is_empty(),
            passed_all_turns: self.all_turns && !next_turn(self.all_turns_pressed, self.all_turns_begun),
            passed_until_end_step_before_my_turn: self.until_end_step_before_my_turn
                && !next_turn(self.end_step_before_my_turn_pressed, self.end_step_before_my_turn_begun),
        }
    }

    fn reset_skips(&mut self) {
        self.until_end_of_turn = false;
        self.turn = false;
        self.until_next_main = false;
        self.all_turns = false;
        self.until_stack_resolved = false;
        self.until_end_step_before_my_turn = false;
        self.skipped_at_least_once = false;
        self.same_effect_run = None;
    }
    /// Arms automatic passing for the remaining contiguous identical copies on top of the stack.
    pub fn arm_same_effect_run(&mut self, game: &Game, settings: &Settings) {
        if !settings.fast_resolve_stack || self.holding || game.stack.len() < 2 {
            return;
        }
        let Some(top) = game.stack.last() else { return };
        let key = stack_effect_key(game, top);
        let run_len = game.stack.iter().rev().take_while(|item| stack_effect_key(game, item) == key).count();
        if run_len >= 2 {
            let len = game.stack.len();
            self.same_effect_run =
                Some(SameEffectRun { key, seen_len: len, run_bottom: len - run_len, turn: game.turn });
        }
    }

    /// Whether the next copy of a run the player passed on is on top of the stack (it will be passed for them)
    pub fn resolving_run(&self, game: &Game, seat: Seat) -> bool {
        !game.player(seat).lost
            && self.same_effect_run.as_ref().is_some_and(|run| {
                game.turn == run.turn
                    && game.stack.len() > run.run_bottom
                    && game.stack.last().is_some_and(|top| stack_effect_key(game, top) == run.key)
            })
    }

    fn take_same_effect_pass(&mut self, game: &Game, settings: &Settings) -> bool {
        if game.stack.is_empty() || !settings.fast_resolve_stack {
            self.same_effect_run = None;
            return false;
        }
        let Some(run) = self.same_effect_run.as_mut() else { return false };
        let len = game.stack.len();
        if len > run.seen_len || len <= run.run_bottom {
            self.same_effect_run = None;
            return false;
        }
        let matches_top = game.stack.last().is_some_and(|top| stack_effect_key(game, top) == run.key);
        if !matches_top {
            self.same_effect_run = None;
            return false;
        }
        if len < run.seen_len {
            run.seen_len = len;
            return true;
        }
        false
    }

    /// A `PASS_PRIORITY_*` action; true when it also passes the priority now (`skip()`)
    pub fn press(&mut self, action: &str, game: &Game, seat: Seat) -> bool {
        match action {
            "PASS_PRIORITY_UNTIL_TURN_END_STEP" | "PASS_PRIORITY_UNTIL_END_OF_TURN" => {
                self.reset_skips();
                self.until_end_of_turn = true;
                self.end_of_turn_pressed = game.turn;
                self.skipped_at_least_once = game.step != Some(Step::EndTurn);
            }
            "PASS_PRIORITY_UNTIL_NEXT_TURN" | "PASS_PRIORITY_UNTIL_NEXT_TURN_SKIP_STACK" => {
                self.reset_skips();
                self.turn = true;
                self.turn_pressed = game.turn;
            }
            "PASS_PRIORITY_UNTIL_NEXT_MAIN_PHASE" => {
                self.reset_skips();
                self.until_next_main = true;
                self.skipped_at_least_once = !matches!(game.step, Some(Step::PrecombatMain | Step::PostcombatMain));
            }
            "PASS_PRIORITY_UNTIL_MY_NEXT_TURN" => {
                self.reset_skips();
                self.all_turns = true;
                self.all_turns_pressed = game.turn;
                self.all_turns_begun = game.player(seat).turns_begun;
            }
            "PASS_PRIORITY_UNTIL_STACK_RESOLVED" => {
                if game.stack.is_empty() {
                    return false;
                }
                self.reset_skips();
                self.until_stack_resolved = true;
                self.stack_seen = game.stack.len();
            }
            "PASS_PRIORITY_UNTIL_END_STEP_BEFORE_MY_NEXT_TURN" => {
                self.reset_skips();
                self.until_end_step_before_my_turn = true;
                self.end_step_before_my_turn_pressed = game.turn;
                self.end_step_before_my_turn_begun = game.player(seat).turns_begun;
                self.skipped_at_least_once =
                    !(game.step == Some(Step::EndTurn) && game.active == Some(prev_living_seat(game, seat)));
            }
            "PASS_PRIORITY_CANCEL_ALL_ACTIONS" => {
                self.reset_skips();
                return false;
            }
            "HOLD_PRIORITY" => {
                self.holding = true;
                self.same_effect_run = None;
                return false;
            }
            "UNHOLD_PRIORITY" => {
                self.holding = false;
                return false;
            }
            _ => return false,
        }
        true
    }

    /// Whether the player passes this priority without being asked
    pub fn passes(&mut self, game: &Game, seat: Seat, settings: &Settings) -> bool {
        let step = game.step.unwrap_or(Step::Upkeep);
        let active = game.active == Some(seat);
        // the F-keys end where they say (including when pressed before Turn 1 began, where `turns_begun` advances)
        if self.all_turns
            && active
            && step != Step::Untap
            && (game.turn > self.all_turns_pressed || game.player(seat).turns_begun > self.all_turns_begun)
        {
            // (the player's own next turn: stops again)
            self.all_turns = false;
        }
        if self.until_end_step_before_my_turn
            && active
            && step != Step::Untap
            && (game.turn > self.end_step_before_my_turn_pressed
                || game.player(seat).turns_begun > self.end_step_before_my_turn_begun)
        {
            self.until_end_step_before_my_turn = false;
        }
        if self.turn && game.turn != self.turn_pressed {
            self.turn = false;
        }
        // pressed in an end step, the next end step it waits for is the next turn's: it would skip that whole turn
        if self.until_end_of_turn && game.turn != self.end_of_turn_pressed {
            self.until_end_of_turn = false;
            self.skipped_at_least_once = false;
        }
        // Once the stack empties, end "resolve the stack" even if quickStop applies below so it doesn't linger
        let mut just_resolved_stack = false;
        if self.until_stack_resolved && game.stack.is_empty() {
            self.until_stack_resolved = false;
            just_resolved_stack = true;
        }
        let fast_pass = self.take_same_effect_pass(game, settings);
        // attacked: stop before blocks (`quickStop`), but don't block an explicit "resolve the stack" while items remain (#460)
        if step == Step::DeclareAttackers
            && !active
            && !((self.until_stack_resolved || fast_pass) && !game.stack.is_empty())
        {
            let blockers = game
                .battlefield
                .iter()
                .filter(|id| {
                    let o = game.obj(**id);
                    o.controller == seat && game.has_type(**id, playmat_engine::card::CardType::Creature) && !o.tapped
                })
                .count();
            let attacked = !playmat_engine::rules::attackers(game).is_empty();
            if attacked
                && ((blockers > 0 && settings.stop_on_blockers_any)
                    || (blockers == 0 && settings.stop_on_blockers_zero))
            {
                return false;
            }
        }
        if self.all_turns {
            return true;
        }
        if self.until_end_step_before_my_turn {
            if step != Step::EndTurn || game.active != Some(prev_living_seat(game, seat)) || !self.skipped_at_least_once
            {
                self.skipped_at_least_once = true;
                return true;
            }
            self.until_end_step_before_my_turn = false;
            return false;
        }
        if game.stack.is_empty() {
            let mut check_step = !just_resolved_stack;
            if self.until_stack_resolved {
                self.until_stack_resolved = false;
                check_step = false;
            }
            if self.turn {
                return true;
            }
            if self.until_next_main {
                if matches!(step, Step::PrecombatMain | Step::PostcombatMain) {
                    if !self.skipped_at_least_once || !active {
                        self.skipped_at_least_once = true;
                        return true;
                    }
                    self.until_next_main = false;
                    check_step = false;
                } else {
                    self.skipped_at_least_once = true;
                    return true;
                }
            }
            if self.until_end_of_turn {
                if step == Step::EndTurn {
                    if !self.skipped_at_least_once || (active && !settings.stop_on_all_end_phases) {
                        self.skipped_at_least_once = true;
                        return true;
                    }
                    self.until_end_of_turn = false;
                    check_step = false;
                } else {
                    self.skipped_at_least_once = true;
                    return true;
                }
            }
            if check_step {
                let stops = if active { &settings.your_turn } else { &settings.opponent_turn };
                return !stops.stops(step);
            }
            false
        } else {
            let new_objects = game.stack.len() > self.stack_seen;
            self.stack_seen = game.stack.len();
            if self.until_stack_resolved && new_objects && settings.stop_on_stack_new_objects {
                self.until_stack_resolved = false;
            }
            self.until_stack_resolved || fast_pass
        }
    }
}

fn prev_living_seat(game: &Game, seat: Seat) -> Seat {
    let n = game.seats();
    for back in 1..n {
        let candidate = (seat + n - back) % n;
        if !game.player(candidate).lost {
            return candidate;
        }
    }
    seat
}

#[cfg(test)]
mod tests {
    use super::*;
    use playmat_ai::duel::{new_duel, Deck};
    use playmat_engine::state::{StackItem, Step, Zone};
    use std::sync::Arc;

    fn setup_attackers_game() -> (Game, playmat_engine::state::ObjId) {
        let db = playmat_engine::cards();
        let deck = Deck::parse("d", "20 Forest\n40 Llanowar Elves");
        let mut game = new_duel(&db, [&deck, &deck], 1, 0).unwrap();
        game.turn = 3;
        game.step = Some(Step::DeclareAttackers);
        game.active = Some(0);

        let attacker = *game.players[0].library.iter().find(|id| game.obj(**id).name() == "Llanowar Elves").unwrap();
        let blocker = *game.players[1].library.iter().find(|id| game.obj(**id).name() == "Llanowar Elves").unwrap();
        game.move_to(attacker, Zone::Battlefield);
        game.move_to(blocker, Zone::Battlefield);
        game.obj_mut(attacker).attacking = Some(1);
        (game, attacker)
    }

    #[test]
    fn resolve_stack_passes_all_declare_attackers_triggers_for_defender_and_stops_when_empty() {
        let (mut game, attacker) = setup_attackers_game();

        // Put 3 Shared Animosity-like triggers on the stack
        for _ in 0..3 {
            Arc::make_mut(&mut game.stack).push(StackItem { ability: Some((0, 0)), ..StackItem::spell(attacker, 0) });
        }

        let settings = Settings::parse(None);
        let mut passing = Passing::default();
        assert!(passing.press("PASS_PRIORITY_UNTIL_STACK_RESOLVED", &game, 1));

        // After 1st trigger resolves, 2 remain: defender must auto-pass (not stop at quickStop)
        Arc::make_mut(&mut game.stack).pop();
        assert!(passing.passes(&game, 1, &settings));

        // After 2nd trigger resolves, 1 remains: defender still auto-passes
        Arc::make_mut(&mut game.stack).pop();
        assert!(passing.passes(&game, 1, &settings));

        // Once stack empties, defender stops before declare blockers and flag is cleared
        Arc::make_mut(&mut game.stack).pop();
        assert!(!passing.passes(&game, 1, &settings));
        assert!(!passing.until_stack_resolved);

        // If attacker casts a new spell afterward, defender stops to respond
        Arc::make_mut(&mut game.stack).push(StackItem::spell(attacker, 0));
        assert!(!passing.passes(&game, 1, &settings));
    }

    #[test]
    fn resolve_stack_stops_for_defender_when_new_spell_added() {
        let (mut game, attacker) = setup_attackers_game();

        for _ in 0..2 {
            Arc::make_mut(&mut game.stack).push(StackItem { ability: Some((0, 0)), ..StackItem::spell(attacker, 0) });
        }

        let settings = Settings::parse(None);
        let mut passing = Passing::default();
        assert!(passing.press("PASS_PRIORITY_UNTIL_STACK_RESOLVED", &game, 1));

        // Opponent adds a new spell on top of the stack -> defender must stop
        Arc::make_mut(&mut game.stack).push(StackItem::spell(attacker, 0));
        assert!(!passing.passes(&game, 1, &settings));
        assert!(!passing.until_stack_resolved);
    }

    fn duel_at(turn: u32, active: Seat, step: Step) -> Game {
        let db = playmat_engine::cards();
        let deck = Deck::parse("d", "60 Mountain");
        let mut game = new_duel(&db, [&deck, &deck], 1, 0).unwrap();
        game.turn = turn;
        game.active = Some(active);
        game.step = Some(step);
        game
    }

    /// web client defaults: stops at your main phases and at the opponent's end step
    fn web_settings() -> Settings {
        let user: serde_json::Value = serde_json::json!({
            "userSkipPrioritySteps": {
                "yourTurn": { "main1": true, "main2": true },
                "opponentTurn": { "endOfTurn": true },
                "stopOnAllEndPhases": true
            }
        });
        Settings::parse(Some(&user))
    }

    #[test]
    fn pass_to_end_of_turn_in_the_opponents_end_step_keeps_my_next_main_phase() {
        let settings = web_settings();
        let mut passing = Passing::default();
        let game = duel_at(4, 1, Step::EndTurn);
        assert!(passing.press("PASS_PRIORITY_UNTIL_TURN_END_STEP", &game, 0));
        assert!(passing.passes(&game, 0, &settings), "the end step it was pressed in is passed");

        let next = duel_at(5, 0, Step::PrecombatMain);
        assert!(!passing.passes(&next, 0, &settings), "my own first main phase stops");
        assert!(!passing.until_end_of_turn);
    }

    #[test]
    fn pass_to_end_of_turn_mid_turn_stops_at_that_turns_end_step() {
        let settings = web_settings();
        let mut passing = Passing::default();
        let game = duel_at(4, 1, Step::PostcombatMain);
        assert!(passing.press("PASS_PRIORITY_UNTIL_TURN_END_STEP", &game, 0));
        assert!(passing.passes(&game, 0, &settings));
        assert!(!passing.passes(&duel_at(4, 1, Step::EndTurn), 0, &settings), "it stops at the end step");
        assert!(!passing.until_end_of_turn);
    }

    #[test]
    fn pass_until_my_next_turn_from_own_turn_skips_to_following_own_turn() {
        let settings = web_settings();
        let mut passing = Passing::default();
        let own_turn = duel_at(5, 0, Step::PrecombatMain);
        assert!(passing.press("PASS_PRIORITY_UNTIL_MY_NEXT_TURN", &own_turn, 0));
        assert!(passing.passes(&own_turn, 0, &settings), "rest of own turn 5 is skipped");
        assert!(passing.passes(&duel_at(5, 0, Step::PostcombatMain), 0, &settings), "own main 2 is skipped");
        assert!(passing.passes(&duel_at(6, 1, Step::EndTurn), 0, &settings), "opponent turn 6 is skipped");
        assert!(passing.all_turns);

        assert!(!passing.passes(&duel_at(7, 0, Step::PrecombatMain), 0, &settings), "stops on own turn 7");
        assert!(!passing.all_turns);
    }

    #[test]
    fn pass_until_my_next_turn_from_opponent_turn_stops_on_my_next_turn() {
        let settings = web_settings();
        let mut passing = Passing::default();
        let opp_turn = duel_at(6, 1, Step::Upkeep);
        assert!(passing.press("PASS_PRIORITY_UNTIL_MY_NEXT_TURN", &opp_turn, 0));
        assert!(passing.passes(&opp_turn, 0, &settings));
        assert!(passing.passes(&duel_at(6, 1, Step::EndTurn), 0, &settings));
        assert!(!passing.passes(&duel_at(7, 0, Step::PrecombatMain), 0, &settings));
        assert!(!passing.all_turns);
    }

    #[test]
    fn pass_until_my_next_turn_stops_on_immediate_extra_turn() {
        let settings = web_settings();
        let mut passing = Passing::default();
        let own_turn = duel_at(5, 0, Step::EndTurn);
        assert!(passing.press("PASS_PRIORITY_UNTIL_MY_NEXT_TURN", &own_turn, 0));
        assert!(passing.passes(&own_turn, 0, &settings));
        assert!(!passing.passes(&duel_at(6, 0, Step::PrecombatMain), 0, &settings));
        assert!(!passing.all_turns);
    }

    #[test]
    fn fast_resolve_stack_passes_contiguous_identical_run_and_stops_at_bottom() {
        let (mut game, attacker) = setup_attackers_game();
        let mut settings = Settings::parse(None);
        assert!(settings.fast_resolve_stack, "fast_resolve_stack defaults to true");

        // Bottom item is a spell, then 4 identical triggered abilities on top.
        Arc::make_mut(&mut game.stack).push(StackItem::spell(attacker, 0));
        for _ in 0..4 {
            Arc::make_mut(&mut game.stack).push(StackItem { ability: Some((0, 0)), ..StackItem::spell(attacker, 0) });
        }

        let mut passing = Passing::default();
        assert!(!passing.resolving_run(&game, 1));
        passing.arm_same_effect_run(&game, &settings);
        assert!(passing.resolving_run(&game, 1));
        // not with something else on top, nor for a player who's out
        let mut other = game.clone();
        Arc::make_mut(&mut other.stack).push(StackItem::spell(attacker, 0));
        assert!(!passing.resolving_run(&other, 1));
        let mut out = game.clone();
        out.player_mut(1).lost = true;
        assert!(!passing.resolving_run(&out, 1));

        // First trigger resolves -> remaining 3 auto-pass one by one.
        Arc::make_mut(&mut game.stack).pop();
        assert!(passing.passes(&game, 1, &settings));
        Arc::make_mut(&mut game.stack).pop();
        assert!(passing.passes(&game, 1, &settings));
        Arc::make_mut(&mut game.stack).pop();
        assert!(passing.passes(&game, 1, &settings));

        // After the 4th trigger resolves, only the different spell remains -> stops and disarms.
        Arc::make_mut(&mut game.stack).pop();
        assert!(!passing.resolving_run(&game, 1), "the board shows at once when the run is over");
        assert!(!passing.passes(&game, 1, &settings));
        assert!(passing.same_effect_run.is_none());

        // Disabled setting or holding priority never arms.
        Arc::make_mut(&mut game.stack).push(StackItem { ability: Some((0, 0)), ..StackItem::spell(attacker, 0) });
        Arc::make_mut(&mut game.stack).push(StackItem { ability: Some((0, 0)), ..StackItem::spell(attacker, 0) });
        settings.fast_resolve_stack = false;
        passing.arm_same_effect_run(&game, &settings);
        assert!(passing.same_effect_run.is_none());

        settings.fast_resolve_stack = true;
        passing.holding = true;
        passing.arm_same_effect_run(&game, &settings);
        assert!(passing.same_effect_run.is_none());
    }

    /// A creature's trigger for each creature that entered: one effect many times while those look the same
    #[test]
    fn fast_resolve_stack_passes_triggers_about_lookalikes() {
        use playmat_engine::state::{Target, Zone};
        let (mut game, _) = setup_attackers_game();
        game.alike_runs = true;
        let settings = Settings::parse(None);
        let db = playmat_engine::cards();
        let mut enters = |name: &str| {
            let id = game.create_obj(db.get(name).unwrap(), 0, Zone::Hand);
            game.move_to(id, Zone::Battlefield);
            id
        };
        let selvala = enters("Selvala, Heart of the Wilds");
        let bears = [enters("Grizzly Bears"), enters("Grizzly Bears"), enters("Grizzly Bears")];
        game.pending.clear();
        let i = game.obj(selvala).def.abilities.iter().position(|a| a.triggered().is_some()).unwrap();
        for bear in bears {
            let item = StackItem {
                ability: Some((i, game.obj(selvala).zcc)),
                targets: vec![vec![Target::Obj(bear)]],
                target_zcc: vec![vec![game.obj(bear).zcc]],
                ..StackItem::spell(selvala, 0)
            };
            Arc::make_mut(&mut game.stack).push(item);
        }
        let grow = |game: &mut Game, id| game.obj_mut(id).counters.push(("+1/+1".into(), 1));
        // (a game recorded before they counted as copies)
        let mut old = game.clone();
        old.alike_runs = false;
        let mut passing = Passing::default();
        passing.arm_same_effect_run(&old, &settings);
        assert!(passing.same_effect_run.is_none());
        let mut passing = Passing::default();
        passing.arm_same_effect_run(&game, &settings);
        let mut one = game.clone();
        Arc::make_mut(&mut game.stack).pop();
        assert!(passing.passes(&game, 1, &settings));
        Arc::make_mut(&mut game.stack).pop();
        // the next one's creature has changed: the player is asked
        grow(&mut game, bears[0]);
        assert!(!passing.passes(&game, 1, &settings));
        // all about one creature that grows each time (exalted): still copies
        for item in Arc::make_mut(&mut one.stack) {
            item.targets = vec![vec![Target::Obj(bears[0])]];
        }
        let mut passing = Passing::default();
        passing.arm_same_effect_run(&one, &settings);
        for _ in 0..2 {
            Arc::make_mut(&mut one.stack).pop();
            grow(&mut one, bears[0]);
            assert!(passing.passes(&one, 1, &settings));
        }
    }

    #[test]
    fn fast_resolve_stack_disarms_when_new_item_added_on_top() {
        let (mut game, attacker) = setup_attackers_game();
        let settings = Settings::parse(None);
        for _ in 0..3 {
            Arc::make_mut(&mut game.stack).push(StackItem { ability: Some((0, 0)), ..StackItem::spell(attacker, 0) });
        }

        let mut passing = Passing::default();
        passing.arm_same_effect_run(&game, &settings);
        // Something new goes on top before resolving -> disarm and ask the player.
        Arc::make_mut(&mut game.stack).push(StackItem::spell(attacker, 0));
        assert!(!passing.passes(&game, 1, &settings));
        assert!(passing.same_effect_run.is_none());
    }

    #[test]
    fn pass_flags_reflect_live_skip_actions_and_clear_on_expiry_or_cancel() {
        let (mut game, attacker) = setup_attackers_game();
        let mut passing = Passing::default();

        assert!(passing.press("PASS_PRIORITY_UNTIL_NEXT_TURN", &game, 1));
        let flags = passing.pass_flags(&game, 1);
        assert!(flags.passed_turn);
        assert!(!flags.passed_all_turns);
        // Expired on next turn before `passes()` runs.
        assert!(!passing.pass_flags(&duel_at(4, 1, Step::Upkeep), 1).passed_turn);

        assert!(passing.press("PASS_PRIORITY_UNTIL_TURN_END_STEP", &game, 1));
        let flags = passing.pass_flags(&game, 1);
        assert!(flags.passed_until_end_of_turn);
        assert!(!flags.passed_turn, "new skip action clears previous flag");

        assert!(passing.press("PASS_PRIORITY_UNTIL_NEXT_MAIN_PHASE", &game, 1));
        assert!(passing.pass_flags(&game, 1).passed_until_next_main);
        assert!(!passing.pass_flags(&game, 1).passed_until_end_of_turn);

        assert!(passing.press("PASS_PRIORITY_UNTIL_MY_NEXT_TURN", &game, 1));
        assert!(passing.pass_flags(&game, 1).passed_all_turns);
        assert!(!passing.pass_flags(&duel_at(4, 1, Step::Upkeep), 1).passed_all_turns);

        assert!(passing.press("PASS_PRIORITY_UNTIL_END_STEP_BEFORE_MY_NEXT_TURN", &game, 1));
        assert!(passing.pass_flags(&game, 1).passed_until_end_step_before_my_turn);
        assert!(!passing.pass_flags(&duel_at(4, 1, Step::Upkeep), 1).passed_until_end_step_before_my_turn);

        Arc::make_mut(&mut game.stack).push(StackItem::spell(attacker, 0));
        assert!(passing.press("PASS_PRIORITY_UNTIL_STACK_RESOLVED", &game, 1));
        assert!(passing.pass_flags(&game, 1).passed_until_stack_resolved);
        Arc::make_mut(&mut game.stack).clear();
        assert!(!passing.pass_flags(&game, 1).passed_until_stack_resolved);

        assert!(!passing.press("PASS_PRIORITY_CANCEL_ALL_ACTIONS", &game, 1));
        assert_eq!(passing.pass_flags(&game, 1), playmat_engine::view::PassFlags::default());
    }

    /// Discord F9 bug (`Inari.XCI`): pressing F9 at the start of a game before Turn 1 begins (either during
    /// mulligans with `turn == 0` or after mulligans during opening-hand setup where `turn == 1` and
    /// `turns_begun == 0`) must clear when Turn 1 begins so Upkeep and Main Phase 1 stop as configured.
    #[test]
    fn f9_pressed_at_game_start_before_turn_1_begins_stops_at_turn_1_upkeep_and_main1() {
        let inari_stops = Settings::parse(Some(&serde_json::json!({
            "userSkipPrioritySteps": {
                "yourTurn": {
                    "upkeep": true, "draw": false, "main1": true,
                    "beforeCombat": false, "endOfCombat": false, "main2": true, "endOfTurn": true
                },
                "opponentTurn": {
                    "upkeep": true, "draw": false, "main1": true,
                    "beforeCombat": false, "endOfCombat": false, "main2": true, "endOfTurn": true
                },
                "stopOnAllEndPhases": true
            }
        })));

        // Case 1: F9 pressed after mulligans while `turn == 1` and `turns_begun == 0` (pre-Turn-1 opening hand).
        let mut pre_turn1 = duel_at(1, 0, Step::Upkeep);
        pre_turn1.player_mut(0).turns_begun = 0;
        let mut passing = Passing::default();
        assert!(passing.press("PASS_PRIORITY_UNTIL_MY_NEXT_TURN", &pre_turn1, 0));

        // Turn 1 begins (`play_on` sets `turns_begun = 1`): Upkeep and Main Phase 1 must stop.
        let mut turn1_upkeep = duel_at(1, 0, Step::Upkeep);
        turn1_upkeep.player_mut(0).turns_begun = 1;
        assert!(!passing.passes(&turn1_upkeep, 0, &inari_stops), "Turn 1 Upkeep must stop");
        assert!(!passing.all_turns);

        let mut turn1_main1 = duel_at(1, 0, Step::PrecombatMain);
        turn1_main1.player_mut(0).turns_begun = 1;
        assert!(!passing.passes(&turn1_main1, 0, &inari_stops), "Turn 1 Main Phase 1 must stop");

        // Case 2: F9 pressed during mulligans (`turn == 0`, `turns_begun == 0`), player goes first.
        let mut mulligan = duel_at(0, 0, Step::Upkeep);
        mulligan.step = None;
        mulligan.active = None;
        let mut passing = Passing::default();
        assert!(passing.press("PASS_PRIORITY_UNTIL_MY_NEXT_TURN", &mulligan, 0));
        assert!(!passing.passes(&turn1_upkeep, 0, &inari_stops), "Turn 1 Upkeep must stop after mulligan F9");
        assert!(!passing.passes(&turn1_main1, 0, &inari_stops), "Turn 1 Main Phase 1 must stop after mulligan F9");

        // Case 3: F9 pressed before Turn 1 when opponent goes first skips opponent's Turn 1 and stops on my Turn 2.
        let mut opp_turn1_pre = duel_at(1, 1, Step::Upkeep);
        opp_turn1_pre.player_mut(0).turns_begun = 0;
        let mut passing = Passing::default();
        assert!(passing.press("PASS_PRIORITY_UNTIL_MY_NEXT_TURN", &opp_turn1_pre, 0));
        let mut opp_turn1 = duel_at(1, 1, Step::PrecombatMain);
        opp_turn1.player_mut(1).turns_begun = 1;
        assert!(passing.passes(&opp_turn1, 0, &inari_stops), "opponent Turn 1 is skipped");
        assert!(passing.all_turns);
        let mut my_turn2 = duel_at(2, 0, Step::Upkeep);
        my_turn2.player_mut(0).turns_begun = 1;
        assert!(!passing.passes(&my_turn2, 0, &inari_stops), "my Turn 2 Upkeep stops");
        assert!(!passing.all_turns);
    }

    #[test]
    fn f11_stops_at_end_step_before_my_turn_even_without_opponent_end_step_stop() {
        // Default Settings has `opponent_turn.end_of_turn == false`.
        let settings = Settings::parse(None);
        assert!(!settings.opponent_turn.stops(Step::EndTurn));

        // Pressed on own turn: skips own turn and opponent's main phase, then stops at opponent's End Step.
        let mut passing = Passing::default();
        let own_turn = duel_at(3, 0, Step::PrecombatMain);
        assert!(passing.press("PASS_PRIORITY_UNTIL_END_STEP_BEFORE_MY_NEXT_TURN", &own_turn, 0));
        assert!(passing.passes(&own_turn, 0, &settings));
        assert!(passing.passes(&duel_at(4, 1, Step::PrecombatMain), 0, &settings));
        assert!(passing.until_end_step_before_my_turn);
        assert!(
            !passing.passes(&duel_at(4, 1, Step::EndTurn), 0, &settings),
            "F11 must stop at previous seat's End Step even when opponent_turn.end_of_turn is false"
        );
        assert!(!passing.until_end_step_before_my_turn);

        // Pressed while already on previous seat's End Step: skips out of that End Step, then clears on my turn.
        let opp_end = duel_at(4, 1, Step::EndTurn);
        assert!(passing.press("PASS_PRIORITY_UNTIL_END_STEP_BEFORE_MY_NEXT_TURN", &opp_end, 0));
        assert!(passing.passes(&opp_end, 0, &settings), "skips out of the End Step it was pressed in");
        assert!(!passing.passes(&duel_at(5, 0, Step::PrecombatMain), 0, &settings), "clears on my next turn");
        assert!(!passing.until_end_step_before_my_turn);
    }
}
