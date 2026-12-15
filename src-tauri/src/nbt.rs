//! Minimalny, bezpieczny czytnik NBT (Java Edition) do metadanych `servers.dat` i `level.dat`.
//! Zamienia drzewo NBT na `serde_json::Value`; tablice liczb są pomijane (zapisujemy tylko ich długość),
//! a głębokość, rozmiar i długości list są ograniczone, więc uszkodzony plik nie wywoła paniki ani OOM.

use std::io::Read;

use anyhow::{anyhow, bail, Result};
use serde_json::{json, Map, Value};

const MAX_DEPTH: usize = 32;
/// Maksymalny rozmiar nieskompresowanych danych NBT.
pub const MAX_BYTES: u64 = 8 * 1024 * 1024;

struct Cur<'a> {
    b: &'a [u8],
    pos: usize,
}

impl<'a> Cur<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8]> {
        let end = self.pos.checked_add(n).filter(|e| *e <= self.b.len()).ok_or_else(|| anyhow!("NBT: nieoczekiwany koniec danych"))?;
        let s = &self.b[self.pos..end];
        self.pos = end;
        Ok(s)
    }
    fn u8(&mut self) -> Result<u8> {
        Ok(self.take(1)?[0])
    }
    fn i16(&mut self) -> Result<i16> {
        Ok(i16::from_be_bytes(self.take(2)?.try_into()?))
    }
    fn i32(&mut self) -> Result<i32> {
        Ok(i32::from_be_bytes(self.take(4)?.try_into()?))
    }
    fn i64(&mut self) -> Result<i64> {
        Ok(i64::from_be_bytes(self.take(8)?.try_into()?))
    }
    fn len(&mut self) -> Result<usize> {
        let n = self.i32()?;
        if n < 0 {
            bail!("NBT: ujemna długość");
        }
        Ok(n as usize)
    }
    fn string(&mut self) -> Result<String> {
        let n = u16::from_be_bytes(self.take(2)?.try_into()?) as usize;
        Ok(String::from_utf8_lossy(self.take(n)?).into_owned())
    }
}

fn payload(c: &mut Cur, ty: u8, depth: usize) -> Result<Value> {
    if depth > MAX_DEPTH {
        bail!("NBT: zbyt głębokie zagnieżdżenie");
    }
    Ok(match ty {
        1 => json!(c.u8()? as i8),
        2 => json!(c.i16()?),
        3 => json!(c.i32()?),
        4 => json!(c.i64()?),
        5 => json!(f32::from_be_bytes(c.take(4)?.try_into()?)),
        6 => json!(f64::from_be_bytes(c.take(8)?.try_into()?)),
        7 => {
            let n = c.len()?;
            c.take(n)?;
            json!({ "$bytes": n })
        }
        8 => json!(c.string()?),
        9 => {
            let et = c.u8()?;
            let n = c.len()?;
            // każdy element zajmuje co najmniej bajt (poza End), więc długość nie może przekraczać reszty danych
            if n > c.b.len().saturating_sub(c.pos) && et != 0 {
                bail!("NBT: lista dłuższa niż dane");
            }
            let mut out = Vec::with_capacity(n.min(1024));
            for _ in 0..n {
                out.push(payload(c, et, depth + 1)?);
            }
            Value::Array(out)
        }
        10 => {
            let mut m = Map::new();
            loop {
                let t = c.u8()?;
                if t == 0 {
                    break;
                }
                let name = c.string()?;
                m.insert(name, payload(c, t, depth + 1)?);
            }
            Value::Object(m)
        }
        11 => {
            let n = c.len()?;
            c.take(n.checked_mul(4).ok_or_else(|| anyhow!("NBT: za duża tablica"))?)?;
            json!({ "$ints": n })
        }
        12 => {
            let n = c.len()?;
            c.take(n.checked_mul(8).ok_or_else(|| anyhow!("NBT: za duża tablica"))?)?;
            json!({ "$longs": n })
        }
        t => bail!("NBT: nieznany typ tagu {t}"),
    })
}

/// Parsuje nieskompresowany NBT (korzeń musi być compoundem).
pub fn parse(bytes: &[u8]) -> Result<Value> {
    let mut c = Cur { b: bytes, pos: 0 };
    if c.u8()? != 10 {
        bail!("NBT: korzeń nie jest compoundem");
    }
    c.string()?; // nazwa korzenia
    payload(&mut c, 10, 0)
}

/// Parsuje NBT z pliku: automatycznie rozpoznaje gzip (`level.dat`) i dane surowe (`servers.dat`).
pub fn read_file(path: &std::path::Path) -> Result<Value> {
    let md = std::fs::metadata(path)?;
    if !md.is_file() || md.len() > MAX_BYTES {
        bail!("NBT: plik niedostępny lub zbyt duży");
    }
    let raw = std::fs::read(path)?;
    if raw.starts_with(&[0x1f, 0x8b]) {
        let mut out = Vec::new();
        flate2::read::GzDecoder::new(&raw[..]).take(MAX_BYTES + 1).read_to_end(&mut out)?;
        if out.len() as u64 > MAX_BYTES {
            bail!("NBT: dane po rozpakowaniu są zbyt duże");
        }
        parse(&out)
    } else {
        parse(&raw)
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub fn s(out: &mut Vec<u8>, v: &str) {
        out.extend((v.len() as u16).to_be_bytes());
        out.extend(v.as_bytes());
    }

    /// Buduje `servers.dat`: lista compoundów z `name` i `ip`.
    pub fn servers_nbt(list: &[(&str, &str)]) -> Vec<u8> {
        let mut o = vec![10];
        s(&mut o, "");
        o.push(9);
        s(&mut o, "servers");
        o.push(10);
        o.extend((list.len() as i32).to_be_bytes());
        for (n, ip) in list {
            o.push(8);
            s(&mut o, "name");
            s(&mut o, n);
            o.push(8);
            s(&mut o, "ip");
            s(&mut o, ip);
            o.push(0);
        }
        o.push(0);
        o
    }

    #[test]
    fn parses_servers() {
        let v = parse(&servers_nbt(&[("Moj", "mc.example.com:25570"), ("B", "1.2.3.4")])).unwrap();
        assert_eq!(v["servers"][0]["name"], "Moj");
        assert_eq!(v["servers"][1]["ip"], "1.2.3.4");
    }

    #[test]
    fn rejects_garbage_without_panic() {
        assert!(parse(&[]).is_err());
        assert!(parse(&[10, 0, 0, 9, 0, 1, b'x', 10, 0x7f, 0xff, 0xff, 0xff]).is_err()); // lista dłuższa niż dane
        assert!(parse(&[5, 0, 0]).is_err());
        let mut deep = vec![10, 0, 0];
        for _ in 0..100 {
            deep.extend([10, 0, 1, b'a']);
        }
        assert!(parse(&deep).is_err());
    }
}
