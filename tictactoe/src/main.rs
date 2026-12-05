use std::io::{self, Read, Write};

use serde::{Deserialize, Serialize};
use serde_json::Value;

const PAGE_WIDTH: u32 = 1404;
const PAGE_HEIGHT: u32 = 1872;

const BOARD_X0: f32 = 252.0;
const BOARD_Y0: f32 = 420.0;
const CELL_SIZE: f32 = 300.0;
const BOARD_X3: f32 = BOARD_X0 + CELL_SIZE * 3.0; // 1152.0
const BOARD_Y3: f32 = BOARD_Y0 + CELL_SIZE * 3.0; // 1320.0

const NEW_BOX_X: f32 = 1120.0;
const NEW_BOX_Y: f32 = 180.0;
const NEW_BOX_W: f32 = 200.0;
const NEW_BOX_H: f32 = 84.0;
const NEW_HIT_PAD: f32 = 12.0;

const O_RADIUS: f32 = 88.0;
const STRIKE_INSET: f32 = 38.0;

const EMPTY: u8 = 0;
const USER_X: u8 = 1;
const AI_O: u8 = 2;

const WIN_LINES: [[usize; 3]; 8] = [
    [0, 1, 2], // row 0
    [3, 4, 5], // row 1
    [6, 7, 8], // row 2
    [0, 3, 6], // col 0
    [1, 4, 7], // col 1
    [2, 5, 8], // col 2
    [0, 4, 8], // main diagonal
    [2, 4, 6], // anti-diagonal
];

const MOVE_PRIORITY: [usize; 9] = [4, 0, 2, 6, 8, 1, 3, 5, 7];

fn default_protocol_version() -> u32 {
    1
}

