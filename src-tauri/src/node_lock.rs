//! Flop node locking.
//!
//! `game_apply_node_locks` locks flop decision nodes of the current game, after
//! the memory is allocated and before the first solve step. The frontend sends
//! hand classes (13x13 grid cells) and frozen combos; they are expanded to the
//! acting player's combos here. Every precondition of the engine calls is
//! checked first, since an engine panic would poison the game mutex (dev) or
//! abort the app (release).
//!
//! `game_root_summary` returns the root EV and equity of the solved game for
//! the before/after panel.

use crate::solver::{actions, weighted_average};
use postflop_solver::*;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Mutex;

/// Number of cells of the 13x13 hand grid.
const NUM_CELLS: usize = 13 * 13;

const GAME_UNAVAILABLE: &str = "The game is unavailable after an earlier error; restart the app";

/// A hand class locked to a mix. `cell` is `row * 13 + col` of the hand grid
/// (AA = 0, AKs = 1, AKo = 13, 22 = 168). `mix[a]` is the frequency of action
/// `a` in engine order.
#[derive(Deserialize)]
pub struct NodeLockClassMix {
    cell: usize,
    mix: Vec<f32>,
}

/// One combo frozen at a mix. `pair` is `card1 | card2 << 8`, packed like
/// `game_private_cards` does.
#[derive(Deserialize)]
pub struct NodeLockComboMix {
    pair: u16,
    mix: Vec<f32>,
}

/// One locked flop node (`NodeLockInput` in `src/result-types.ts`).
#[derive(Deserialize)]
pub struct NodeLockInput {
    /// Action indices from the flop root.
    history: Vec<usize>,
    /// Acting player: 0 = OOP, 1 = IP.
    player: usize,
    /// Engine action labels at the node, e.g. "Check:0", "Bet:50".
    actions: Vec<String>,
    /// Explicitly locked hand classes. These win over `frozen`.
    classes: Vec<NodeLockClassMix>,
    /// Combos frozen at their shown mix ("all hands" mode).
    frozen: Vec<NodeLockComboMix>,
}

/// Root EV (chips) and equity (0..1) of a solved game, for [OOP, IP].
#[derive(Serialize)]
pub struct RootSummary {
    ev: [f64; 2],
    equity: [f64; 2],
}

#[tauri::command(async)]
pub fn game_apply_node_locks(
    game_state: tauri::State<Mutex<PostFlopGame>>,
    locks: Vec<NodeLockInput>,
) -> Option<String> {
    match game_state.lock() {
        Ok(mut game) => apply_node_locks(&mut game, &locks).err(),
        Err(_) => Some(GAME_UNAVAILABLE.to_string()),
    }
}

#[tauri::command(async)]
pub fn game_root_summary(
    game_state: tauri::State<Mutex<PostFlopGame>>,
) -> Result<RootSummary, String> {
    match game_state.lock() {
        Ok(mut game) => root_summary(&mut game),
        Err(_) => Err(GAME_UNAVAILABLE.to_string()),
    }
}

/// Locks the flop nodes in `locks`. The memory must be allocated and the game
/// not solved yet. Every lock is checked before the first one is written, so
/// nothing is locked when an error is returned. Locks of the same node are
/// merged, later entries winning per hand. Leaves the game at the root.
pub fn apply_node_locks(game: &mut PostFlopGame, locks: &[NodeLockInput]) -> Result<(), String> {
    // checked before moving around: `back_to_root` panics on an unbuilt game
    if game.is_memory_allocated().is_none() {
        return Err("Node locks need a built tree with allocated memory".to_string());
    }
    if game.is_solved() {
        return Err("Node locks must be applied before solving".to_string());
    }

    let result = apply_checked(game, locks);
    game.back_to_root();
    result
}

