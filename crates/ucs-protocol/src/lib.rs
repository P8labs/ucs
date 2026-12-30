pub mod codec;
pub mod error;
pub mod mode;
pub mod packet;
pub mod personal;

pub use mode::RelayMode;

pub use codec::UcsCodec;
pub use error::ProtocolError;
pub use packet::*;

pub type ClientCodec = UcsCodec<RelayPacket, ClientPacket>;

pub type RelayCodec = UcsCodec<ClientPacket, RelayPacket>;
