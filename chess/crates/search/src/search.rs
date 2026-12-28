//! Iterative deepening alpha-beta with quiescence search and a transposition
//! table. Moves are ordered by table move, then captures (most valuable victim,
//! least valuable attacker), then queen promotions, then the rest.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use crate::clock::Instant;

use brasswing_core::{Move, MoveList, PieceType, Position};

use crate::eval::evaluate;
use crate::tt::{Bound, Table};

pub const MATE: i32 = 32_000;
/// Scores beyond this mean a forced mate.
pub const MATE_BOUND: i32 = MATE - 1_000;
const INFINITY: i32 = MATE + 1;
pub const MAX_PLY: usize = 128;

#[derive(Clone, Copy, Default, Debug)]
pub struct Limits {
    pub depth: Option<u32>,
    pub nodes: Option<u64>,
    pub soft_time: Option<Duration>,
    pub hard_time: Option<Duration>,
    /// Amplitude in centipawns of per-position evaluation error, used to weaken
    /// play. Zero for full strength.
    pub noise: i32,
    pub seed: u64,
}

/// Progress after each completed depth.
#[derive(Clone, Debug)]
pub struct Info {
    pub depth: u32,
    pub seldepth: u32,
    /// Side to move's point of view.
    pub score: i32,
    pub nodes: u64,
    pub time: Duration,
    pub hashfull: usize,
    pub pv: Vec<Move>,
}

impl Info {
    /// Moves until mate (negative if we are being mated), if the score is a mate.
    pub fn mate_in(&self) -> Option<i32> {
        mate_in(self.score)
    }
}

pub fn mate_in(score: i32) -> Option<i32> {
    if score >= MATE_BOUND {
        Some((MATE - score + 1) / 2)
    } else if score <= -MATE_BOUND {
        Some(-(MATE + score) / 2)
    } else {
        None
    }
}

pub struct Searcher {
    table: Table,
    stop: Arc<AtomicBool>,
    limits: Limits,
    start: Instant,
    nodes: u64,
    seldepth: usize,
    aborted: bool,
    /// Triangular principal variation table.
    pv: Box<[[Move; MAX_PLY]; MAX_PLY]>,
    pv_len: [usize; MAX_PLY],
}

impl Searcher {
    pub fn new(hash_mb: usize, stop: Arc<AtomicBool>) -> Searcher {
        Searcher {
            table: Table::new(hash_mb),
            stop,
            limits: Limits::default(),
            start: Instant::now(),
            nodes: 0,
            seldepth: 0,
            aborted: false,
            pv: Box::new([[Move::NONE; MAX_PLY]; MAX_PLY]),
            pv_len: [0; MAX_PLY],
        }
    }

    pub fn resize_hash(&mut self, megabytes: usize) {
        self.table = Table::new(megabytes);
    }

    /// Forget everything learned, for a new game.
    pub fn clear(&mut self) {
        self.table.clear();
    }

    /// Search `root` and return the best move found, or `None` if there is no
    /// legal move. The result is always a member of the legal move list.
    ///
    /// The stop flag is not reset here: the caller clears it before starting, so
    /// that a stop request arriving early is not lost.
    pub fn search(
        &mut self,
        root: &Position,
        limits: Limits,
        mut report: impl FnMut(&Info),
    ) -> Option<Info> {
        self.limits = limits;
        self.start = Instant::now();
        self.nodes = 0;
        self.aborted = false;
        self.table.new_search();

        let mut pos = root.clone();
        let mut moves = pos.legal_moves();
        if moves.is_empty() {
            return None;
        }
        self.order(&pos, &mut moves, Move::NONE);
        // Fallback in case the limits expire before depth 1 finishes.
        let mut best = Info {
            depth: 0,
            seldepth: 0,
            score: 0,
            nodes: 0,
            time: Duration::ZERO,
            hashfull: 0,
            pv: vec![moves[0]],
        };

        let max_depth = limits
            .depth
            .unwrap_or(u32::MAX)
            .clamp(1, MAX_PLY as u32 - 1);
        for depth in 1..=max_depth {
            self.seldepth = 0;
            let score = self.negamax(&mut pos, depth as i32, 0, -INFINITY, INFINITY);
            // A partly searched iteration is used only if nothing else exists.
            if self.aborted && (best.depth > 0 || self.pv_len[0] == 0) {
                break;
            }
            best = Info {
                depth,
                seldepth: self.seldepth as u32,
                score: if self.aborted { 0 } else { score },
                nodes: self.nodes,
                time: self.start.elapsed(),
                hashfull: self.table.hashfull(),
                pv: self.pv[0][..self.pv_len[0]].to_vec(),
            };
            if self.aborted {
                break;
            }
            report(&best);

            if let Some(soft) = self.limits.soft_time {
                // The next iteration usually costs more than all so far.
                let forced = moves.len() == 1;
                let mate_proven =
                    score.abs() >= MATE_BOUND && depth as i32 > MATE - score.abs() + 2;
                if forced || mate_proven || self.start.elapsed() > soft * 6 / 10 {
                    break;
                }
            }
        }
        best.nodes = self.nodes;
        best.time = self.start.elapsed();
        Some(best)
    }

