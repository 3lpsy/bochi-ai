use super::{RecordStore, StoreError};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use chacha20poly1305::{XNonce, aead::AeadInPlace};

impl RecordStore {
    pub fn seal(&self, context: &str, bytes: &[u8]) -> Result<String, StoreError> {
        self.seal_bytes(context, bytes.to_vec())
            .map(|blob| URL_SAFE_NO_PAD.encode(blob))
    }

    pub fn open(&self, context: &str, sealed: &str) -> Result<Vec<u8>, StoreError> {
        let blob = URL_SAFE_NO_PAD
            .decode(sealed)
            .map_err(|_| StoreError::Crypto)?;
        self.open_bytes(context, blob)
    }

    /// Binary columns hold the same authenticated envelope without base64 expansion.
    pub fn seal_bytes(&self, context: &str, mut bytes: Vec<u8>) -> Result<Vec<u8>, StoreError> {
        let mut nonce = [0u8; 24];
        getrandom::fill(&mut nonce).map_err(|_| StoreError::Crypto)?;
        self.cipher
            .encrypt_in_place(XNonce::from_slice(&nonce), context.as_bytes(), &mut bytes)
            .map_err(|_| StoreError::Crypto)?;
        bytes.extend_from_slice(&nonce);
        bytes.rotate_right(nonce.len());
        Ok(bytes)
    }

    pub fn open_bytes(&self, context: &str, mut blob: Vec<u8>) -> Result<Vec<u8>, StoreError> {
        let nonce: [u8; 24] = blob
            .get(..24)
            .and_then(|n| n.try_into().ok())
            .ok_or(StoreError::Crypto)?;
        blob.rotate_left(nonce.len());
        blob.truncate(blob.len() - nonce.len());
        self.cipher
            .decrypt_in_place(XNonce::from_slice(&nonce), context.as_bytes(), &mut blob)
            .map_err(|_| StoreError::Crypto)?;
        Ok(blob)
    }
}