fn apply_checked(game: &mut PostFlopGame, locks: &[NodeLockInput]) -> Result<(), String> {
    // check every lock and build one strategy per node
    let mut nodes: Vec<(&[usize], Vec<f32>)> = Vec::new();
    for lock in locks {
        let num_actions = check_lock(game, lock).map_err(|e| at_line(&lock.history, e))?;
        let hands = game.private_cards(lock.player);
        let index = match nodes.iter().position(|(h, _)| *h == lock.history) {
            Some(index) => index,
            None => {
                nodes.push((&lock.history, vec![0.0; num_actions * hands.len()]));
                nodes.len() - 1
            }
        };
        write_mixes(&mut nodes[index].1, hands, lock);
    }

    for (history, strategy) in &nodes {
        if !strategy.iter().any(|&freq| freq > 0.0) {
            continue; // every hand stays free
        }
        let num_actions = goto_flop_node(game, history).map_err(|e| at_line(history, e))?;
        let num_hands = game.private_cards(game.current_player()).len();
        if strategy.len() != num_actions * num_hands {
            return Err(at_line(history, "unexpected strategy size".to_string()));
        }
        game.lock_current_strategy(strategy);
    }

    Ok(())
}

/// Moves to the lock's node and checks the lock against it. Returns the number
/// of actions at the node.
fn check_lock(game: &mut PostFlopGame, lock: &NodeLockInput) -> Result<usize, String> {
    let num_actions = goto_flop_node(game, &lock.history)?;

    let player = game.current_player();
    if player != lock.player {
        return Err(format!(
            "{} acts here, not {}",
            player_name(player),
            player_name(lock.player)
        ));
    }

    let labels = actions(game);
    if labels != lock.actions {
        return Err(format!(
            "the actions here are {}, not {}",
            labels.join(" / "),
            lock.actions.join(" / ")
        ));
    }

    for class in &lock.classes {
        if class.cell >= NUM_CELLS {
            return Err(format!("hand class {} does not exist", class.cell));
        }
        check_mix(&class.mix, num_actions)
            .map_err(|e| format!("hand class {}: {e}", class.cell))?;
    }
    for combo in &lock.frozen {
        check_mix(&combo.mix, num_actions).map_err(|e| format!("combo {}: {e}", combo.pair))?;
    }

    Ok(num_actions)
}

fn check_mix(mix: &[f32], num_actions: usize) -> Result<(), String> {
    if mix.len() != num_actions {
        Err(format!(
            "expected {} frequencies, got {}",
            num_actions,
            mix.len()
        ))
    } else if mix.iter().any(|freq| !freq.is_finite()) {
        Err("a frequency is not a finite number".to_string())
    } else {
        Ok(())
    }
}

/// Plays `history` from the root without dealing a card and checks that it
/// ends at a flop decision node. Returns the number of actions there.
fn goto_flop_node(game: &mut PostFlopGame, history: &[usize]) -> Result<usize, String> {
    game.back_to_root();
    for (step, &action) in history.iter().enumerate() {
        let num_actions = decision_actions(game)?;
        if action >= num_actions {
            return Err(format!(
                "step {} has no action {} ({} actions)",
                step + 1,
                action,
                num_actions
            ));
        }
        game.play(action);
    }

    let num_actions = decision_actions(game)?;
    if game.current_board().len() != 3 {
        return Err("node locks work on flop nodes only".to_string());
    }
    Ok(num_actions)
}

/// Number of actions at the current node if it is a decision node.
fn decision_actions(game: &PostFlopGame) -> Result<usize, String> {
    if game.is_terminal_node() {
        Err("the line reaches the end of the hand".to_string())
    } else if game.is_chance_node() {
        Err("the line goes past the flop".to_string())
    } else {
        Ok(game.available_actions().len())
    }
}

/// Writes the mix of every hand the lock covers into `strategy`
/// (`strategy[a * num_hands + h]`), replacing what an earlier lock of the same
/// node wrote for that hand. Other hands are left as they are (0 = free).
fn write_mixes(strategy: &mut [f32], hands: &[(Card, Card)], lock: &NodeLockInput) {
    let mut class_mix: Vec<Option<&[f32]>> = vec![None; NUM_CELLS];
    for class in &lock.classes {
        if let Some(slot) = class_mix.get_mut(class.cell) {
            *slot = Some(class.mix.as_slice());
        }
    }
    let frozen: HashMap<u16, &[f32]> = lock
        .frozen
        .iter()
        .map(|combo| (sorted_pair(combo.pair), combo.mix.as_slice()))
        .collect();

    let num_hands = hands.len();
    for (hand, &(c1, c2)) in hands.iter().enumerate() {
        let class = class_mix.get(pair_cell(c1, c2)).copied().flatten();
        let mix = class.or_else(|| frozen.get(&pack_pair(c1, c2)).copied());
        if let Some(mix) = mix {
            for (action, &freq) in mix.iter().enumerate() {
                if let Some(slot) = strategy.get_mut(action * num_hands + hand) {
                    // +0.0, never -0.0: the engine ignores a locked -0.0
                    *slot = if freq > 0.0 { freq } else { 0.0 };
                }
            }
        }
    }
}