fn default_page() -> Page {
    Page {
        width: PAGE_WIDTH,
        height: PAGE_HEIGHT,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Event {
    Open,
    Ink,
    Reset,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Page {
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct InkStroke {
    pub points: Vec<[f32; 2]>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Request {
    #[serde(default = "default_protocol_version")]
    pub v: u32,
    pub event: Event,
    #[serde(default)]
    pub state: Value,
    #[serde(default = "default_page")]
    pub page: Page,
    #[serde(default)]
    pub ink: Vec<InkStroke>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct GameState {
    pub cells: [u8; 9],
    pub game_over: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TextOp {
    pub x: f32,
    pub y: f32,
    pub size: f32,
    pub value: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DrawOp {
    Line([f32; 4]),
    Circle([f32; 3]),
    Rect([f32; 4]),
    Text(TextOp),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Response {
    pub state: GameState,
    pub clear: bool,
    pub draw: Vec<DrawOp>,
    pub status: String,
}

fn board_draw_ops() -> Vec<DrawOp> {
    let vx1 = BOARD_X0 + CELL_SIZE;
    let vx2 = BOARD_X0 + CELL_SIZE * 2.0;
    let hy1 = BOARD_Y0 + CELL_SIZE;
    let hy2 = BOARD_Y0 + CELL_SIZE * 2.0;

    vec![
        DrawOp::Text(TextOp {
            x: BOARD_X0,
            y: 204.0,
            size: 40.0,
            value: "TIC-TAC-TOE".to_string(),
        }),
        DrawOp::Rect([NEW_BOX_X, NEW_BOX_Y, NEW_BOX_W, NEW_BOX_H]),
        DrawOp::Text(TextOp {
            x: NEW_BOX_X + 60.0,
            y: NEW_BOX_Y + 24.0,
            size: 36.0,
            value: "NEW".to_string(),
        }),
        DrawOp::Line([vx1, BOARD_Y0, vx1, BOARD_Y3]),
        DrawOp::Line([vx2, BOARD_Y0, vx2, BOARD_Y3]),
        DrawOp::Line([BOARD_X0, hy1, BOARD_X3, hy1]),
        DrawOp::Line([BOARD_X0, hy2, BOARD_X3, hy2]),
    ]
}

fn ink_bbox_center(ink: &[InkStroke]) -> Option<(f32, f32)> {
    let mut min_x = f32::INFINITY;
    let mut min_y = f32::INFINITY;
    let mut max_x = f32::NEG_INFINITY;
    let mut max_y = f32::NEG_INFINITY;
    let mut found = false;

    for stroke in ink {
        for &[x, y] in &stroke.points {
            if x.is_finite() && y.is_finite() {
                min_x = min_x.min(x);
                min_y = min_y.min(y);
                max_x = max_x.max(x);
                max_y = max_y.max(y);
                found = true;
            }
        }
    }

    if found {
        Some((0.5 * (min_x + max_x), 0.5 * (min_y + max_y)))
    } else {
        None
    }
}

fn in_new_box(cx: f32, cy: f32) -> bool {
    (NEW_BOX_X - NEW_HIT_PAD..=NEW_BOX_X + NEW_BOX_W + NEW_HIT_PAD).contains(&cx)
        && (NEW_BOX_Y - NEW_HIT_PAD..=NEW_BOX_Y + NEW_BOX_H + NEW_HIT_PAD).contains(&cy)
}

fn cell_at(cx: f32, cy: f32) -> Option<(usize, usize)> {
    if !(BOARD_X0..BOARD_X3).contains(&cx) || !(BOARD_Y0..BOARD_Y3).contains(&cy) {
        return None;
    }
    let col = ((cx - BOARD_X0) / CELL_SIZE).floor().clamp(0.0, 2.0) as usize;
    let row = ((cy - BOARD_Y0) / CELL_SIZE).floor().clamp(0.0, 2.0) as usize;
    Some((row, col))
}

fn cell_center(row: usize, col: usize) -> (f32, f32) {
    (
        BOARD_X0 + (col as f32 + 0.5) * CELL_SIZE,
        BOARD_Y0 + (row as f32 + 0.5) * CELL_SIZE,
    )
}

fn winning_line_index(cells: &[u8; 9], player: u8) -> Option<usize> {
    WIN_LINES
        .iter()
        .position(|&[a, b, c]| cells[a] == player && cells[b] == player && cells[c] == player)
}

fn strike_through_op(win_idx: usize) -> DrawOp {
    let line = match win_idx {
        0..=2 => {
            let cy = BOARD_Y0 + (win_idx as f32 + 0.5) * CELL_SIZE;
            [BOARD_X0 + STRIKE_INSET, cy, BOARD_X3 - STRIKE_INSET, cy]
        }
        3..=5 => {
            let col = win_idx - 3;
            let cx = BOARD_X0 + (col as f32 + 0.5) * CELL_SIZE;
            [cx, BOARD_Y0 + STRIKE_INSET, cx, BOARD_Y3 - STRIKE_INSET]
        }
        6 => [
            BOARD_X0 + STRIKE_INSET,
            BOARD_Y0 + STRIKE_INSET,
            BOARD_X3 - STRIKE_INSET,
            BOARD_Y3 - STRIKE_INSET,
        ],
        _ => [
            BOARD_X3 - STRIKE_INSET,
            BOARD_Y0 + STRIKE_INSET,
            BOARD_X0 + STRIKE_INSET,
            BOARD_Y3 - STRIKE_INSET,
        ],
    };
    DrawOp::Line(line)
}

fn is_board_full(cells: &[u8; 9]) -> bool {
    cells.iter().all(|&c| c != EMPTY)
}

fn minimax(cells: &mut [u8; 9], depth: i32, is_ai_turn: bool) -> i32 {
    if winning_line_index(cells, AI_O).is_some() {
        return 10 - depth;
    }
    if winning_line_index(cells, USER_X).is_some() {
        return depth - 10;
    }
    if is_board_full(cells) {
        return 0;
    }

    if is_ai_turn {
        let mut best = i32::MIN;
        for &idx in &MOVE_PRIORITY {
            if cells[idx] == EMPTY {
                cells[idx] = AI_O;
                let score = minimax(cells, depth + 1, false);
                cells[idx] = EMPTY;
                best = best.max(score);
            }
        }
        best
    } else {
        let mut best = i32::MAX;
        for &idx in &MOVE_PRIORITY {
            if cells[idx] == EMPTY {
                cells[idx] = USER_X;
                let score = minimax(cells, depth + 1, true);
                cells[idx] = EMPTY;
                best = best.min(score);
            }
        }
        best
    }
}

fn best_ai_move(cells: &[u8; 9]) -> Option<usize> {
    let mut scratch = *cells;
    let mut best_idx = None;
    let mut best_score = i32::MIN;

    for &idx in &MOVE_PRIORITY {
        if scratch[idx] == EMPTY {
            scratch[idx] = AI_O;
            let score = minimax(&mut scratch, 0, false);
            scratch[idx] = EMPTY;
            if score > best_score {
                best_score = score;
                best_idx = Some(idx);
            }
        }
    }
    best_idx
}

pub fn handle_request(req: Request) -> Response {
    match req.event {
        Event::Open | Event::Reset => Response {
            state: GameState::default(),
            clear: true,
            draw: board_draw_ops(),
            status: "Your move (X)".to_string(),
        },
        Event::Ink => {
            let mut state: GameState = serde_json::from_value(req.state).unwrap_or_default();

            let Some((cx, cy)) = ink_bbox_center(&req.ink) else {
                let status = if state.game_over {
                    "Game over — scribble in NEW to play again"
                } else {
                    "Tap or draw in an empty cell"
                };
                return Response {
                    state,
                    clear: false,
                    draw: Vec::new(),
                    status: status.to_string(),
                };
            };

            if in_new_box(cx, cy) {
                return Response {
                    state: GameState::default(),
                    clear: true,
                    draw: board_draw_ops(),
                    status: "New game — your move (X)".to_string(),
                };
            }

            if state.game_over {
                return Response {
                    state,
                    clear: false,
                    draw: Vec::new(),
                    status: "Game over — scribble in NEW to play again".to_string(),
                };
            }

            let Some((row, col)) = cell_at(cx, cy) else {
                return Response {
                    state,
                    clear: false,
                    draw: Vec::new(),
                    status: "Tap or draw in an empty cell".to_string(),
                };
            };

            let user_idx = row * 3 + col;
            if state.cells[user_idx] != EMPTY {
                return Response {
                    state,
                    clear: false,
                    draw: Vec::new(),
                    status: "Tap or draw in an empty cell".to_string(),
                };
            }

            state.cells[user_idx] = USER_X;

            if let Some(win_idx) = winning_line_index(&state.cells, USER_X) {
                state.game_over = true;
                return Response {
                    state,
                    clear: false,
                    draw: vec![strike_through_op(win_idx)],
                    status: "You win! Scribble NEW to play again".to_string(),
                };
            }

            if is_board_full(&state.cells) {
                state.game_over = true;
                return Response {
                    state,
                    clear: false,
                    draw: Vec::new(),
                    status: "Draw! Scribble NEW to play again".to_string(),
                };
            }

            let Some(ai_idx) = best_ai_move(&state.cells) else {
                state.game_over = true;
                return Response {
                    state,
                    clear: false,
                    draw: Vec::new(),
                    status: "Draw! Scribble NEW to play again".to_string(),
                };
            };

            state.cells[ai_idx] = AI_O;
            let (ai_cx, ai_cy) = cell_center(ai_idx / 3, ai_idx % 3);
            let mut draw = vec![DrawOp::Circle([ai_cx, ai_cy, O_RADIUS])];

            if let Some(win_idx) = winning_line_index(&state.cells, AI_O) {
                state.game_over = true;
                draw.push(strike_through_op(win_idx));
                return Response {
                    state,
                    clear: false,
                    draw,
                    status: "AI wins! Scribble NEW to play again".to_string(),
                };
            }

            if is_board_full(&state.cells) {
                state.game_over = true;
                return Response {
                    state,
                    clear: false,
                    draw,
                    status: "Draw! Scribble NEW to play again".to_string(),
                };
            }

            Response {
                state,
                clear: false,
                draw,
                status: "Your move (X)".to_string(),
            }
        }
    }
}

pub fn process_json(input: &str) -> Result<String, serde_json::Error> {
    let req: Request = serde_json::from_str(input)?;
    let resp = handle_request(req);
    serde_json::to_string(&resp)
}

fn main() {
    let mut input = String::new();
    if let Err(err) = io::stdin().read_to_string(&mut input) {
        eprintln!("failed to read stdin: {err}");
        std::process::exit(1);
    }
    match process_json(&input) {
        Ok(out) => {
            let mut stdout = io::stdout().lock();
            if let Err(err) = writeln!(stdout, "{out}") {
                eprintln!("failed to write stdout: {err}");
                std::process::exit(1);
            }
        }
        Err(err) => {
            eprintln!("invalid protocol v1 request: {err}");
            std::process::exit(1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tap_request(state: &GameState, x: f32, y: f32) -> Request {
        Request {
            v: 1,
            event: Event::Ink,
            state: serde_json::to_value(state).unwrap(),
            page: default_page(),
            ink: vec![InkStroke {
                points: vec![[x - 8.0, y - 8.0], [x + 8.0, y + 8.0]],
            }],
        }
    }

    #[test]
    fn exhaustive_simulation_proves_minimax_never_loses() {
        fn explore_all_user_moves(
            state: GameState,
            games_finished: &mut usize,
            ai_wins: &mut usize,
            draws: &mut usize,
        ) {
            if state.game_over {
                assert!(
                    winning_line_index(&state.cells, USER_X).is_none(),
                    "minimax lost on board: {:?}",
                    state.cells
                );
                *games_finished += 1;
                if winning_line_index(&state.cells, AI_O).is_some() {
                    *ai_wins += 1;
                } else {
                    *draws += 1;
                }
                return;
            }

            for idx in 0..9 {
                if state.cells[idx] == EMPTY {
                    let (cx, cy) = cell_center(idx / 3, idx % 3);
                    let resp = handle_request(tap_request(&state, cx, cy));
                    explore_all_user_moves(resp.state, games_finished, ai_wins, draws);
                }
            }
        }

        let initial = handle_request(Request {
            v: 1,
            event: Event::Open,
            state: Value::Null,
            page: default_page(),
            ink: Vec::new(),
        });
        assert_eq!(initial.state, GameState::default());

        let mut games_finished = 0usize;
        let mut ai_wins = 0usize;
        let mut draws = 0usize;
        explore_all_user_moves(initial.state, &mut games_finished, &mut ai_wins, &mut draws);

        // Every reachable terminal game must end in an AI win or draw — zero user wins!
        assert!(
            games_finished >= 500,
            "unexpectedly small search tree: {games_finished}"
        );
        assert!(ai_wins > 0);
        assert!(draws > 0);
        assert_eq!(ai_wins + draws, games_finished);
    }

    #[test]
    fn minimax_takes_immediate_win_over_slower_win() {
        // AI has O at 0 and 1 (can win immediately at 2). User has X at 3, 6? Wait: if User had 3 & 7
        // and just played 8: cells = [O, O, _, X, _, _, _, X, X] -> AI wins immediately at 2!
        let pre_state = GameState {
            cells: [
                AI_O, AI_O, EMPTY, USER_X, EMPTY, EMPTY, EMPTY, USER_X, EMPTY,
            ],
            game_over: false,
        };
        let (ux, uy) = cell_center(2, 2); // User plays idx 8
        let resp = handle_request(tap_request(&pre_state, ux, uy));
        assert!(resp.state.game_over);
        assert_eq!(resp.state.cells[2], AI_O);
        assert_eq!(resp.status, "AI wins! Scribble NEW to play again");
        assert_eq!(
            resp.draw,
            vec![
                DrawOp::Circle([1002.0, 570.0, O_RADIUS]),
                strike_through_op(0),
            ]
        );
    }

    #[test]
    fn cell_mapping_occupied_rejection_and_new_box_scribble_reset() {
        assert_eq!(cell_at(252.0, 420.0), Some((0, 0)));
        assert_eq!(cell_at(702.0, 870.0), Some((1, 1)));
        assert_eq!(cell_at(1151.5, 1319.5), Some((2, 2)));
        assert_eq!(cell_at(251.9, 500.0), None);
        assert_eq!(cell_at(1152.0, 500.0), None);
        assert_eq!(cell_at(700.0, 419.9), None);
        assert_eq!(cell_at(700.0, 1320.0), None);

        // Multi-stroke freehand mark inside top-left cell (0,0) counts as X
        let open_resp = handle_request(Request {
            v: 1,
            event: Event::Open,
            state: Value::Null,
            page: default_page(),
            ink: Vec::new(),
        });
        let move1 = handle_request(Request {
            v: 1,
            event: Event::Ink,
            state: serde_json::to_value(open_resp.state).unwrap(),
            page: default_page(),
            ink: vec![
                InkStroke {
                    points: vec![[360.0, 530.0], [440.0, 610.0]],
                },
                InkStroke {
                    points: vec![[440.0, 530.0], [360.0, 610.0]],
                },
            ],
        });
        assert_eq!(move1.state.cells[0], USER_X);
        assert_eq!(move1.state.cells[4], AI_O);
        assert!(!move1.clear);
        assert_eq!(move1.status, "Your move (X)");

        // Drawing in already-occupied cell (0,0) or outside board is ignored without clearing
        let occupied = handle_request(tap_request(&move1.state, 402.0, 570.0));
        assert_eq!(occupied.state, move1.state);
        assert!(occupied.draw.is_empty());
        assert_eq!(occupied.status, "Tap or draw in an empty cell");

        let outside = handle_request(tap_request(&move1.state, 100.0, 100.0));
        assert_eq!(outside.state, move1.state);
        assert!(outside.draw.is_empty());
        assert_eq!(outside.status, "Tap or draw in an empty cell");

        // Scribbling inside the NEW box resets the board with clear=true
        let scribble_new = handle_request(tap_request(&move1.state, 1220.0, 222.0));
        assert_eq!(scribble_new.state, GameState::default());
        assert!(scribble_new.clear);
        assert_eq!(scribble_new.draw.len(), 7);
        assert_eq!(scribble_new.status, "New game — your move (X)");
    }

    #[test]
    fn golden_protocol_v1_json_roundtrips() {
        // 1. Open
        let open_in =
            r#"{"v":1,"event":"open","state":null,"page":{"width":1404,"height":1872},"ink":[]}"#;
        let open_out = process_json(open_in).unwrap();
        let open_val: Value = serde_json::from_str(&open_out).unwrap();
        assert_eq!(open_val["clear"], Value::Bool(true));
        assert_eq!(open_val["status"], Value::String("Your move (X)".into()));
        assert_eq!(
            open_val["state"],
            serde_json::json!({ "cells": [0, 0, 0, 0, 0, 0, 0, 0, 0], "game_over": false })
        );
        assert_eq!(open_val["draw"].as_array().unwrap().len(), 7);

        // 2. User plays top-left (402, 570) -> AI plays optimal center (702, 870) circle
        let ink_in = r#"{
            "v": 1,
            "event": "ink",
            "state": {"cells": [0,0,0,0,0,0,0,0,0], "game_over": false},
            "page": {"width": 1404, "height": 1872},
            "ink": [{"points": [[390.0, 560.0], [414.0, 580.0]]}]
        }"#;
        let ink_out = process_json(ink_in).unwrap();
        let ink_val: Value = serde_json::from_str(&ink_out).unwrap();
        assert_eq!(
            ink_val,
            serde_json::json!({
                "state": {
                    "cells": [1, 0, 0, 0, 2, 0, 0, 0, 0],
                    "game_over": false
                },
                "clear": false,
                "draw": [
                    { "circle": [702.0, 870.0, 88.0] }
                ],
                "status": "Your move (X)"
            })
        );

        // 3. User win strike-through golden check (from artificial pre-winning state)
        let win_in = r#"{
            "v": 1,
            "event": "ink",
            "state": {"cells": [1,1,0,2,2,0,0,0,0], "game_over": false},
            "page": {"width": 1404, "height": 1872},
            "ink": [{"points": [[1002.0, 570.0]]}]
        }"#;
        let win_out = process_json(win_in).unwrap();
        let win_val: Value = serde_json::from_str(&win_out).unwrap();
        assert_eq!(
            win_val,
            serde_json::json!({
                "state": {
                    "cells": [1, 1, 1, 2, 2, 0, 0, 0, 0],
                    "game_over": true
                },
                "clear": false,
                "draw": [
                    { "line": [290.0, 570.0, 1114.0, 570.0] }
                ],
                "status": "You win! Scribble NEW to play again"
            })
        );

        // 4. Reset golden check
        let reset_in =
            r#"{"v":1,"event":"reset","state":null,"page":{"width":1404,"height":1872},"ink":[]}"#;
        let reset_out = process_json(reset_in).unwrap();
        let reset_val: Value = serde_json::from_str(&reset_out).unwrap();
        assert_eq!(reset_val["clear"], Value::Bool(true));
        assert_eq!(reset_val["status"], Value::String("Your move (X)".into()));
        assert_eq!(
            reset_val["state"],
            serde_json::json!({ "cells": [0, 0, 0, 0, 0, 0, 0, 0, 0], "game_over": false })
        );
    }
}
