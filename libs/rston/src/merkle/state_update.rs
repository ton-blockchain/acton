use super::MerkleUpdate;
use crate::cell::*;
use crate::error::Error;

/// Tag of `compact_merkle_update`, the state update of blocks since global version 19.
const COMPACT_TAG: u8 = 0x04;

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
/// [`header`](Self::header) reads both formats. Only the first one can be applied to a state here.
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