    fn check_limits(&mut self) {
        if self.limits.nodes.is_some_and(|n| self.nodes >= n) {
            self.aborted = true;
        }
        if self.nodes & 1023 == 0
            && (self.stop.load(Ordering::Relaxed)
                || self
                    .limits
                    .hard_time
                    .is_some_and(|t| self.start.elapsed() >= t))
        {
            self.aborted = true;
        }
    }

    fn static_eval(&self, pos: &Position) -> i32 {
        let mut score = evaluate(pos);
        if self.limits.noise > 0 {
            // A fixed error per position and game, so the search stays consistent.
            let mixed = (pos.hash() ^ self.limits.seed).wrapping_mul(0x9E37_79B9_7F4A_7C15);
            let span = 2 * self.limits.noise as u64 + 1;
            score += ((mixed >> 32) % span) as i32 - self.limits.noise;
        }
        score
    }

    /// Draws that end the game regardless of what is on the board later. A single
    /// repetition is scored as a draw: if it was good to repeat once, it can be
    /// repeated again.
    fn is_draw(pos: &Position) -> bool {
        if pos.is_insufficient_material() || pos.repetitions() > 0 {
            return true;
        }
        // Mate delivered on the hundredth half-move still counts.
        pos.halfmove_clock() >= 100 && (!pos.in_check() || !pos.legal_moves().is_empty())
    }

    fn negamax(
        &mut self,
        pos: &mut Position,
        depth: i32,
        ply: usize,
        mut alpha: i32,
        beta: i32,
    ) -> i32 {
        self.pv_len[ply] = 0;
        if ply > 0 && Searcher::is_draw(pos) {
            return 0;
        }
        if depth <= 0 {
            return self.quiescence(pos, ply, alpha, beta);
        }
        if ply >= MAX_PLY - 1 {
            return self.static_eval(pos);
        }
        self.nodes += 1;
        self.seldepth = self.seldepth.max(ply);
        self.check_limits();
        if self.aborted {
            return 0;
        }

        let key = pos.hash();
        let mut table_move = Move::NONE;
        if let Some(e) = self.table.probe(key) {
            table_move = e.mv;
            // Near the 50-move limit a stored score may no longer apply.
            if ply > 0 && i32::from(e.depth) >= depth && pos.halfmove_clock() < 90 {
                let score = score_from_table(i32::from(e.score), ply);
                // An exact score inside the window is searched again so that the
                // principal variation stays complete.
                let cutoff = match e.bound {
                    Bound::Lower => score >= beta,
                    Bound::Upper => score <= alpha,
                    Bound::Exact => score >= beta || score <= alpha,
                    Bound::None => false,
                };
                if cutoff {
                    return score;
                }
            }
        }

        let mut moves = pos.legal_moves();
        if moves.is_empty() {
            return if pos.in_check() {
                -MATE + ply as i32
            } else {
                0
            };
        }
        let mut scores = self.order(pos, &mut moves, table_move);

        let original_alpha = alpha;
        let mut best = -INFINITY;
        let mut best_move = Move::NONE;
        for i in 0..moves.len() {
            let mv = pick(&mut moves, &mut scores, i);
            pos.make(mv);
            let score = -self.negamax(pos, depth - 1, ply + 1, -beta, -alpha);
            pos.unmake();
            if self.aborted {
                return 0;
            }
            if score > best {
                best = score;
                if score > alpha {
                    alpha = score;
                    best_move = mv;
                    self.update_pv(ply, mv);
                    if score >= beta {
                        break;
                    }
                }
            }
        }

        let bound = if best >= beta {
            Bound::Lower
        } else if best > original_alpha {
            Bound::Exact
        } else {
            Bound::Upper
        };
        self.table.store(
            key,
            best_move,
            score_to_table(best, ply),
            depth.min(255) as u8,
            bound,
        );
        best
    }

