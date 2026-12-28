pub mod version;

pub mod v1 {
    tonic::include_proto!("ucs.plugin.v1");
}

pub use version::{API_VERSION, SUPPORTED_API_VERSIONS, negotiate_api_version};

#[cfg(test)]
mod tests {
    use super::v1::{PingRequest, PingResponse};
    use prost::Message;

    #[test]
    fn protobuf_request_roundtrip() {
        let request = PingRequest {
            message: "Hello UCS".into(),
        };

        let bytes = request.encode_to_vec();

        let decoded = PingRequest::decode(bytes.as_slice()).unwrap();

        assert_eq!(request, decoded);
    }

    #[test]
    fn protobuf_response_roundtrip() {
        let response = PingResponse {
            message: "Pong".into(),
        };

        let bytes = response.encode_to_vec();

        let decoded = PingResponse::decode(bytes.as_slice()).unwrap();

        assert_eq!(response, decoded);
    }
}
