//! The game position: bitboards, FEN, make/unmake and repetition history.

use crate::attacks;
use crate::bitboard::{Bitboard, RANK_1, RANK_8, bit, lsb, squares};
use crate::moves::Move;
use crate::types::*;
use crate::zobrist;

pub const START_FEN: &str = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";

pub const WHITE_KINGSIDE: u8 = 1;
pub const WHITE_QUEENSIDE: u8 = 2;
pub const BLACK_KINGSIDE: u8 = 4;
pub const BLACK_QUEENSIDE: u8 = 8;

/// (right, king home, rook home, FEN letter)
const CASTLES: [(u8, Square, Square, char); 4] = [
    (WHITE_KINGSIDE, E1, H1, 'K'),
    (WHITE_QUEENSIDE, E1, A1, 'Q'),
    (BLACK_KINGSIDE, E8, H8, 'k'),
    (BLACK_QUEENSIDE, E8, A8, 'q'),
];

/// Rights that survive a move touching each square.
const CASTLE_KEEP: [u8; 64] = {
    let mut keep = [15u8; 64];
    keep[E1 as usize] = 15 & !(WHITE_KINGSIDE | WHITE_QUEENSIDE);
    keep[H1 as usize] = 15 & !WHITE_KINGSIDE;
    keep[A1 as usize] = 15 & !WHITE_QUEENSIDE;
    keep[E8 as usize] = 15 & !(BLACK_KINGSIDE | BLACK_QUEENSIDE);
    keep[H8 as usize] = 15 & !BLACK_KINGSIDE;
    keep[A8 as usize] = 15 & !BLACK_QUEENSIDE;
    keep
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FenError(pub String);

impl std::fmt::Display for FenError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "invalid FEN: {}", self.0)
    }
}

impl std::error::Error for FenError {}

