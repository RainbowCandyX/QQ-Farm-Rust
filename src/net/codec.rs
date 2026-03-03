use crate::proto::gatepb;
use anyhow::{anyhow, Result};
use prost::Message;
use std::sync::atomic::{AtomicI64, Ordering};

/// Manages message encoding/decoding for the game protocol
pub struct Codec {
    client_seq: AtomicI64,
    server_seq: AtomicI64,
}

impl Codec {
    pub fn new() -> Self {
        Self {
            client_seq: AtomicI64::new(1),
            server_seq: AtomicI64::new(0),
        }
    }

    /// Get the next client sequence number
    pub fn next_seq(&self) -> i64 {
        self.client_seq.fetch_add(1, Ordering::Relaxed)
    }

    /// Get current server sequence
    pub fn server_seq(&self) -> i64 {
        self.server_seq.load(Ordering::Relaxed)
    }

    /// Update server sequence if newer
    pub fn update_server_seq(&self, seq: i64) {
        let current = self.server_seq.load(Ordering::Relaxed);
        if seq > current {
            self.server_seq.store(seq, Ordering::Relaxed);
        }
    }

    /// Encode a request message into a GateMessage binary frame
    pub fn encode_request(
        &self,
        service_name: &str,
        method_name: &str,
        body: Vec<u8>,
    ) -> (i64, Vec<u8>) {
        let seq = self.next_seq();
        let msg = gatepb::Message {
            meta: Some(gatepb::Meta {
                service_name: service_name.to_string(),
                method_name: method_name.to_string(),
                message_type: gatepb::MessageType::Request as i32,
                client_seq: seq,
                server_seq: self.server_seq(),
                error_code: 0,
                error_message: String::new(),
                metadata: Default::default(),
            }),
            body,
        };
        let mut buf = Vec::with_capacity(msg.encoded_len());
        msg.encode(&mut buf).expect("encode should not fail");
        (seq, buf)
    }

    /// Decode a binary frame into a GateMessage
    pub fn decode_message(data: &[u8]) -> Result<gatepb::Message> {
        gatepb::Message::decode(data).map_err(|e| anyhow!("Failed to decode GateMessage: {e}"))
    }

    /// Check if a response has an error
    #[allow(dead_code)]
    pub fn check_error(meta: &gatepb::Meta) -> Result<()> {
        if meta.error_code != 0 {
            Err(anyhow!(
                "Server error {}: {}",
                meta.error_code,
                meta.error_message
            ))
        } else {
            Ok(())
        }
    }
}
