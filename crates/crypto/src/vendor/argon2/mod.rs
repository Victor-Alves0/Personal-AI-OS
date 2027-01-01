//! Argon2id, version 0x13. Adapted from the RustCrypto `argon2` crate; see `../README.md`.

mod block;
use crate::blake2b;
use block::Block;

const SYNC_POINTS: usize = 4;
const ADDRESSES_IN_BLOCK: usize = 128;
const VERSION: u32 = 0x13;
const ARGON2ID: u32 = 2;

pub(crate) struct Input<'a> {
    pub password: &'a [u8],
    pub salt: &'a [u8],
    pub secret: &'a [u8],
    pub data: &'a [u8],
    pub memory_kib: u32,
    pub passes: u32,
    pub lanes: u32,
}

/// The caller has already checked the limits of the parameters.
pub(crate) fn argon2id(input: &Input, out: &mut [u8]) {
    let lanes = input.lanes as usize;
    let segment_length = input.memory_kib as usize / (lanes * SYNC_POINTS);
    let lane_length = segment_length * SYNC_POINTS;
    let block_count = lane_length * lanes;
    let mut memory = vec![Block::new(); block_count];

    let mut h0 = initial_hash(input, out.len());
    for l in 0..lanes {
        for i in 0..2 {
            let mut seed = h0.to_vec();
            seed.extend_from_slice(&(i as u32).to_le_bytes());
            seed.extend_from_slice(&(l as u32).to_le_bytes());
            let mut hash = [0u8; Block::SIZE];
            blake2b_long(&seed, &mut hash);
            memory[l * lane_length + i].load(&hash);
            crate::wipe(&mut seed);
        }
    }
    crate::wipe(&mut h0);

    for pass in 0..input.passes as usize {
        for slice in 0..SYNC_POINTS {
            for lane in 0..lanes {
                fill_segment(&mut memory, input, pass, slice, lane, lane_length, segment_length);
            }
        }
    }

    let mut last = memory[lane_length - 1];
    for l in 1..lanes {
        last ^= &memory[l * lane_length + lane_length - 1];
    }
    let mut bytes = [0u8; Block::SIZE];
    for (chunk, v) in bytes.chunks_mut(8).zip(last.iter()) {
        chunk.copy_from_slice(&v.to_le_bytes());
    }
    blake2b_long(&bytes, out);
    crate::wipe(&mut bytes);
    memory.fill(Block::new());
    core::hint::black_box(&memory);
}

fn fill_segment(
    memory: &mut [Block],
    input: &Input,
    pass: usize,
    slice: usize,
    lane: usize,
    lane_length: usize,
    segment_length: usize,
) {
    let lanes = input.lanes as usize;
    let data_independent = pass == 0 && slice < SYNC_POINTS / 2;
    let mut address_block = Block::new();
    let mut input_block = Block::new();

    if data_independent {
        input_block.as_mut()[..6].copy_from_slice(&[
            pass as u64,
            lane as u64,
            slice as u64,
            memory.len() as u64,
            input.passes as u64,
            ARGON2ID as u64,
        ]);
    }
    // The first two blocks of each lane are already initialized.
    let first_block = if pass == 0 && slice == 0 {
        next_addresses(&mut address_block, &mut input_block);
        2
    } else {
        0
    };

    let mut cur = lane * lane_length + slice * segment_length + first_block;
    let mut prev = if slice == 0 && first_block == 0 { cur + lane_length - 1 } else { cur - 1 };

    for block in first_block..segment_length {
        let rand = if data_independent {
            let i = block % ADDRESSES_IN_BLOCK;
            if i == 0 {
                next_addresses(&mut address_block, &mut input_block);
            }
            address_block.as_ref()[i]
        } else {
            memory[prev].as_ref()[0]
        };

        // Other lanes cannot be referenced in the very first segment.
        let ref_lane = if pass == 0 && slice == 0 { lane } else { (rand >> 32) as usize % lanes };
        let finished = if pass == 0 { slice * segment_length } else { lane_length - segment_length };
        let area = if ref_lane == lane { finished + block - 1 } else { finished - usize::from(block == 0) };

        let mut map = rand & 0xFFFF_FFFF;
        map = (map * map) >> 32;
        let relative = area - 1 - ((area as u64 * map) >> 32) as usize;
        let start = if pass != 0 && slice != SYNC_POINTS - 1 { (slice + 1) * segment_length } else { 0 };
        let reference = ref_lane * lane_length + (start + relative) % lane_length;

        let result = Block::compress(&memory[prev], &memory[reference]);
        if pass == 0 {
            memory[cur] = result;
        } else {
            memory[cur] ^= &result;
        }
        prev = cur;
        cur += 1;
    }
}

fn next_addresses(address_block: &mut Block, input_block: &mut Block) {
    let zero = Block::new();
    input_block.as_mut()[6] += 1;
    *address_block = Block::compress(&zero, input_block);
    *address_block = Block::compress(&zero, address_block);
}

fn initial_hash(input: &Input, out_len: usize) -> [u8; 64] {
    let mut m = Vec::new();
    for n in [input.lanes, out_len as u32, input.memory_kib, input.passes, VERSION, ARGON2ID] {
        m.extend_from_slice(&n.to_le_bytes());
    }
    for field in [input.password, input.salt, input.secret, input.data] {
        m.extend_from_slice(&(field.len() as u32).to_le_bytes());
        m.extend_from_slice(field);
    }
    let mut h = [0u8; 64];
    blake2b(&[], &m, &mut h);
    crate::wipe(&mut m);
    h
}

fn blake2b_long(input: &[u8], out: &mut [u8]) {
    let mut first = (out.len() as u32).to_le_bytes().to_vec();
    first.extend_from_slice(input);
    if out.len() <= 64 {
        blake2b(&[], &first, out);
        crate::wipe(&mut first);
        return;
    }
    let mut last = [0u8; 64];
    blake2b(&[], &first, &mut last);
    crate::wipe(&mut first);
    let (chunk, mut rest) = out.split_at_mut(32);
    chunk.copy_from_slice(&last[..32]);
    while rest.len() > 64 {
        let (chunk, tail) = rest.split_at_mut(32);
        let previous = last;
        blake2b(&[], &previous, &mut last);
        chunk.copy_from_slice(&last[..32]);
        rest = tail;
    }
    blake2b(&[], &last, rest);
}
