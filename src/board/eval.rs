use bitintr::Blsi;

use crate::{
    bitloop,
    board::position::{PosColor, Position},
};

pub const HL1_SIZE: usize = 8;
const SCALE: i32 = 400;
const QA: i16 = 255;
const QB: i16 = 64;
pub const NNUE: Network = unsafe { std::mem::transmute(*include_bytes!(r"../../nets/gaze_8hl.bin")) };

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(C)]
pub struct Accumulator(pub [i16; HL1_SIZE]);

impl Default for Accumulator {
    fn default() -> Self {
        Self([0; HL1_SIZE])
    }
}

#[repr(C, align(64))]
pub struct Network {
    pub feature_weights: [Accumulator; 768],
    pub feature_bias: Accumulator,
    pub output_weights: [i16; 2 * HL1_SIZE],
    pub output_bias: i16,
}

fn screlu(x: i16) -> i32 {
    let y = i32::from(x).clamp(0, i32::from(QA));
    y * y
}

impl<Col: PosColor> Position<Col> {
    pub fn populate_accumulators(&mut self) {
        let pieces = self.piece_boards();

        let mut white_acc = [0; HL1_SIZE];
        let mut black_acc = [0; HL1_SIZE];

        for (i, &pbb) in pieces.iter().enumerate() {
            let bb = pbb & self.white_pieces();

            bitloop!(bb {
                let pos_w = bb.blsi().trailing_zeros() as usize ^ 7;
                let pos_b = bb.blsi().trailing_zeros() as usize ^ 63;
                let weights_w = NNUE.feature_weights[64 * i + pos_w].0;
                let weights_b = NNUE.feature_weights[384 + 64 * i + pos_b].0;

                for j in 0..HL1_SIZE {
                    white_acc[j] += weights_w[j];
                    black_acc[j] += weights_b[j];
                }
            });

            let bb = pbb & self.black_pieces();

            bitloop!(bb {
                let pos_w = bb.blsi().trailing_zeros() as usize ^ 7;
                let pos_b = bb.blsi().trailing_zeros() as usize ^ 63;
                let weights_w = NNUE.feature_weights[384 + 64 * i + pos_w].0;
                let weights_b = NNUE.feature_weights[64 * i + pos_b].0;

                for j in 0..HL1_SIZE {
                    white_acc[j] += weights_w[j];
                    black_acc[j] += weights_b[j];
                }
            });
        }

        for j in 0..HL1_SIZE {
            white_acc[j] += NNUE.feature_bias.0[j];
            black_acc[j] += NNUE.feature_bias.0[j];
        }

        self.set_accumulators(Accumulator(white_acc), Accumulator(black_acc));
    }

    pub fn gen_eval(&mut self) {
        let stm_acc = &self.accumulator::<Col>().0;
        let ntm_acc = &self.accumulator::<Col::NextColor>().0;

        let mut eval = 0;

        for i in 0..HL1_SIZE {
            eval += screlu(stm_acc[i]) * NNUE.output_weights[i] as i32;
            eval += screlu(ntm_acc[i]) * NNUE.output_weights[HL1_SIZE + i] as i32;
        }

        self.set_eval((eval / QA as i32 + NNUE.output_bias as i32) * SCALE / (QA as i32 * QB as i32));
    }
}
