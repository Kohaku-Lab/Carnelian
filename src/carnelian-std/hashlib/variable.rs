//! BLAKE2 with a digest size chosen when the hash begins.

use digest::block_api::{Buffer, TruncSide, VariableOutputCore};
use digest::Output;

/// The state and unfinished block of a variable-output digest.
#[derive(Clone)]
pub(super) struct Variable<D: VariableOutputCore> {
    state: D,
    buffer: Buffer<D>,
    pub size: usize,
}

impl<D: VariableOutputCore> Variable<D> {
    /// Starts the hash with its requested digest size.
    pub fn new(size: i64) -> Self {
        let size = usize::try_from(size).expect("invalid digest size");
        let state = D::new(size).expect("invalid digest size");
        Self { state, buffer: Buffer::<D>::default(), size }
    }

    /// Adds bytes to the message.
    pub fn update(&mut self, data: &[u8]) {
        self.buffer.digest_blocks(data, |blocks| self.state.update_blocks(blocks));
    }

    /// The output bytes selected by the algorithm.
    pub fn digest(mut self) -> Vec<u8> {
        let mut output = Output::<D>::default();
        self.state.finalize_variable_core(&mut self.buffer, &mut output);

        match D::TRUNC_SIDE {
            TruncSide::Left => output[..self.size].to_vec(),
            TruncSide::Right => output[output.len() - self.size..].to_vec(),
        }
    }
}
