use bitintr::Blsi;

use crate::{
    bitloop,
    board::{
        basic_movegen::{
            BRAYS_FULL, KINGMOVES, RRAYS, RRAYS_FULL, double_push_mask, guessed_possible_pawn_attacks, pawn_attacks,
            pawn_push_mask, promo_froms,
        },
        bitboard::BitBoard,
        moves::{Move, MoveFlag},
        position::{
            PieceType::{Bishop, King, Knight, Pawn, Queen, Rook},
            PosColor, Position, get_ray_extent_blockers,
        },
    },
};

impl<Col: PosColor> Position<Col> {
    pub fn gen_moves(&mut self, movelist: &mut Vec<Move>) {
        self.refresh_checkmask();
        let rpinmask = self.rect_pinmask();
        let dpinmask = self.diag_pinmask();
        let unpinmask = !(rpinmask | dpinmask);
        let attacked = self.attacked_squares();

        self.gen_knight_moves(movelist, unpinmask, self.checkmask());
        self.gen_diag_slider_moves(movelist, unpinmask, self.checkmask());
        self.gen_rect_slider_moves(movelist, unpinmask, self.checkmask());
        self.gen_pawn_attacks(movelist, unpinmask, self.checkmask());
        self.gen_pawn_pushes(movelist, unpinmask, self.checkmask());
        self.gen_en_passant(movelist, unpinmask, self.checkmask());

        self.gen_diag_slider_moves(movelist, dpinmask, self.checkmask() & dpinmask);
        self.gen_pawn_attacks(movelist, dpinmask, self.checkmask() & dpinmask);
        self.gen_en_passant(movelist, dpinmask, self.checkmask() & dpinmask);

        self.gen_rect_slider_moves(movelist, rpinmask, self.checkmask() & rpinmask);
        self.gen_pawn_pushes(movelist, rpinmask, self.checkmask() & rpinmask);

        self.gen_castles(movelist, attacked);
        self.gen_king_moves(movelist, attacked);
    }

    fn gen_pawn_attacks(&self, movelist: &mut Vec<Move>, piecemask: BitBoard, movemask: BitBoard) {
        let pawns = self.get_bitboard(Pawn)
            & piecemask
            & self.pieces_col::<Col>()
            & guessed_possible_pawn_attacks::<Col::NextColor>(self.pieces_col::<Col::NextColor>());

        bitloop!(pawns {
            let sq = pawns.blsi().trailing_zeros();
            let bbmoves = pawn_attacks::<Col>(BitBoard(1 << sq)) & self.pieces_col::<Col::NextColor>() & movemask;
            let bbpromos = bbmoves & BitBoard(0xFF000000000000FF);
            let bbnonpromos = bbmoves & BitBoard(0x00FFFFFFFFFFFF00);

            bitloop!(bbnonpromos {
                let to = bbnonpromos.trailing_zeros();
                movelist.push(Move::new(sq as u16, to as u16, MoveFlag::Capture));
            });

            bitloop!(bbpromos {
                let to = bbpromos.trailing_zeros();
                movelist.push(Move::new(sq as u16, to as u16, MoveFlag::CapPromoKnight));
                movelist.push(Move::new(sq as u16, to as u16, MoveFlag::CapPromoBishop));
                movelist.push(Move::new(sq as u16, to as u16, MoveFlag::CapPromoRook));
                movelist.push(Move::new(sq as u16, to as u16, MoveFlag::CapPromoQueen));
            });
        });
    }

