use std::io::{Read, Write};

use serde::{de::DeserializeOwned, Serialize};

use crate::{Error, Result};

pub fn write_json<W: Write, T: Serialize>(mut out: W, value: &T) -> Result<()> {
    let body = serde_json::to_vec(value)?;
    let len = u32::try_from(body.len()).map_err(|_| Error::Protocol("message too large".into()))?;
    out.write_all(&len.to_be_bytes())?;
    out.write_all(&body)?;
    out.flush()?;
    Ok(())
}

pub fn read_json<R: Read, T: DeserializeOwned>(mut input: R) -> Result<T> {
    let mut len = [0u8; 4];
    input.read_exact(&mut len)?;
    let len = u32::from_be_bytes(len) as usize;
    if len > 8 * 1024 * 1024 {
        return Err(Error::Protocol("message too large".into()));
    }
    let mut body = vec![0u8; len];
    input.read_exact(&mut body)?;
    Ok(serde_json::from_slice(&body)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde::{Deserialize, Serialize};

    #[derive(Debug, Serialize, Deserialize, PartialEq)]
    struct Ping {
        ok: bool,
    }

    #[test]
    fn round_trips_json_frame() {
        let mut buf = Vec::new();
        write_json(&mut buf, &Ping { ok: true }).unwrap();
        let got: Ping = read_json(&buf[..]).unwrap();
        assert_eq!(got, Ping { ok: true });
    }
}