/// Hand grid cell (`row * 13 + col`) of a card pair. Mirrors
/// `cardPairCellIndex` in `src/utils.ts`.
fn pair_cell(card1: Card, card2: Card) -> usize {
    let (low, high) = if card1 > card2 {
        (card2, card1)
    } else {
        (card1, card2)
    };
    let high_rank = (high >> 2) as usize;
    let low_rank = (low >> 2) as usize;
    let (row, col) = if high & 3 == low & 3 {
        (12 - high_rank, 12 - low_rank) // suited
    } else {
        (12 - low_rank, 12 - high_rank) // offsuit or pair
    };
    row * 13 + col
}

fn pack_pair(c1: Card, c2: Card) -> u16 {
    (c1 as u16) | (c2 as u16) << 8
}

/// `pair` with the lower card in the low byte.
fn sorted_pair(pair: u16) -> u16 {
    let (a, b) = ((pair & 0xff) as Card, (pair >> 8) as Card);
    pack_pair(a.min(b), a.max(b))
}

fn at_line(history: &[usize], error: String) -> String {
    if history.is_empty() {
        format!("Node lock at the flop root: {error}")
    } else {
        format!("Node lock at line {history:?}: {error}")
    }
}

fn player_name(player: usize) -> String {
    match player {
        0 => "OOP".to_string(),
        1 => "IP".to_string(),
        _ => format!("player {player}"),
    }
}

/// Root EV and equity of the solved game: normalizer-weighted averages (0.0
/// for a player with no weight). Keeps the current node.
pub fn root_summary(game: &mut PostFlopGame) -> Result<RootSummary, String> {
    if !game.is_solved() {
        return Err("The game is not solved".to_string());
    }

    let history = game.history().to_vec();
    game.back_to_root();
    game.cache_normalized_weights();

    let mut summary = RootSummary {
        ev: [0.0; 2],
        equity: [0.0; 2],
    };
    for player in 0..2 {
        let normalizer = game.normalized_weights(player);
        if normalizer.iter().any(|&w| w > 0.0) {
            let ev = weighted_average(&game.expected_values(player), normalizer);
            let equity = weighted_average(&game.equity(player), normalizer);
            summary.ev[player] = finite_or_zero(ev);
            summary.equity[player] = finite_or_zero(equity);
        }
    }

    game.apply_history(&history);
    Ok(summary)
}