fn fen_error<T>(msg: impl Into<String>) -> Result<T, FenError> {
    Err(FenError(msg.into()))
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Undo {
    mv: Move,
    captured: Option<PieceType>,
    castling: u8,
    ep: Option<Square>,
    halfmove: u32,
    hash: u64,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Position {
    kinds: [Bitboard; 6],
    colors: [Bitboard; 2],
    board: [Option<Piece>; 64],
    side: Color,
    castling: u8,
    /// Set only when the side to move has a *legal* en passant capture, so that
    /// repetition detection compares positions the way FIDE rules define them.
    ep: Option<Square>,
    halfmove: u32,
    fullmove: u32,
    hash: u64,
    history: Vec<Undo>,
}

impl Position {
    pub fn startpos() -> Position {
        Position::from_fen(START_FEN).expect("start position is valid")
    }

    fn empty() -> Position {
        Position {
            kinds: [0; 6],
            colors: [0; 2],
            board: [None; 64],
            side: Color::White,
            castling: 0,
            ep: None,
            halfmove: 0,
            fullmove: 1,
            hash: 0,
            history: Vec::new(),
        }
    }

    /// Parse a FEN string, rejecting positions that could not arise in a game
    /// in ways that would break the engine's invariants. The two move counters
    /// may be omitted.
    pub fn from_fen(fen: &str) -> Result<Position, FenError> {
        let fields: Vec<&str> = fen.split_whitespace().collect();
        if !(4..=6).contains(&fields.len()) {
            return fen_error("expected 4 to 6 fields");
        }
        let mut pos = Position::empty();

        let ranks: Vec<&str> = fields[0].split('/').collect();
        if ranks.len() != 8 {
            return fen_error("expected 8 ranks");
        }
        for (i, row) in ranks.iter().enumerate() {
            let rank = 7 - i as u8;
            let mut file = 0u8;
            for c in row.chars() {
                if let Some(n) = c.to_digit(10) {
                    if !(1..=8).contains(&n) {
                        return fen_error("bad empty-square count");
                    }
                    file += n as u8;
                } else {
                    let Some(kind) = PieceType::from_char(c) else {
                        return fen_error(format!("unknown piece '{c}'"));
                    };
                    if file >= 8 {
                        return fen_error("rank too long");
                    }
                    let color = if c.is_ascii_uppercase() {
                        Color::White
                    } else {
                        Color::Black
                    };
                    pos.put(make_square(file, rank), Piece::new(color, kind));
                    file += 1;
                }
                if file > 8 {
                    return fen_error("rank too long");
                }
            }
            if file != 8 {
                return fen_error("rank too short");
            }
        }

        pos.side = match fields[1] {
            "w" => Color::White,
            "b" => Color::Black,
            _ => return fen_error("side to move must be 'w' or 'b'"),
        };

        pos.validate_material()?;

        if fields[2] != "-" {
            for c in fields[2].chars() {
                let Some(&(right, king, rook, _)) = CASTLES.iter().find(|x| x.3 == c) else {
                    return fen_error("bad castling field");
                };
                if pos.castling & right != 0 {
                    return fen_error("repeated castling right");
                }
                let color = if c.is_ascii_uppercase() {
                    Color::White
                } else {
                    Color::Black
                };
                if pos.piece_on(king) != Some(Piece::new(color, PieceType::King))
                    || pos.piece_on(rook) != Some(Piece::new(color, PieceType::Rook))
                {
                    return fen_error("castling right without king and rook at home");
                }
                pos.castling |= right;
            }
        }

        // The side that just moved must not have left its king attacked.
        let them = pos.side.flip();
        if pos.attackers(pos.king_square(them), pos.occupied(), pos.side) != 0 {
            return fen_error("side not to move is in check");
        }

        if fields[3] != "-" {
            let Some(ep) = parse_square(fields[3]) else {
                return fen_error("bad en passant square");
            };
            let (ep_rank, forward): (u8, i8) = match pos.side {
                Color::White => (5, -8),
                Color::Black => (2, 8),
            };
            let pawn_sq = (ep as i8 + forward) as Square;
            let origin_sq = (ep as i8 - forward) as Square;
            if rank_of(ep) != ep_rank
                || pos.piece_on(pawn_sq) != Some(Piece::new(them, PieceType::Pawn))
                || pos.piece_on(ep).is_some()
                || pos.piece_on(origin_sq).is_some()
            {
                return fen_error("en passant square does not follow a double push");
            }
            if pos.has_legal_en_passant(ep) {
                pos.ep = Some(ep);
            }
        }

        if let Some(s) = fields.get(4) {
            pos.halfmove = s
                .parse()
                .ok()
                .filter(|&n| n <= 10_000)
                .ok_or_else(|| FenError("bad halfmove clock".into()))?;
        }
        if let Some(s) = fields.get(5) {
            let n: u32 = s
                .parse()
                .ok()
                .filter(|&n| n <= 100_000)
                .ok_or_else(|| FenError("bad fullmove number".into()))?;
            pos.fullmove = n.max(1);
        }

        pos.hash = pos.compute_hash();
        Ok(pos)
    }

    /// One king each, no pawns on the end ranks, and no more pieces than
    /// promotion could produce.
    fn validate_material(&self) -> Result<(), FenError> {
        if self.kinds[PieceType::Pawn.index()] & (RANK_1 | RANK_8) != 0 {
            return fen_error("pawn on first or last rank");
        }
        for color in [Color::White, Color::Black] {
            let count = |kind| self.pieces(color, kind).count_ones();
            if count(PieceType::King) != 1 {
                return fen_error("each side needs exactly one king");
            }
            let pawns = count(PieceType::Pawn);
            let promoted = count(PieceType::Knight).saturating_sub(2)
                + count(PieceType::Bishop).saturating_sub(2)
                + count(PieceType::Rook).saturating_sub(2)
                + count(PieceType::Queen).saturating_sub(1);
            if pawns + promoted > 8 {
                return fen_error("more pieces than promotion allows");
            }
        }
        Ok(())
    }

    pub fn to_fen(&self) -> String {
        let mut fen = String::new();
        for rank in (0..8).rev() {
            let mut empty = 0;
            for file in 0..8 {
                match self.piece_on(make_square(file, rank)) {
                    None => empty += 1,
                    Some(p) => {
                        if empty > 0 {
                            fen.push_str(&empty.to_string());
                            empty = 0;
                        }
                        fen.push(p.to_char());
                    }
                }
            }
            if empty > 0 {
                fen.push_str(&empty.to_string());
            }
            if rank > 0 {
                fen.push('/');
            }
        }
        fen.push_str(match self.side {
            Color::White => " w ",
            Color::Black => " b ",
        });
        if self.castling == 0 {
            fen.push('-');
        } else {
            for (right, _, _, c) in CASTLES {
                if self.castling & right != 0 {
                    fen.push(c);
                }
            }
        }
        let ep = self.ep.map_or("-".to_string(), square_name);
        format!("{fen} {ep} {} {}", self.halfmove, self.fullmove)
    }

    // ---- accessors ----

    #[inline]
    pub fn side_to_move(&self) -> Color {
        self.side
    }

    #[inline]
    pub fn castling_rights(&self) -> u8 {
        self.castling
    }

    #[inline]
    pub fn en_passant_square(&self) -> Option<Square> {
        self.ep
    }

    #[inline]
    pub fn halfmove_clock(&self) -> u32 {
        self.halfmove
    }

    #[inline]
    pub fn fullmove_number(&self) -> u32 {
        self.fullmove
    }

    #[inline]
    pub fn hash(&self) -> u64 {
        self.hash
    }

    #[inline]
    pub fn piece_on(&self, sq: Square) -> Option<Piece> {
        self.board[sq as usize]
    }

    #[inline]
    pub fn pieces(&self, color: Color, kind: PieceType) -> Bitboard {
        self.kinds[kind.index()] & self.colors[color.index()]
    }

    #[inline]
    pub fn by_kind(&self, kind: PieceType) -> Bitboard {
        self.kinds[kind.index()]
    }

    #[inline]
    pub fn by_color(&self, color: Color) -> Bitboard {
        self.colors[color.index()]
    }

    #[inline]
    pub fn occupied(&self) -> Bitboard {
        self.colors[0] | self.colors[1]
    }

    #[inline]
    pub fn king_square(&self, color: Color) -> Square {
        lsb(self.pieces(color, PieceType::King))
    }

    /// Pieces of colour `by` that attack `sq`, given the occupancy `occ`.
    #[inline]
    pub fn attackers(&self, sq: Square, occ: Bitboard, by: Color) -> Bitboard {
        use PieceType::*;
        let queens = self.kinds[Queen.index()];
        ((attacks::pawn(by.flip(), sq) & self.kinds[Pawn.index()])
            | (attacks::knight(sq) & self.kinds[Knight.index()])
            | (attacks::king(sq) & self.kinds[King.index()])
            | (attacks::rook(sq, occ) & (self.kinds[Rook.index()] | queens))
            | (attacks::bishop(sq, occ) & (self.kinds[Bishop.index()] | queens)))
            & self.colors[by.index()]
    }

    /// Enemy pieces currently giving check.
    #[inline]
    pub fn checkers(&self) -> Bitboard {
        self.attackers(
            self.king_square(self.side),
            self.occupied(),
            self.side.flip(),
        )
    }

    #[inline]
    pub fn in_check(&self) -> bool {
        self.checkers() != 0
    }

    /// Whether the pawn on `from` may legally capture en passant onto `ep`.
    /// Simulating the resulting occupancy covers pins, checks and the case where
    /// removing both pawns from a rank exposes the king.
    pub(crate) fn en_passant_is_legal(&self, from: Square, ep: Square) -> bool {
        let victim = make_square(file_of(ep), rank_of(from));
        let occ = (self.occupied() ^ bit(from) ^ bit(victim)) | bit(ep);
        let king = self.king_square(self.side);
        self.attackers(king, occ, self.side.flip()) & !bit(victim) == 0
    }

    fn has_legal_en_passant(&self, ep: Square) -> bool {
        let candidates =
            attacks::pawn(self.side.flip(), ep) & self.pieces(self.side, PieceType::Pawn);
        squares(candidates).any(|from| self.en_passant_is_legal(from, ep))
    }

    /// Hash computed from scratch; `hash()` must always equal this.
    pub fn compute_hash(&self) -> u64 {
        let mut h = 0;
        for sq in 0..64 {
            if let Some(p) = self.piece_on(sq) {
                h ^= zobrist::piece(p, sq);
            }
        }
        if self.side == Color::Black {
            h ^= zobrist::side();
        }
        h ^= zobrist::castling(self.castling);
        if let Some(ep) = self.ep {
            h ^= zobrist::en_passant(ep);
        }
        h
    }

    // ---- mutation ----

    #[inline]
    fn put(&mut self, sq: Square, piece: Piece) {
        debug_assert!(self.board[sq as usize].is_none());
        self.board[sq as usize] = Some(piece);
        self.kinds[piece.kind.index()] |= bit(sq);
        self.colors[piece.color.index()] |= bit(sq);
    }

    #[inline]
    fn take(&mut self, sq: Square) -> Piece {
        let piece = self.board[sq as usize].take().expect("square is occupied");
        self.kinds[piece.kind.index()] &= !bit(sq);
        self.colors[piece.color.index()] &= !bit(sq);
        piece
    }

    fn castle_rook_squares(king_to: Square) -> (Square, Square) {
        match king_to {
            G1 => (H1, F1),
            C1 => (A1, D1),
            G8 => (H8, F8),
            C8 => (A8, D8),
            _ => unreachable!("not a castling destination"),
        }
    }

    /// Play `mv`, which **must** be legal in this position (that is, come from
    /// the move generator). Use [`Position::parse_move`] for untrusted input.
    pub fn make(&mut self, mv: Move) {
        let us = self.side;
        let (from, to) = (mv.from_sq(), mv.to_sq());
        let mut undo = Undo {
            mv,
            captured: None,
            castling: self.castling,
            ep: self.ep,
            halfmove: self.halfmove,
            hash: self.hash,
        };

        let mut hash = self.hash;
        if let Some(ep) = self.ep.take() {
            hash ^= zobrist::en_passant(ep);
        }

        if mv.is_capture() {
            let victim_sq = if mv.is_en_passant() {
                make_square(file_of(to), rank_of(from))
            } else {
                to
            };
            let victim = self.take(victim_sq);
            debug_assert!(victim.color != us && victim.kind != PieceType::King);
            hash ^= zobrist::piece(victim, victim_sq);
            undo.captured = Some(victim.kind);
        }

        let moving = self.take(from);
        debug_assert!(moving.color == us);
        hash ^= zobrist::piece(moving, from);
        let placed = mv.promotion().map_or(moving, |kind| Piece::new(us, kind));
        self.put(to, placed);
        hash ^= zobrist::piece(placed, to);

        if mv.is_castle() {
            let (rook_from, rook_to) = Position::castle_rook_squares(to);
            let rook = self.take(rook_from);
            self.put(rook_to, rook);
            hash ^= zobrist::piece(rook, rook_from) ^ zobrist::piece(rook, rook_to);
        }

        let castling = self.castling & CASTLE_KEEP[from as usize] & CASTLE_KEEP[to as usize];
        hash ^= zobrist::castling(self.castling) ^ zobrist::castling(castling);
        self.castling = castling;

        if moving.kind == PieceType::Pawn || mv.is_capture() {
            self.halfmove = 0;
        } else {
            self.halfmove += 1;
        }
        if us == Color::Black {
            self.fullmove += 1;
        }
        self.side = us.flip();
        hash ^= zobrist::side();

        if mv.flag() == Move::DOUBLE_PUSH {
            let ep = (from + to) / 2;
            if self.has_legal_en_passant(ep) {
                self.ep = Some(ep);
                hash ^= zobrist::en_passant(ep);
            }
        }

        self.hash = hash;
        self.history.push(undo);
    }

    /// Take back the last move made. Returns it, or `None` at the start of the history.
    pub fn unmake(&mut self) -> Option<Move> {
        let undo = self.history.pop()?;
        let mv = undo.mv;
        let (from, to) = (mv.from_sq(), mv.to_sq());
        let us = self.side.flip();
        self.side = us;

        if mv.is_castle() {
            let (rook_from, rook_to) = Position::castle_rook_squares(to);
            let rook = self.take(rook_to);
            self.put(rook_from, rook);
        }

        let mut moving = self.take(to);
        if mv.promotion().is_some() {
            moving.kind = PieceType::Pawn;
        }
        self.put(from, moving);

        if let Some(kind) = undo.captured {
            let victim_sq = if mv.is_en_passant() {
                make_square(file_of(to), rank_of(from))
            } else {
                to
            };
            self.put(victim_sq, Piece::new(us.flip(), kind));
        }

        if us == Color::Black {
            self.fullmove -= 1;
        }
        self.castling = undo.castling;
        self.ep = undo.ep;
        self.halfmove = undo.halfmove;
        self.hash = undo.hash;
        Some(mv)
    }

    /// Moves played since this position was set up from FEN.
    pub fn moves_played(&self) -> impl Iterator<Item = Move> + '_ {
        self.history.iter().map(|u| u.mv)
    }

    /// How many times the current position has occurred earlier in the game.
    pub fn repetitions(&self) -> usize {
        // A capture or pawn move is irreversible, so nothing before it can match.
        // Only positions with the same side to move (an even distance) can.
        let window = (self.halfmove as usize).min(self.history.len());
        self.history
            .iter()
            .rev()
            .take(window)
            .skip(1)
            .step_by(2)
            .filter(|u| u.hash == self.hash)
            .count()
    }
}