    fn gen_en_passant(&self, movelist: &mut Vec<Move>, piecemask: BitBoard, movemask: BitBoard) {
        if self.ep_square().0 & movemask.0 == 0 && movemask != pawn_push_mask::<Col>(self.ep_square()) {
            return;
        }

        let pieces = self.get_bitboard_col::<Col>(Pawn) & piecemask & pawn_attacks::<Col::NextColor>(self.ep_square());

        bitloop!(pieces {
            let bbsq = pieces.blsi();
            let sq = pieces.trailing_zeros();

            let tent_bb = self.pieces() ^ BitBoard(bbsq);
            let attacked_sq = (if Col::is_white() { self.ep_square() >> 8 } else { self.ep_square() << 8 }).0.trailing_zeros() as usize;

            if !(get_ray_extent_blockers::<true>(BitBoard(RRAYS[1][attacked_sq]), tent_bb).0 & (self.get_bitboard_col::<Col::NextColor>(Rook) | self.get_bitboard_col::<Col::NextColor>(Queen)).0 != 0 && get_ray_extent_blockers::<false>(BitBoard(RRAYS[3][attacked_sq]), tent_bb).0 & self.get_bitboard_col::<Col>(King).0 != 0)
            && !(get_ray_extent_blockers::<false>(BitBoard(RRAYS[3][attacked_sq]), tent_bb).0 & (self.get_bitboard_col::<Col::NextColor>(Rook) | self.get_bitboard_col::<Col::NextColor>(Queen)).0 != 0 && get_ray_extent_blockers::<true>(BitBoard(RRAYS[1][attacked_sq]), tent_bb).0 & self.get_bitboard_col::<Col>(King).0 != 0) {
                movelist.push(Move::new(sq as u16, self.ep_square().0.trailing_zeros() as u16, MoveFlag::EnPassant));
            }
        });
    }

    fn gen_pawn_pushes(&self, movelist: &mut Vec<Move>, piecemask: BitBoard, movemask: BitBoard) {
        let pawns =
            self.get_bitboard(Pawn) & self.pieces_col::<Col>() & piecemask & !pawn_push_mask::<Col>(self.pieces());

        let regpawns = pawns & !promo_froms::<Col>() & pawn_push_mask::<Col>(movemask);
        bitloop!(regpawns {
            let sq = regpawns.trailing_zeros() as u16;
            movelist.push(Move::new(sq, self.pawn_push_sq::<Col>(sq), MoveFlag::Normal));
        });

        let doubpawns = pawns & self.possible_double_pushes() & double_push_mask::<Col>(movemask);
        bitloop!(doubpawns {
            let sq = doubpawns.trailing_zeros() as u16;
            movelist.push(Move::new(sq, self.double_push_sq::<Col>(sq), MoveFlag::PawnDoublePush));
        });

        let promopawns = pawns & promo_froms::<Col>() & pawn_push_mask::<Col>(movemask);
        bitloop!(promopawns {
            let sq = promopawns.trailing_zeros() as u16;
            movelist.push(Move::new(sq, self.pawn_push_sq::<Col>(sq), MoveFlag::PromoKnight));
            movelist.push(Move::new(sq, self.pawn_push_sq::<Col>(sq), MoveFlag::PromoBishop));
            movelist.push(Move::new(sq, self.pawn_push_sq::<Col>(sq), MoveFlag::PromoRook));
            movelist.push(Move::new(sq, self.pawn_push_sq::<Col>(sq), MoveFlag::PromoQueen));
        });
    }

    fn gen_knight_moves(&self, movelist: &mut Vec<Move>, piecemask: BitBoard, movemask: BitBoard) {
        let pieces = self.get_bitboard(Knight) & self.pieces_col::<Col>() & piecemask;
        bitloop!(pieces {
            let sq = pieces.blsi().trailing_zeros();
            let fmovebb = self.get_sight(sq as usize) & !self.pieces_col::<Col>() & movemask;
            let bbmoves = fmovebb & self.pieces_col::<Col::NextColor>();
            bitloop!(bbmoves {
                movelist.push(Move::new(sq as u16, bbmoves.blsi().trailing_zeros() as u16, MoveFlag::Capture))
            });
            let bbmoves = fmovebb & !self.pieces_col::<Col::NextColor>();
            bitloop!(bbmoves {
                movelist.push(Move::new(sq as u16, bbmoves.blsi().trailing_zeros() as u16, MoveFlag::Normal))
            });
        });
    }

