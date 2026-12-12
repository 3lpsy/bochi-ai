use chacha20poly1305::{KeyInit, XChaCha20Poly1305, XNonce, aead::AeadInPlace};
use std::{
    fs::File,
    io::{self, Cursor, Read, Seek, Write},
    path::Path,
};

pub(super) const BLOCK: usize = 64 * 1024;

// The kernel unlinks this file at creation. Only its owner holds the per-file key.
pub(super) struct Spool {
    file: File,
    cipher: XChaCha20Poly1305,
    blocks: u64,
}
impl Spool {
    pub fn new(directory: &Path) -> io::Result<Self> {
        let mut key = [0; 32];
        getrandom::fill(&mut key).map_err(|_| io::Error::other("cannot generate spool key"))?;
        Ok(Self {
            file: tempfile::tempfile_in(directory)?,
            cipher: XChaCha20Poly1305::new((&key).into()),
            blocks: 0,
        })
    }
    pub fn append(&mut self, bytes: &[u8]) -> io::Result<()> {
        for block in bytes.chunks(BLOCK).filter(|b| !b.is_empty()) {
            let mut sealed = block.to_vec();
            self.cipher
                .encrypt_in_place(&nonce(self.blocks), b"bochi-capture-spool", &mut sealed)
                .map_err(|_| io::Error::other("cannot seal temporary capture"))?;
            self.file.write_all(&(sealed.len() as u32).to_le_bytes())?;
            self.file.write_all(&sealed)?;
            self.blocks = self
                .blocks
                .checked_add(1)
                .ok_or_else(|| io::Error::other("too many capture blocks"))?;
        }
        Ok(())
    }
    pub fn reader(mut self) -> io::Result<impl Read + Send> {
        self.file.rewind()?;
        Ok(Reader {
            storage: self,
            index: 0,
            current: Cursor::default(),
        })
    }
}
fn nonce(index: u64) -> XNonce {
    let mut bytes = [0; 24];
    bytes[..8].copy_from_slice(&index.to_le_bytes());
    bytes.into()
}
struct Reader {
    storage: Spool,
    index: u64,
    current: Cursor<Vec<u8>>,
}
impl Read for Reader {
    fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
        if out.is_empty() {
            return Ok(0);
        }
        let n = self.current.read(out)?;
        if n > 0 || self.index == self.storage.blocks {
            return Ok(n);
        }
        let mut size = [0; 4];
        self.storage.file.read_exact(&mut size)?;
        let size = u32::from_le_bytes(size) as usize;
        if !(17..=BLOCK + 16).contains(&size) {
            return Err(io::Error::other("invalid spool block"));
        }
        let mut block = vec![0; size];
        self.storage.file.read_exact(&mut block)?;
        self.storage
            .cipher
            .decrypt_in_place(&nonce(self.index), b"bochi-capture-spool", &mut block)
            .map_err(|_| io::Error::other("temporary capture authentication failed"))?;
        self.index += 1;
        self.current = Cursor::new(block);
        self.current.read(out)
    }
}