    /// Extend the search through captures until the position is quiet, so that
    /// the static evaluation is not applied in the middle of an exchange.
    fn quiescence(&mut self, pos: &mut Position, ply: usize, mut alpha: i32, beta: i32) -> i32 {
        self.pv_len[ply] = 0;
        self.nodes += 1;
        self.seldepth = self.seldepth.max(ply);
        self.check_limits();
        if self.aborted {
            return 0;
        }
        if ply >= MAX_PLY - 1 {
            return self.static_eval(pos);
        }

        let in_check = pos.in_check();
        let mut moves = pos.legal_moves();
        if moves.is_empty() {
            return if in_check { -MATE + ply as i32 } else { 0 };
        }
        // In check there is no option to stand still, so search every evasion.
        let mut best = -INFINITY;
        if !in_check {
            best = self.static_eval(pos);
            if best >= beta {
                return best;
            }
            alpha = alpha.max(best);
        }

        let mut scores = self.order(pos, &mut moves, Move::NONE);
        for i in 0..moves.len() {
            let mv = pick(&mut moves, &mut scores, i);
            if !in_check && !mv.is_capture() && mv.promotion() != Some(PieceType::Queen) {
                continue;
            }
            pos.make(mv);
            let score = if Searcher::is_draw(pos) {
                // The child is not searched, so clear its line here.
                self.pv_len[ply + 1] = 0;
                0
            } else {
                -self.quiescence(pos, ply + 1, -beta, -alpha)
            };
            pos.unmake();
            if self.aborted {
                return 0;
            }
            if score > best {
                best = score;
                if score > alpha {
                    alpha = score;
                    self.update_pv(ply, mv);
                    if score >= beta {
                        break;
                    }
                }
            }
        }
        best
    }

    fn update_pv(&mut self, ply: usize, mv: Move) {
        let child = ply + 1;
        let len = if child < MAX_PLY {
            self.pv_len[child].min(MAX_PLY - 1)
        } else {
            0
        };
        self.pv[ply][0] = mv;
        for i in 0..len {
            self.pv[ply][i + 1] = self.pv[child][i];
        }
        self.pv_len[ply] = len + 1;
    }

    fn order(&self, pos: &Position, moves: &mut MoveList, table_move: Move) -> [i32; 256] {
        let mut scores = [0; 256];
        for (i, &mv) in moves.iter().enumerate() {
            scores[i] = if mv == table_move {
                1 << 30
            } else if mv.is_capture() {
                // En passant leaves the destination empty: the victim is a pawn.
                let victim = pos.piece_on(mv.to_sq()).map_or(0, |p| p.kind.index());
                let attacker = pos.piece_on(mv.from_sq()).map_or(0, |p| p.kind.index());
                (1 << 20) + 16 * victim as i32 - attacker as i32
            } else if mv.promotion() == Some(PieceType::Queen) {
                1 << 19
            } else {
                0
            };
        }
        scores
    }
}

/// Swap the best remaining move into position `i` and return it. Cheaper than
/// sorting when a cutoff comes early.
fn pick(moves: &mut MoveList, scores: &mut [i32; 256], i: usize) -> Move {
    let mut best = i;
    for j in i + 1..moves.len() {
        if scores[j] > scores[best] {
            best = j;
        }
    }
    moves.swap(i, best);
    scores.swap(i, best);
    moves[i]
}

/// Mate scores are stored relative to the node, not the root.
fn score_to_table(score: i32, ply: usize) -> i16 {
    let adjusted = if score >= MATE_BOUND {
        score + ply as i32
    } else if score <= -MATE_BOUND {
        score - ply as i32
    } else {
        score
    };
    adjusted as i16
}

fn score_from_table(score: i32, ply: usize) -> i32 {
    if score >= MATE_BOUND {
        score - ply as i32
    } else if score <= -MATE_BOUND {
        score + ply as i32
    } else {
        score
    }
}