    fn gen_diag_slider_moves(&self, movelist: &mut Vec<Move>, piecemask: BitBoard, movemask: BitBoard) {
        let pieces = (self.get_bitboard(Bishop) | self.get_bitboard(Queen)) & self.pieces_col::<Col>() & piecemask;
        bitloop!(pieces {
            let sq = pieces.blsi().trailing_zeros();
            let fmovebb = self.get_sight(sq as usize) & !self.pieces_col::<Col>() & BitBoard(BRAYS_FULL[sq as usize]) & movemask;
            let bbmoves = fmovebb & self.pieces_col::<Col::NextColor>();
            bitloop!(bbmoves {
                movelist.push(Move::new(sq as u16, bbmoves.blsi().trailing_zeros() as u16, MoveFlag::Capture));
            });
            let bbmoves = fmovebb & !self.pieces_col::<Col::NextColor>();
            bitloop!(bbmoves {
                movelist.push(Move::new(sq as u16, bbmoves.blsi().trailing_zeros() as u16, MoveFlag::Normal));
            });
        });
    }

    fn gen_rect_slider_moves(&self, movelist: &mut Vec<Move>, piecemask: BitBoard, movemask: BitBoard) {
        let pieces = (self.get_bitboard(Rook) | self.get_bitboard(Queen)) & self.pieces_col::<Col>() & piecemask;
        bitloop!(pieces {
            let sq = pieces.blsi().trailing_zeros();
            let fmovebb = self.get_sight(sq as usize) & !self.pieces_col::<Col>() & BitBoard(RRAYS_FULL[sq as usize]) & movemask;
            let bbmoves = fmovebb & self.pieces_col::<Col::NextColor>();
            bitloop!(bbmoves {
                movelist.push(Move::new(sq as u16, bbmoves.blsi().trailing_zeros() as u16, MoveFlag::Capture));
            });
            let bbmoves = fmovebb & !self.pieces_col::<Col::NextColor>();
            bitloop!(bbmoves {
                movelist.push(Move::new(sq as u16, bbmoves.blsi().trailing_zeros() as u16, MoveFlag::Normal));
            });
        });
    }

    fn gen_king_moves(&self, movelist: &mut Vec<Move>, attacked: BitBoard) {
        let sq = (self.get_bitboard(King) & self.pieces_col::<Col>()).0.trailing_zeros();
        let fmovebb = BitBoard(KINGMOVES[sq as usize]) & !attacked & !self.pieces_col::<Col>();
        let bbmoves = fmovebb & self.pieces_col::<Col::NextColor>();
        bitloop!(bbmoves {
            movelist.push(Move::new(sq as u16, bbmoves.trailing_zeros() as u16, MoveFlag::Capture));
        });
        let bbmoves = fmovebb & !self.pieces_col::<Col::NextColor>();
        bitloop!(bbmoves {
            movelist.push(Move::new(sq as u16, bbmoves.trailing_zeros() as u16, MoveFlag::Normal));
        });
    }

    fn gen_castles(&self, movelist: &mut Vec<Move>, attacked: BitBoard) {
        let sq = (self.get_bitboard(King) & self.pieces_col::<Col>()).0.trailing_zeros();

        if Col::is_white() && self.castle_rights()[0] && attacked.0 & 0b111000 == 0 && self.pieces().0 & 0b01110000 == 0
        {
            movelist.push(Move::new(sq as u16, 5, MoveFlag::Castle));
        }

        if Col::is_white() && self.castle_rights()[1] && attacked.0 & 0b1110 == 0 && self.pieces().0 & 0b0110 == 0 {
            movelist.push(Move::new(sq as u16, 1, MoveFlag::Castle));
        }

        if !Col::is_white()
            && self.castle_rights()[2]
            && attacked.0 & 0x3800000000000000 == 0
            && self.pieces().0 & 0x7000000000000000 == 0
        {
            movelist.push(Move::new(sq as u16, 61, MoveFlag::Castle));
        }

        if !Col::is_white()
            && self.castle_rights()[3]
            && attacked.0 & 0x0E00000000000000 == 0
            && self.pieces().0 & 0x0600000000000000 == 0
        {
            movelist.push(Move::new(sq as u16, 57, MoveFlag::Castle));
        }
    }
}
