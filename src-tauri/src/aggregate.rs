//! Turn / river aggregate reports: solve one game per next card, starting on
//! that street, and summarize the strategy at a few fixed decision points.
//!
//! Given a 3-card board, each call solves one turn card (game starts on the
//! turn). Given a 4-card board, it solves one river card (game starts on the
//! river). Each call uses its own `PostFlopGame`, so the main solve (the
//! `PostFlopGame` held in Tauri state) is never touched. The frontend loops
//! over the cards to show progress and allow stopping.

use crate::range::RangeManager;
use crate::solver::{actions, weighted_average};
use postflop_solver::*;
use rayon::ThreadPool;
use serde::Serialize;
use std::sync::Mutex;
use sysinfo::{System, SystemExt};

/// Strategy summary at one decision point. `actions` is empty when the node
/// does not exist in the tree or the acting player's range is empty there.
#[derive(Serialize, Default)]
pub struct AggregateNode {
    actions: Vec<String>,
    freqs: Vec<f64>,
    combos: f64,
}

#[derive(Serialize, Default)]
pub struct AggregateResult {
    error: Option<String>,
    iterations: u32,
    /// Exploitability in chips.
    exploitability: f64,
    /// Street-root equity and EV (chips) for [OOP, IP].
    equity: [f64; 2],
    ev: [f64; 2],
    combos: [f64; 2],
    /// Fixed order: OOP first action, IP vs check, IP vs bet, OOP vs check-bet.
    nodes: Vec<AggregateNode>,
}

fn error_result(message: String) -> AggregateResult {
    AggregateResult {
        error: Some(message),
        ..Default::default()
    }
}

fn round4(value: f64) -> f64 {
    if value.is_finite() {
        (value * 10000.0).round() / 10000.0
    } else {
        0.0
    }
}

/// Index of the check action at the current node.
fn check_index(game: &PostFlopGame) -> Option<usize> {
    game.available_actions()
        .iter()
        .position(|a| matches!(a, Action::Check))
}

/// Index of the first bet at the current node (falls back to all-in when the
/// tree has no regular bet, e.g. a bet size larger than the stack).
fn bet_index(game: &PostFlopGame) -> Option<usize> {
    let available = game.available_actions();
    available
        .iter()
        .position(|a| matches!(a, Action::Bet(_)))
        .or_else(|| available.iter().position(|a| matches!(a, Action::AllIn(_))))
}

/// Summarize the strategy of the player to act at the current node.
fn summarize_node(game: &mut PostFlopGame) -> AggregateNode {
    if game.is_terminal_node() || game.is_chance_node() {
        return AggregateNode::default();
    }

    let player = game.current_player();
    let weights = game.weights(player).to_vec();
    let combos: f64 = weights.iter().map(|&w| w as f64).sum();
    if combos <= 0.0 {
        return AggregateNode::default();
    }

    // Weight each hand by its reach, adjusted for card removal against the
    // opponent's range (same as the per-card chance reports), unless the
    // opponent's range is empty here.
    let opponent_empty = game.weights(player ^ 1).iter().all(|&w| w <= 0.0);
    game.cache_normalized_weights();
    let ws = if opponent_empty {
        weights
    } else {
        game.normalized_weights(player).to_vec()
    };

    let strategy = game.strategy();
    let num_hands = game.private_cards(player).len();
    let action_names = actions(game);
    let freqs = (0..action_names.len())
        .map(|i| {
            round4(weighted_average(
                &strategy[i * num_hands..(i + 1) * num_hands],
                &ws,
            ))
        })
        .collect();

    AggregateNode {
        actions: action_names,
        freqs,
        combos: round4(combos),
    }
}

/// Walk `path` from the root (each step chooses an action index), summarize
/// that node, and return to the root.
fn node_at(game: &mut PostFlopGame, path: &[fn(&PostFlopGame) -> Option<usize>]) -> AggregateNode {
    game.back_to_root();
    for step in path {
        if game.is_terminal_node() || game.is_chance_node() {
            game.back_to_root();
            return AggregateNode::default();
        }
        match step(game) {
            Some(index) => game.play(index),
            None => {
                game.back_to_root();
                return AggregateNode::default();
            }
        }
    }
    let node = summarize_node(game);
    game.back_to_root();
    node
}

#[tauri::command(async)]
#[allow(clippy::too_many_arguments)]
pub fn aggregate_solve_street(
    range_state: tauri::State<Mutex<RangeManager>>,
    pool_state: tauri::State<Mutex<ThreadPool>>,
    board: Vec<u8>,
    card: u8,
    starting_pot: i32,
    effective_stack: i32,
    bet_sizes: String,
    raise_sizes: String,
    target_exploitability: f64,
    max_iterations: u32,
    enable_compression: bool,
) -> AggregateResult {
    let range = {
        let ranges = &range_state.lock().unwrap().0;
        [ranges[0].clone(), ranges[1].clone()]
    };
    let pool = pool_state.lock().unwrap();
    solve_street_report(
        range,
        &pool,
        &board,
        card,
        starting_pot,
        effective_stack,
        &bet_sizes,
        &raise_sizes,
        target_exploitability,
        max_iterations,
        enable_compression,
    )
}

