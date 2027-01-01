use ahash::HashMap;

use super::{MerkleProof, MerkleUpdate};
use crate::cell::*;
use crate::dict::Dict;
use crate::error::Error;

/// Tag of `compact_merkle_update`, the state update of blocks since global version 19.
const COMPACT_TAG: u8 = 0x04;

/// Maximum cell depth accepted by TON for a compact state update.
const MAX_STATE_DEPTH: u16 = 1024;

/// A block's update of its shard state, left unread.
///
/// Blocks before global version 19 carry an exotic Merkle update. Later blocks carry an
/// ordinary cell with the same header, the compact Merkle update:
///
/// ```text
/// compact_merkle_update#04 {X:Type} old_hash:bits256 new_hash:bits256 old_depth:uint16
///   new_depth:uint16 old_compact:^Cell new:^(MERKLE_PROOF X) = CompactMerkleUpdate X;
/// ```
///
/// [`header`](Self::header) reads either format without traversing the state.
/// [`apply`](Self::apply) verifies the update against the previous state and rebuilds the next one.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct StateUpdate(Cell);

/// The states a block's update connects.
#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub struct StateUpdateHeader {
    /// Representation hash of the state before the block.
    pub old_hash: HashBytes,
    /// Representation hash of the state after the block.
    pub new_hash: HashBytes,
    /// Representation depth of the state before the block.
    pub old_depth: u16,
    /// Representation depth of the state after the block.
    pub new_depth: u16,
}

impl StateUpdate {
    /// Wraps the update of a block before global version 19.
    pub fn new(update: &MerkleUpdate) -> Result<Self, Error> {
        CellBuilder::build_from(update).map(Self)
    }

    /// Whether the update has the compact format of global version 19.
    pub fn is_compact(&self) -> bool {
        !self.0.is_exotic()
    }

    /// The cell with the update.
    pub const fn inner(&self) -> &Cell {
        &self.0
    }

    /// Reads the update of a block before global version 19.
    ///
    /// Fails with [`Error::UnexpectedOrdinaryCell`] for a compact update.
    pub fn load(&self) -> Result<MerkleUpdate, Error> {
        MerkleUpdate::load_from_cell(self.0.as_ref())
    }

    /// Reconstructs the next state from the complete preceding state. The update
    /// format comes from the block itself, including at a protocol transition.
    /// The caller must authenticate the block containing this update.
    pub fn apply(&self, old: &Cell) -> Result<Cell, Error> {
        if !self.is_compact() {
            return self.load()?.apply(old);
        }

        let header = self.header()?;
        if self.0.level() != 0
            || old.level() != 0
            || header.old_depth > MAX_STATE_DEPTH
            || header.new_depth > MAX_STATE_DEPTH
            || old.repr_hash() != &header.old_hash
            || old.repr_depth() != header.old_depth
        {
            return Err(Error::InvalidData);
        }

        let proof = self
            .0
            .reference(1)
            .ok_or(Error::CellUnderflow)?
            .parse_exotic::<MerkleProof>()?;
        if proof.hash != header.new_hash || proof.depth != header.new_depth {
            return Err(Error::InvalidData);
        }

        let compact = self.0.reference_cloned(0).ok_or(Error::CellUnderflow)?;
        let known = collect_old_cells(old, compact)?;
        let new = rebuild_state(proof.cell, known)?;
        if new.repr_hash() != &header.new_hash || new.repr_depth() != header.new_depth {
            return Err(Error::InvalidData);
        }
        Ok(new)
    }

    /// Reads the header of an update in either format.
    pub fn header(&self) -> Result<StateUpdateHeader, Error> {
        if !self.is_compact() {
            let update = self.load()?;
            return Ok(StateUpdateHeader {
                old_hash: update.old_hash,
                new_hash: update.new_hash,
                old_depth: update.old_depth,
                new_depth: update.new_depth,
            });
        }

        let mut slice = self.0.as_slice()?;
        if slice.size_bits() != MerkleUpdate::BITS || slice.size_refs() != MerkleUpdate::REFS {
            return Err(Error::CellUnderflow);
        }
        if slice.load_u8()? != COMPACT_TAG {
            return Err(Error::InvalidTag);
        }
        Ok(StateUpdateHeader {
            old_hash: slice.load_u256()?,
            new_hash: slice.load_u256()?,
            old_depth: slice.load_u16()?,
            new_depth: slice.load_u16()?,
        })
    }
}