fn finite_or_zero(value: f64) -> f64 {
    if value.is_finite() {
        value
    } else {
        0.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    type ClassMixes<'a> = &'a [(usize, &'a [f32])];

    const OOP_RANGE: &str = "AA,KK,AKs,QJs,87s";
    const IP_RANGE: &str = "QQ,JJ,99,66,AQs,KQs,T9s";

    const ROOT: [&str; 2] = ["Check:0", "Bet:50"];
    const VS_BET: [&str; 3] = ["Fold:0", "Call:0", "Raise:150"];
    const VS_RAISE: [&str; 3] = ["Fold:0", "Call:0", "Allin:200"];
    const CHECK: &[f32] = &[1.0, 0.0];
    const BET: &[f32] = &[0.0, 1.0];

    // hand grid cells
    const AA: usize = 0;
    const AKS: usize = 1;
    const KK: usize = 14;
    const QQ: usize = 28;
    const QJS: usize = 29;
    const NINES: usize = 70;

    /// Small game on Td9d6h (a turn game if `turn` is dealt): 50% pot bets and
    /// 3x raises on the flop, checks only on the turn and river.
    fn build_game(turn: Card) -> PostFlopGame {
        let sizes = BetSizeOptions::try_from(("50%", "3x")).unwrap();
        let card_config = CardConfig {
            range: [OOP_RANGE.parse().unwrap(), IP_RANGE.parse().unwrap()],
            flop: flop_from_str("Td9d6h").unwrap(),
            turn,
            river: NOT_DEALT,
        };
        let tree_config = TreeConfig {
            initial_state: match turn {
                NOT_DEALT => BoardState::Flop,
                _ => BoardState::Turn,
            },
            starting_pot: 100,
            effective_stack: 200,
            flop_bet_sizes: [sizes.clone(), sizes],
            ..Default::default()
        };
        let action_tree = ActionTree::new(tree_config).unwrap();
        PostFlopGame::with_config(card_config, action_tree).unwrap()
    }

    fn allocated_game() -> PostFlopGame {
        let mut game = build_game(NOT_DEALT);
        game.allocate_memory(false);
        game
    }

    fn lock(
        history: &[usize],
        player: usize,
        labels: &[&str],
        classes: ClassMixes,
        frozen: &[(u16, &[f32])],
    ) -> NodeLockInput {
        NodeLockInput {
            history: history.to_vec(),
            player,
            actions: labels.iter().map(|s| s.to_string()).collect(),
            classes: classes
                .iter()
                .map(|&(cell, mix)| NodeLockClassMix {
                    cell,
                    mix: mix.to_vec(),
                })
                .collect(),
            frozen: frozen
                .iter()
                .map(|&(pair, mix)| NodeLockComboMix {
                    pair,
                    mix: mix.to_vec(),
                })
                .collect(),
        }
    }

    fn hole(s: &str) -> (Card, Card) {
        (
            card_from_str(&s[0..2]).unwrap(),
            card_from_str(&s[2..4]).unwrap(),
        )
    }

    /// Grid cell of each hand of `player`.
    fn hand_cells(game: &PostFlopGame, player: usize) -> Vec<usize> {
        game.private_cards(player)
            .iter()
            .map(|&(c1, c2)| pair_cell(c1, c2))
            .collect()
    }

    /// Mix of `hand` in a strategy laid out as `strategy[a * num_hands + h]`.
    fn mix_of(strategy: &[f32], num_hands: usize, hand: usize) -> Vec<f32> {
        (0..strategy.len() / num_hands)
            .map(|action| strategy[action * num_hands + hand])
            .collect()
    }

    /// Every flop decision node, as action lines from the root.
    fn flop_nodes(game: &mut PostFlopGame) -> Vec<Vec<usize>> {
        let mut nodes = Vec::new();
        let mut stack = vec![Vec::new()];
        while let Some(history) = stack.pop() {
            game.apply_history(&history);
            if game.is_terminal_node() || game.is_chance_node() {
                continue;
            }
            for action in 0..game.available_actions().len() {
                let mut next = history.clone();
                next.push(action);
                stack.push(next);
            }
            nodes.push(history);
        }
        game.back_to_root();
        nodes
    }

    /// Cell and locked mix (None: free) of each hand of the acting player at
    /// `history`, or None if the node is not locked. Leaves the game at the root.
    fn locked_mixes(
        game: &mut PostFlopGame,
        history: &[usize],
    ) -> Option<Vec<(usize, Option<Vec<f32>>)>> {
        game.apply_history(history);
        let cells = hand_cells(game, game.current_player());
        let locking = game.current_locking_strategy();
        game.back_to_root();
        let locking = locking?;
        let mixes = cells
            .iter()
            .enumerate()
            .map(|(hand, &cell)| {
                let mix = mix_of(&locking, cells.len(), hand);
                (cell, mix.iter().any(|&f| f >= 0.0).then_some(mix))
            })
            .collect();
        Some(mixes)
    }

    /// Cell and strategy of each hand of the acting player at `history`.
    fn strategy_mixes(game: &mut PostFlopGame, history: &[usize]) -> Vec<(usize, Vec<f32>)> {
        game.apply_history(history);
        let cells = hand_cells(game, game.current_player());
        let strategy = game.strategy();
        game.back_to_root();
        cells
            .iter()
            .enumerate()
            .map(|(hand, &cell)| (cell, mix_of(&strategy, cells.len(), hand)))
            .collect()
    }

    fn assert_mix(actual: &[f32], expected: &[f32]) {
        assert_eq!(actual.len(), expected.len(), "{actual:?} vs {expected:?}");
        for (a, e) in actual.iter().zip(expected) {
            assert!((a - e).abs() < 1e-4, "{actual:?} vs {expected:?}");
        }
    }

    /// Checks the locked mix of every hand at `history`: the mix of its class
    /// in `classes`, else `rest` (None: the hand must be free).
    fn assert_locked(
        game: &mut PostFlopGame,
        history: &[usize],
        classes: ClassMixes,
        rest: Option<&[f32]>,
    ) {
        let mixes = locked_mixes(game, history).expect("the node should be locked");
        for (cell, mix) in mixes {
            let expected = classes
                .iter()
                .find(|&&(c, _)| c == cell)
                .map(|&(_, mix)| mix)
                .or(rest);
            match (&mix, expected) {
                (Some(mix), Some(expected)) => assert_mix(mix, expected),
                (None, None) => {}
                _ => panic!("cell {cell} at {history:?}: {mix:?}, expected {expected:?}"),
            }
        }
    }

    /// Checks that the hands of `classes` play their mix at `history`.
    fn assert_strategy(game: &mut PostFlopGame, history: &[usize], classes: ClassMixes) {
        for (cell, mix) in strategy_mixes(game, history) {
            if let Some(&(_, expected)) = classes.iter().find(|&&(c, _)| c == cell) {
                assert_mix(&mix, expected);
            }
        }
    }

    #[test]
    fn cell_mapping_mirrors_the_grid() {
        let cell = |s: &str| {
            let (c1, c2) = hole(s);
            assert_eq!(pair_cell(c1, c2), pair_cell(c2, c1), "{s}");
            pair_cell(c1, c2)
        };
        assert_eq!(cell("AcAd"), AA);
        assert_eq!(cell("AsKs"), AKS);
        assert_eq!(cell("AhKd"), 13);
        assert_eq!(cell("KcKs"), KK);
        assert_eq!(cell("QdQh"), QQ);
        assert_eq!(cell("QsJs"), QJS);
        assert_eq!(cell("9c9h"), NINES);
        assert_eq!(cell("2c2d"), 168);
        assert_eq!(cell("3s2s"), 11 * 13 + 12);
        assert_eq!(cell("3h2c"), 12 * 13 + 11);

        let (c1, c2) = hole("2c3d");
        assert_eq!(sorted_pair(pack_pair(c2, c1)), pack_pair(c1, c2));
    }

    #[test]
    fn input_matches_the_ts_contract() {
        let json = r#"[{
            "history": [0],
            "player": 1,
            "actions": ["Check:0", "Bet:50"],
            "classes": [{ "cell": 28, "mix": [1, 0] }],
            "frozen": [{ "pair": 1029, "mix": [0.5, 0.5] }]
        }]"#;
        let locks: Vec<NodeLockInput> = serde_json::from_str(json).unwrap();
        assert_eq!(locks[0].history, [0]);
        assert_eq!(locks[0].classes[0].cell, QQ);
        assert_eq!(locks[0].frozen[0].pair, 1029);

        let mut game = allocated_game();
        apply_node_locks(&mut game, &locks).unwrap();
        assert_locked(&mut game, &[0], &[(QQ, CHECK)], None);
    }

    #[test]
    fn class_lock_at_root_holds_after_solving() {
        let mut game = allocated_game();
        let classes: ClassMixes = &[(AA, &[0.25, 0.75])];
        apply_node_locks(&mut game, &[lock(&[], 0, &ROOT, classes, &[])]).unwrap();
        assert!(game.history().is_empty());
        assert_locked(&mut game, &[], classes, None);

        solve(&mut game, 300, 0.5, false);
        assert_strategy(&mut game, &[], classes);
        let free_differs = strategy_mixes(&mut game, &[])
            .iter()
            .any(|(cell, mix)| *cell != AA && (mix[0] - 0.25).abs() > 0.05);
        assert!(free_differs, "the free classes should find their own mix");
    }

    #[test]
    fn solve_with_class_lock_converges() {
        let mut game = allocated_game();
        let classes: ClassMixes = &[(KK, CHECK)];
        apply_node_locks(&mut game, &[lock(&[], 0, &ROOT, classes, &[])]).unwrap();

        let target = 0.2; // 0.2% of the pot
        let exploitability = solve(&mut game, 1000, target, false);
        assert!(exploitability <= target, "exploitability {exploitability}");
        assert_strategy(&mut game, &[], classes);
    }

    #[test]
    fn all_hands_mode_freezes_the_rest_and_classes_win() {
        let mut game = allocated_game();
        let hands = game.private_cards(0).to_vec();
        let mut frozen: Vec<(u16, &[f32])> = hands
            .iter()
            .map(|&(c1, c2)| (pack_pair(c1, c2), CHECK))
            .collect();
        frozen[0].0 = pack_pair(hands[0].1, hands[0].0); // reversed byte order
        let (c1, c2) = hole("2c2d");
        frozen.push((pack_pair(c1, c2), BET)); // not in the range
        let classes: ClassMixes = &[(AA, BET)];
        apply_node_locks(&mut game, &[lock(&[], 0, &ROOT, classes, &frozen)]).unwrap();
        assert_locked(&mut game, &[], classes, Some(CHECK));
    }

    #[test]
    fn locks_at_non_root_flop_nodes() {
        let mut game = allocated_game();
        let nodes: [(&[usize], usize, &[&str], ClassMixes); 4] = [
            (&[0], 1, &ROOT, &[(QQ, CHECK)]),                   // IP vs check
            (&[1], 1, &VS_BET, &[(NINES, &[0.0, 0.0, 1.0])]),   // IP vs bet
            (&[0, 1], 0, &VS_BET, &[(AKS, &[1.0, 0.0, 0.0])]),  // OOP vs check-bet
            (&[1, 2], 0, &VS_RAISE, &[(KK, &[0.0, 0.5, 0.5])]), // OOP vs raise
        ];
        let locks: Vec<_> = nodes
            .iter()
            .map(|&(history, player, labels, classes)| lock(history, player, labels, classes, &[]))
            .collect();
        apply_node_locks(&mut game, &locks).unwrap();
        assert!(game.history().is_empty());

        for history in flop_nodes(&mut game) {
            match nodes.iter().find(|node| node.0 == history.as_slice()) {
                Some(&(_, _, _, classes)) => assert_locked(&mut game, &history, classes, None),
                None => assert!(
                    locked_mixes(&mut game, &history).is_none(),
                    "{history:?} should not be locked"
                ),
            }
        }

        solve(&mut game, 300, 0.5, false);
        for &(history, _, _, classes) in &nodes {
            assert_strategy(&mut game, history, classes);
        }
    }

    #[test]
    fn locks_hold_with_compression() {
        let mut game = build_game(NOT_DEALT);
        game.allocate_memory(true); // 16-bit storage
        let root: ClassMixes = &[(AA, &[0.25, 0.75])];
        let vs_bet: ClassMixes = &[(NINES, &[0.0, 0.0, 1.0])];
        let locks = [
            lock(&[], 0, &ROOT, root, &[]),
            lock(&[1], 1, &VS_BET, vs_bet, &[]),
        ];
        apply_node_locks(&mut game, &locks).unwrap();
        assert_locked(&mut game, &[], root, None);
        assert_locked(&mut game, &[1], vs_bet, None);

        solve(&mut game, 300, 0.5, false);
        assert_strategy(&mut game, &[], root);
        assert_strategy(&mut game, &[1], vs_bet);

        let summary = root_summary(&mut game).unwrap();
        let equity = summary.equity[0] + summary.equity[1];
        assert!((equity - 1.0).abs() < 1e-3, "equities sum to {equity}");
        let ev = summary.ev[0] + summary.ev[1];
        assert!((ev - 100.0).abs() < 0.5, "EVs sum to {ev}");
    }

    #[test]
    fn locks_of_the_same_node_are_merged() {
        let mut game = allocated_game();
        let first: ClassMixes = &[(AA, CHECK), (KK, CHECK)];
        let second: ClassMixes = &[(KK, BET), (AKS, &[0.5, 0.5])];
        let locks = [
            lock(&[], 0, &ROOT, first, &[]),
            lock(&[], 0, &ROOT, second, &[]),
        ];
        apply_node_locks(&mut game, &locks).unwrap();
        let merged: ClassMixes = &[(AA, CHECK), (KK, BET), (AKS, &[0.5, 0.5])];
        assert_locked(&mut game, &[], merged, None);
    }

    #[test]
    fn zero_and_negative_frequencies() {
        let mut game = allocated_game();
        let locks = [
            // AA: negative counts as 0; KK: all 0 stays free; AKs: normalized;
            // QJs: -0.0 must still lock its action at 0
            lock(
                &[],
                0,
                &ROOT,
                &[
                    (AA, &[-1.0, 2.0]),
                    (KK, &[0.0, 0.0]),
                    (AKS, &[0.2, 0.2]),
                    (QJS, &[1.0, -0.0]),
                ],
                &[],
            ),
            // nothing positive: the node is not locked at all
            lock(&[0], 1, &ROOT, &[(QQ, &[0.0, -0.0])], &[]),
        ];
        apply_node_locks(&mut game, &locks).unwrap();
        let expected: ClassMixes = &[(AA, BET), (AKS, &[0.5, 0.5]), (QJS, CHECK)];
        assert_locked(&mut game, &[], expected, None);
        assert_strategy(&mut game, &[], expected);
        assert!(locked_mixes(&mut game, &[0]).is_none());
    }

    #[test]
    fn invalid_locks_are_refused_without_panicking() {
        let mut game = allocated_game();
        let nodes = flop_nodes(&mut game);
        assert_eq!(nodes.len(), 8);

        let aa_bet: ClassMixes = &[(AA, BET)];
        let qq_check: ClassMixes = &[(QQ, CHECK)];
        let (c1, c2) = hole("AcAd");
        let aa_pair = pack_pair(c1, c2);

        let cases = [
            (
                "bad labels",
                "the actions here are",
                lock(&[], 0, &["Check:0", "Bet:75"], aa_bet, &[]),
            ),
            (
                "labels of another node",
                "the actions here are",
                lock(&[1], 1, &ROOT, qq_check, &[]),
            ),
            (
                "wrong player",
                "OOP acts here, not IP",
                lock(&[], 1, &ROOT, aa_bet, &[]),
            ),
            (
                "player out of range",
                "not player 2",
                lock(&[], 2, &ROOT, aa_bet, &[]),
            ),
            (
                "ends at the turn",
                "past the flop",
                lock(&[0, 0], 0, &ROOT, aa_bet, &[]),
            ),
            (
                "path into the turn",
                "past the flop",
                lock(&[0, 0, 0], 0, &ROOT, aa_bet, &[]),
            ),
            (
                "bet-call reaches the turn",
                "past the flop",
                lock(&[1, 1], 0, &ROOT, aa_bet, &[]),
            ),
            (
                "ends at a fold",
                "end of the hand",
                lock(&[1, 0], 0, &ROOT, aa_bet, &[]),
            ),
            (
                "past a fold",
                "end of the hand",
                lock(&[1, 0, 0], 0, &ROOT, aa_bet, &[]),
            ),
            (
                "all-in call",
                "end of the hand",
                lock(&[1, 2, 2, 1], 0, &ROOT, aa_bet, &[]),
            ),
            (
                "bad action index",
                "no action 2",
                lock(&[2], 1, &ROOT, qq_check, &[]),
            ),
            (
                "bad later index",
                "no action 7",
                lock(&[0, 7], 0, &VS_BET, aa_bet, &[]),
            ),
            (
                "short mix",
                "expected 2 frequencies, got 1",
                lock(&[], 0, &ROOT, &[(AA, &[1.0])], &[]),
            ),
            (
                "long mix",
                "expected 2 frequencies, got 3",
                lock(&[], 0, &ROOT, &[(AA, &[0.5, 0.25, 0.25])], &[]),
            ),
            (
                "short frozen mix",
                "expected 2 frequencies, got 1",
                lock(&[], 0, &ROOT, &[], &[(aa_pair, &[1.0])]),
            ),
            (
                "NaN",
                "not a finite number",
                lock(&[], 0, &ROOT, &[(AA, &[f32::NAN, 1.0])], &[]),
            ),
            (
                "infinity",
                "not a finite number",
                lock(&[], 0, &ROOT, &[(AA, &[f32::INFINITY, 0.0])], &[]),
            ),
            (
                "frozen NaN",
                "not a finite number",
                lock(&[], 0, &ROOT, &[], &[(aa_pair, &[f32::NAN, 1.0])]),
            ),
            (
                "no such cell",
                "hand class 169 does not exist",
                lock(&[], 0, &ROOT, &[(NUM_CELLS, BET)], &[]),
            ),
        ];

        for (name, reason, bad) in cases {
            // a valid lock first: nothing may be applied when a later one fails
            let valid = lock(&[], 0, &ROOT, aa_bet, &[]);
            match apply_node_locks(&mut game, &[valid, bad]) {
                Ok(()) => panic!("{name}: should be refused"),
                Err(e) => assert!(
                    e.starts_with("Node lock at") && e.contains(reason),
                    "{name}: {e}"
                ),
            }
            assert!(game.history().is_empty(), "{name}: not back at the root");
            for history in &nodes {
                assert!(
                    locked_mixes(&mut game, history).is_none(),
                    "{name}: {history:?} is locked"
                );
            }
        }

        // the game is still usable
        apply_node_locks(&mut game, &[lock(&[], 0, &ROOT, aa_bet, &[])]).unwrap();
        solve(&mut game, 10, 0.0, false);
        assert_strategy(&mut game, &[], aa_bet);
    }

    #[test]
    fn unallocated_solved_or_turn_games_are_refused() {
        let locks = [lock(&[], 0, &ROOT, &[(AA, BET)], &[])];
        let refused = |game: &mut PostFlopGame, locks: &[NodeLockInput], reason: &str| {
            let error = apply_node_locks(game, locks).unwrap_err();
            assert!(error.contains(reason), "{error}");
        };

        let mut empty = PostFlopGame::default();
        refused(&mut empty, &locks, "allocated memory");
        assert!(root_summary(&mut empty).is_err());

        let mut built = build_game(NOT_DEALT);
        refused(&mut built, &locks, "allocated memory");
        assert!(root_summary(&mut built).is_err());

        let mut allocated = allocated_game();
        assert!(root_summary(&mut allocated).is_err());

        let mut solved = allocated_game();
        finalize(&mut solved);
        refused(&mut solved, &locks, "before solving");

        let mut turn_game = build_game(card_from_str("2c").unwrap());
        turn_game.allocate_memory(false);
        let turn_locks = [lock(&[], 0, &["Check:0"], &[(AA, &[1.0])], &[])];
        refused(&mut turn_game, &turn_locks, "flop nodes only");
    }

    #[test]
    fn missing_or_unready_bunching_data_is_refused_without_panicking() {
        // e.g. the user clicked Clear on the bunching page while a locked
        // re-solve was rebuilding the tree
        let mut game = allocated_game();
        let error = crate::solver::set_bunching(&mut game, None).unwrap();
        assert!(error.contains("not ready"), "{error}");

        let flop = flop_from_str("Td9d6h").unwrap();
        let unready = BunchingData::new(&["22+".parse().unwrap()], flop).unwrap();
        let error = crate::solver::set_bunching(&mut game, Some(&unready)).unwrap();
        assert!(error.contains("not ready"), "{error}");

        // the game is still usable
        let aa_bet: ClassMixes = &[(AA, BET)];
        apply_node_locks(&mut game, &[lock(&[], 0, &ROOT, aa_bet, &[])]).unwrap();
        solve(&mut game, 10, 0.0, false);
        assert_strategy(&mut game, &[], aa_bet);
    }

    #[test]
    fn root_summary_is_sane_and_only_ev_moves_with_locks() {
        let mut game = allocated_game();
        solve(&mut game, 300, 0.25, false);
        game.apply_history(&[0, 1]);
        let base = root_summary(&mut game).unwrap();
        assert_eq!(game.history(), &[0, 1]);

        let equity = base.equity[0] + base.equity[1];
        assert!((equity - 1.0).abs() < 1e-3, "equities sum to {equity}");
        let ev = base.ev[0] + base.ev[1];
        assert!((ev - 100.0).abs() < 1e-2, "EVs sum to {ev}");

        let json = serde_json::to_value(&base).unwrap();
        assert_eq!(json["ev"].as_array().unwrap().len(), 2);
        assert_eq!(json["equity"].as_array().unwrap().len(), 2);

        // OOP always checks: the same equity, a lower EV for OOP
        let mut locked = allocated_game();
        let all_check: Vec<(usize, &[f32])> = hand_cells(&locked, 0)
            .into_iter()
            .map(|cell| (cell, CHECK))
            .collect();
        apply_node_locks(&mut locked, &[lock(&[], 0, &ROOT, &all_check, &[])]).unwrap();
        solve(&mut locked, 300, 0.25, false);
        let after = root_summary(&mut locked).unwrap();
        for player in 0..2 {
            assert!((after.equity[player] - base.equity[player]).abs() < 1e-9);
        }
        let (before_ev, after_ev) = (base.ev[0], after.ev[0]);
        assert!(
            after_ev < before_ev - 1.0,
            "OOP EV {before_ev} -> {after_ev}"
        );
    }
}