/// Solve one next card on `board` and summarize it: `board` is the flop (the
/// game starts on the turn `card`) or flop + turn (the game starts on the
/// river `card`). Separate from the Tauri command so it can be tested without
/// Tauri state.
#[allow(clippy::too_many_arguments)]
pub fn solve_street_report(
    range: [Range; 2],
    pool: &ThreadPool,
    board: &[u8],
    card: u8,
    starting_pot: i32,
    effective_stack: i32,
    bet_sizes: &str,
    raise_sizes: &str,
    target_exploitability: f64,
    max_iterations: u32,
    enable_compression: bool,
) -> AggregateResult {
    let (turn, river, initial_state) = match board.len() {
        3 => (card, NOT_DEALT, BoardState::Turn),
        4 => (board[3], card, BoardState::River),
        _ => {
            return error_result("Board must have 3 or 4 cards".to_string());
        }
    };

    let card_config = CardConfig {
        range,
        flop: [board[0], board[1], board[2]],
        turn,
        river,
    };

    let sizes = match BetSizeOptions::try_from((bet_sizes, raise_sizes)) {
        Ok(sizes) => sizes,
        Err(e) => return error_result(format!("Invalid bet/raise size: {e}")),
    };

    // One bet + one raise size for both players on every street. No
    // automatic all-in action, so each node holds just the configured sizes.
    let tree_config = TreeConfig {
        initial_state,
        starting_pot,
        effective_stack,
        rake_rate: 0.0,
        rake_cap: 0.0,
        flop_bet_sizes: [sizes.clone(), sizes.clone()],
        turn_bet_sizes: [sizes.clone(), sizes.clone()],
        river_bet_sizes: [sizes.clone(), sizes],
        turn_donk_sizes: None,
        river_donk_sizes: None,
        add_allin_threshold: 0.0,
        force_allin_threshold: 0.15,
        merging_threshold: 0.0,
    };

    let action_tree = match ActionTree::new(tree_config) {
        Ok(tree) => tree,
        Err(e) => return error_result(e),
    };

    let mut game = match PostFlopGame::with_config(card_config, action_tree) {
        Ok(game) => game,
        Err(e) => return error_result(e),
    };

    let (uncompressed, compressed) = game.memory_usage();
    let required = if enable_compression {
        compressed
    } else {
        uncompressed
    };
    let mut system = System::new();
    system.refresh_memory();
    let available = system.available_memory();
    if required > available {
        return error_result(format!(
            "Needs {:.2} GB but only {:.2} GB is available{}",
            required as f64 / 1e9,
            available as f64 / 1e9,
            if enable_compression {
                ""
            } else {
                "; try enabling compression"
            }
        ));
    }

    game.allocate_memory(enable_compression);

    let target = (starting_pot as f64 * target_exploitability / 100.0) as f32;
    let (iterations, exploitability) = pool.install(|| {
        let mut exploitability = compute_exploitability(&game);
        let mut iteration = 0;
        while iteration < max_iterations && exploitability > target {
            solve_step(&game, iteration);
            iteration += 1;
            if iteration % 10 == 0 || iteration == max_iterations {
                exploitability = compute_exploitability(&game);
            }
        }
        finalize(&mut game);
        (iteration, exploitability)
    });

    // Street-root equity / EV for both players.
    game.back_to_root();
    game.cache_normalized_weights();
    let mut equity = [0.0; 2];
    let mut ev = [0.0; 2];
    let mut combos = [0.0; 2];
    for player in 0..2 {
        let normalizer = game.normalized_weights(player).to_vec();
        equity[player] = round4(weighted_average(&game.equity(player), &normalizer));
        ev[player] = round4(weighted_average(&game.expected_values(player), &normalizer));
        combos[player] = round4(game.weights(player).iter().map(|&w| w as f64).sum());
    }

    let nodes = vec![
        node_at(&mut game, &[]),
        node_at(&mut game, &[check_index]),
        node_at(&mut game, &[bet_index]),
        node_at(&mut game, &[check_index, bet_index]),
    ];

    AggregateResult {
        error: None,
        iterations,
        exploitability: round4(exploitability as f64),
        equity,
        ev,
        combos,
        nodes,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rayon::ThreadPoolBuilder;

    fn serialize(result: &AggregateResult) -> serde_json::Value {
        serde_json::to_value(result).unwrap()
    }

    #[test]
    fn turn_report_frequencies_sum_to_one() {
        let oop: Range = "TT+,AJs+,KQs,AQo+".parse().unwrap();
        let ip: Range = "QQ-88,AQs-ATs,KJs+,QJs,JTs,AQo-AJo,KQo".parse().unwrap();
        let flop = flop_from_str("Td9d6h").unwrap();
        let turn = card_from_str("Qc").unwrap();
        let pool = ThreadPoolBuilder::new().build().unwrap();

        let result = solve_street_report(
            [oop, ip],
            &pool,
            &flop,
            turn,
            100,
            200,
            "50%",
            "3x",
            1.0,
            200,
            false,
        );
        let json = serialize(&result);
        assert!(json["error"].is_null(), "error: {}", json["error"]);
        assert!(json["iterations"].as_u64().unwrap() > 0);

        let nodes = json["nodes"].as_array().unwrap();
        assert_eq!(nodes.len(), 4);

        let expected_first = ["Check:0", "Check:0", "Fold:0", "Fold:0"];
        for (node, first) in nodes.iter().zip(expected_first) {
            let actions = node["actions"].as_array().unwrap();
            assert_eq!(actions[0], first, "node: {node}");
            let sum: f64 = node["freqs"]
                .as_array()
                .unwrap()
                .iter()
                .map(|f| f.as_f64().unwrap())
                .sum();
            assert!((sum - 1.0).abs() < 1e-3, "freqs sum {sum} in {node}");
        }

        // OOP root: check + one bet (50% of 100 = 50).
        assert_eq!(nodes[0]["actions"][1], "Bet:50");
        // Facing a bet: fold, call, raise.
        assert_eq!(nodes[2]["actions"].as_array().unwrap().len(), 3);

        let eq = json["equity"][0].as_f64().unwrap() + json["equity"][1].as_f64().unwrap();
        assert!(eq > 0.9 && eq < 1.1, "equities should sum to ~1, got {eq}");
    }

    #[test]
    fn river_report_frequencies_sum_to_one() {
        let oop: Range = "TT+,AJs+,KQs,AQo+".parse().unwrap();
        let ip: Range = "QQ-88,AQs-ATs,KJs+,QJs,JTs,AQo-AJo,KQo".parse().unwrap();
        let flop = flop_from_str("Td9d6h").unwrap();
        let board = [flop[0], flop[1], flop[2], card_from_str("Qc").unwrap()];
        let river = card_from_str("2s").unwrap();
        let pool = ThreadPoolBuilder::new().build().unwrap();

        let result = solve_street_report(
            [oop, ip],
            &pool,
            &board,
            river,
            100,
            200,
            "50%",
            "3x",
            1.0,
            200,
            false,
        );
        let json = serialize(&result);
        assert!(json["error"].is_null(), "error: {}", json["error"]);

        let nodes = json["nodes"].as_array().unwrap();
        assert_eq!(nodes.len(), 4);
        assert_eq!(nodes[0]["actions"][0], "Check:0");
        assert_eq!(nodes[0]["actions"][1], "Bet:50");
        for node in nodes {
            let sum: f64 = node["freqs"]
                .as_array()
                .unwrap()
                .iter()
                .map(|f| f.as_f64().unwrap())
                .sum();
            assert!((sum - 1.0).abs() < 1e-3, "freqs sum {sum} in {node}");
        }

        // A river card already on the board is rejected.
        let pool1 = ThreadPoolBuilder::new().num_threads(1).build().unwrap();
        let dup = solve_street_report(
            ["AA".parse().unwrap(), "KK".parse().unwrap()],
            &pool1,
            &board,
            board[3],
            100,
            200,
            "50%",
            "3x",
            1.0,
            10,
            false,
        );
        assert!(serialize(&dup)["error"].is_string());
    }

    /// Timing check with wide, realistic ranges:
    /// `cargo test --release --manifest-path src-tauri/Cargo.toml timing -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn turn_report_timing() {
        let oop: Range = "22+,A2s+,K5s+,Q8s+,J8s+,T8s+,97s+,87s,76s,65s,ATo+,KJo+,QJo"
            .parse()
            .unwrap();
        let ip: Range =
            "QQ-22,AQs-A2s,K2s+,Q5s+,J7s+,T7s+,96s+,86s+,75s+,64s+,54s,AJo-A2o,K9o+,Q9o+,J9o+,T9o"
                .parse()
                .unwrap();
        let flop = flop_from_str("Td9d6h").unwrap();
        let turn = card_from_str("Qc").unwrap();
        let pool = ThreadPoolBuilder::new().build().unwrap();
        let start = std::time::Instant::now();
        let result = solve_street_report(
            [oop, ip],
            &pool,
            &flop,
            turn,
            60,
            200,
            "50%",
            "3x",
            0.5,
            300,
            false,
        );
        let json = serialize(&result);
        println!(
            "one turn: {:.2?}, iterations {}, exploitability {}, error {}",
            start.elapsed(),
            json["iterations"],
            json["exploitability"],
            json["error"]
        );
        println!("OOP first action: {}", json["nodes"][0]);
        println!("IP vs bet: {}", json["nodes"][2]);
    }

    #[test]
    fn turn_on_flop_is_an_error() {
        let oop: Range = "AA".parse().unwrap();
        let ip: Range = "KK".parse().unwrap();
        let flop = flop_from_str("Td9d6h").unwrap();
        let pool = ThreadPoolBuilder::new().num_threads(1).build().unwrap();
        let result = solve_street_report(
            [oop, ip],
            &pool,
            &flop,
            flop[0],
            100,
            200,
            "50%",
            "3x",
            1.0,
            10,
            false,
        );
        assert!(serialize(&result)["error"].is_string());
    }
}