/// The bitmap describes a preorder walk, with one bit per distinct cell.
/// A zero still makes the cell available to the proof but skips its children.
fn collect_old_cells(old: &Cell, compact: Cell) -> Result<HashMap<HashBytes, Cell>, Error> {
    const CHUNK_BITS: u32 = 950;
    const MAX_BITS: u32 = 2 << 20;

    let dict = Dict::<u32, CellSlice<'_>>::from_raw(Some(compact));
    let mut chunks = dict.iter();
    let mut bits = CellSlice::default();
    let mut total = 0u32;
    let mut known = HashMap::default();
    let mut pending = vec![old.clone()];

    while let Some(cell) = pending.pop() {
        if known.contains_key(cell.repr_hash()) {
            continue;
        }

        if bits.is_empty() {
            let (index, mut chunk) = chunks.next().ok_or(Error::CellUnderflow)??;
            let prefix = chunk.load_u32()?;
            let len = u32::from(chunk.size_bits());
            // Both the dictionary key and the inline prefix count chunks from zero.
            // Only the final chunk can be short.
            if !total.is_multiple_of(CHUNK_BITS)
                || index != total / CHUNK_BITS
                || prefix != index
                || chunk.size_refs() != 0
                || !(1..=CHUNK_BITS).contains(&len)
                || total + len > MAX_BITS
            {
                return Err(Error::InvalidData);
            }
            bits = chunk;
            total += len;
        }

        if bits.load_bit()? {
            pending.extend(cell.references().cloned().rev());
        }
        known.insert(*cell.repr_hash(), cell);
    }
    if !bits.is_empty() || chunks.next().is_some() {
        return Err(Error::InvalidData);
    }
    Ok(known)
}

/// Replaces pruned branches in proof order. A later branch can refer to a cell
/// rebuilt earlier in the proof, even when it was absent from the old state.
fn rebuild_state(root: Cell, mut known: HashMap<HashBytes, Cell>) -> Result<Cell, Error> {
    let mut ready = HashMap::<(HashBytes, u8), Cell>::default();
    let mut pending = vec![(root, 0u8, false)];
    let mut results = Vec::new();

    while let Some((cell, depth, expanded)) = pending.pop() {
        let hash = *cell.hash(depth);
        if cell.cell_type() == CellType::PrunedBranch {
            let mask = cell.level_mask();
            // Only a branch pruned at this proof depth is a substitution.
            // Other pruned cells are part of the state itself.
            if mask.virtualize(depth).to_byte() == 1 {
                let original = known.get(&hash).ok_or(Error::InvalidData)?;
                let expected_mask = mask.to_byte() & LevelMask::from_level(depth).to_byte();
                if original.level_mask().to_byte() != expected_mask
                    || (0..=depth).any(|i| {
                        original.hash(i) != cell.hash(i) || original.depth(i) != cell.depth(i)
                    })
                {
                    return Err(Error::InvalidData);
                }
                results.push(original.clone());
            } else {
                known.insert(hash, cell.clone());
                results.push(cell);
            }
            continue;
        }

        // The same proof cell can have different meanings inside nested Merkle proofs.
        let key = (*cell.repr_hash(), depth);
        if !expanded {
            if let Some(resolved) = ready.get(&key) {
                results.push(resolved.clone());
                continue;
            }
            let child_depth =
                (depth + u8::from(cell.descriptor().is_merkle())).min(LevelMask::MAX_LEVEL);
            pending.push((cell.clone(), depth, true));
            pending.extend(
                cell.references()
                    .cloned()
                    .rev()
                    .map(|child| (child, child_depth, false)),
            );
            continue;
        }

        let mut builder = CellBuilder::new();
        builder.set_exotic(cell.is_exotic());
        builder.store_cell_data(cell.as_ref())?;
        let start = results
            .len()
            .checked_sub(usize::from(cell.reference_count()))
            .ok_or(Error::CellUnderflow)?;
        for child in results.drain(start..) {
            builder.store_reference(child)?;
        }
        let rebuilt = builder.build()?;
        ready.insert(key, rebuilt.clone());
        known.insert(hash, rebuilt.clone());
        results.push(rebuilt);
    }
    results.pop().ok_or(Error::InvalidData)
}

impl PartialEq<Cell> for StateUpdate {
    fn eq(&self, other: &Cell) -> bool {
        self.0 == *other
    }
}

impl PartialEq<StateUpdate> for Cell {
    fn eq(&self, other: &StateUpdate) -> bool {
        *self == other.0
    }
}

impl From<Cell> for StateUpdate {
    fn from(cell: Cell) -> Self {
        Self(cell)
    }
}

impl Store for StateUpdate {
    fn store_into(&self, builder: &mut CellBuilder, _: &dyn CellContext) -> Result<(), Error> {
        builder.store_reference(self.0.clone())
    }
}

impl<'a> Load<'a> for StateUpdate {
    fn load_from(slice: &mut CellSlice<'a>) -> Result<Self, Error> {
        slice.load_reference_cloned().map(Self)
    }
}

#[cfg(feature = "serde")]
impl serde::Serialize for StateUpdate {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        if self.is_compact() || !serializer.is_human_readable() {
            return crate::boc::Boc::serialize(&self.0, serializer);
        }
        self.load()
            .map_err(serde::ser::Error::custom)?
            .serialize(serializer)
    }
}
