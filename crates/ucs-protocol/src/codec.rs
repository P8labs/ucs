use std::marker::PhantomData;

use bytes::{Bytes, BytesMut};
use serde::{Serialize, de::DeserializeOwned};
use tokio_util::codec::{Decoder, Encoder, LengthDelimitedCodec};

use crate::{
    error::ProtocolError,
    packet::{PROTOCOL_VERSION, Packet},
};

pub const MAX_PACKET_SIZE: usize = 64 * 1024;

pub struct UcsCodec<In, Out> {
    inner: LengthDelimitedCodec,
    marker: PhantomData<(In, Out)>,
}

impl<In, Out> UcsCodec<In, Out> {
    pub fn new() -> Self {
        Self {
            inner: LengthDelimitedCodec::builder()
                .length_field_length(4)
                .max_frame_length(MAX_PACKET_SIZE)
                .new_codec(),
            marker: PhantomData,
        }
    }
}

impl<In, Out> Default for UcsCodec<In, Out> {
    fn default() -> Self {
        Self::new()
    }
}

impl<In, Out> Decoder for UcsCodec<In, Out>
where
    In: DeserializeOwned,
{
    type Item = Packet<In>;
    type Error = ProtocolError;

    fn decode(&mut self, src: &mut BytesMut) -> Result<Option<Self::Item>, Self::Error> {
        let Some(frame) = self.inner.decode(src)? else {
            return Ok(None);
        };

        let packet: Packet<In> = ciborium::from_reader(frame.as_ref())
            .map_err(|e| ProtocolError::Decode(e.to_string()))?;

        if packet.version != PROTOCOL_VERSION {
            return Err(ProtocolError::UnsupportedVersion(packet.version));
        }

        Ok(Some(packet))
    }
}

impl<In, Out> Encoder<Packet<Out>> for UcsCodec<In, Out>
where
    Out: Serialize,
{
    type Error = ProtocolError;

    fn encode(&mut self, packet: Packet<Out>, dst: &mut BytesMut) -> Result<(), Self::Error> {
        let mut buffer = Vec::new();

        ciborium::into_writer(&packet, &mut buffer)
            .map_err(|e| ProtocolError::Encode(e.to_string()))?;

        if buffer.len() > MAX_PACKET_SIZE {
            return Err(ProtocolError::PacketTooLarge);
        }

        self.inner.encode(Bytes::from(buffer), dst)?;

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ClientCodec, ClientPacket, RelayCodec};

    #[test]
    fn packet_roundtrip() {
        let mut client = ClientCodec::new();
        let mut relay = RelayCodec::new();
        let mut buffer = BytesMut::new();

        let packet = Packet::new(ClientPacket::Hello {
            address: "priyanshu.p8labs.in".into(),
        });

        client.encode(packet, &mut buffer).unwrap();

        let decoded = relay.decode(&mut buffer).unwrap().unwrap();

        assert_eq!(decoded.version, PROTOCOL_VERSION);

        match decoded.body {
            ClientPacket::Hello { address } => {
                assert_eq!(address, "priyanshu.p8labs.in");
            }
            _ => panic!("Unexpected packet"),
        }

        assert!(buffer.is_empty());
    }
}
