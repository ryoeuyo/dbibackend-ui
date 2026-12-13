use std::{
    collections::BTreeMap,
    fs::{self, File},
    io::{self, Read, Seek, SeekFrom},
    path::{Path, PathBuf},
};
pub type Catalog = BTreeMap<String, PathBuf>;
pub fn scan(dir: &Path) -> io::Result<Catalog> {
    let mut files = Catalog::new();
    let mut dirs = vec![dir.to_owned()];
    while let Some(dir) = dirs.pop() {
        for item in fs::read_dir(dir)? {
            let item = item?;
            let ty = item.file_type()?;
            let path = item.path();
            if ty.is_dir() {
                dirs.push(path);
                continue;
            }
            if !ty.is_file() {
                continue;
            }
            let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
                continue;
            };
            if name.contains(['\n', '\r'])
                || !matches!(
                    path.extension()
                        .and_then(|x| x.to_str())
                        .unwrap_or("")
                        .to_ascii_lowercase()
                        .as_str(),
                    "xci" | "nsp" | "nsz"
                )
            {
                continue;
            }
            if files.insert(name.to_owned(), path.clone()).is_some() {
                return Err(io::Error::other(format!("Duplicate filename: {name}")));
            }
        }
    }
    Ok(files)
}

pub trait Transport {
    fn receive(&mut self, buf: &mut [u8]) -> io::Result<()>;
    fn send(&mut self, buf: &[u8]) -> io::Result<()>;
}

const EXIT: u32 = 0;
const RANGE: u32 = 2;
const LIST: u32 = 3;
const RESPONSE: u32 = 1;
const ACK: u32 = 2;

fn header(kind: u32, id: u32, size: u32) -> [u8; 16] {
    let mut bytes = *b"DBI0............";
    for (chunk, value) in bytes[4..].chunks_exact_mut(4).zip([kind, id, size]) {
        chunk.copy_from_slice(&value.to_le_bytes());
    }
    bytes
}
fn number(bytes: &[u8]) -> u32 {
    u32::from_le_bytes(bytes[..4].try_into().unwrap())
}
fn invalid() -> io::Error {
    io::Error::other("Invalid DBI request")
}
fn read_header(io: &mut impl Transport, kind: u32) -> io::Result<(u32, u32)> {
    let mut buf = [0; 16];
    io.receive(&mut buf)?;
    if &buf[..4] != b"DBI0" || number(&buf[4..]) != kind {
        return Err(invalid());
    }
    Ok((number(&buf[8..]), number(&buf[12..])))
}
fn respond(io: &mut impl Transport, id: u32, size: u32) -> io::Result<()> {
    io.send(&header(RESPONSE, id, size))?;
    if read_header(io, ACK)?.0 != id {
        return Err(invalid());
    }
    Ok(())
}

pub fn serve(
    io: &mut impl Transport,
    dir: &Path,
    mut report: impl FnMut(String),
) -> io::Result<()> {
    let mut files = Catalog::new();
    loop {
        let (id, size) = read_header(io, 0)?;
        match id {
            LIST => {
                files = scan(dir)?;
                let mut list = String::new();
                for name in files.keys() {
                    list.push_str(name);
                    list.push('\n')
                }
                report(format!("Sending file list ({} entries)", files.len()));
                respond(io, LIST, list.len().try_into().map_err(|_| invalid())?)?;
                io.send(list.as_bytes())?;
            }
            RANGE => {
                if !(16..=4112).contains(&size) {
                    return Err(invalid());
                }
                io.send(&header(ACK, RANGE, size))?;
                let mut body = vec![0; size as usize];
                io.receive(&mut body)?;
                let len = number(&body);
                let offset = u64::from_le_bytes(body[4..12].try_into().unwrap());
                let name = std::str::from_utf8(&body[16..]).map_err(|_| invalid())?;
                if number(&body[12..]) as usize != name.len() {
                    return Err(invalid());
                }
                let path = files.get(name).ok_or_else(invalid)?;
                if !path.canonicalize()?.starts_with(dir.canonicalize()?) {
                    return Err(invalid());
                }
                let mut file = File::open(path)?;
                if offset.checked_add(len.into()).ok_or_else(invalid)? > file.metadata()?.len() {
                    return Err(invalid());
                }
                file.seek(SeekFrom::Start(offset))?;
                respond(io, RANGE, len)?;
                report(format!("Transferring {name}"));
                let mut left = len as usize;
                let mut buf = vec![0; left.min(1 << 20)];
                while left > 0 {
                    let n = buf.len().min(left);
                    file.read_exact(&mut buf[..n])?;
                    io.send(&buf[..n])?;
                    left -= n;
                }
            }
            _ => return io.send(&header(RESPONSE, EXIT, 0)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;
    #[derive(Default)]
    struct Mock {
        input: VecDeque<Vec<u8>>,
        output: Vec<Vec<u8>>,
    }
    impl Transport for Mock {
        fn receive(&mut self, b: &mut [u8]) -> io::Result<()> {
            b.copy_from_slice(&self.input.pop_front().unwrap());
            Ok(())
        }
        fn send(&mut self, b: &[u8]) -> io::Result<()> {
            self.output.push(b.to_vec());
            Ok(())
        }
    }
    fn session(name: &str, len: u32) -> Mock {
        let mut body = len.to_le_bytes().to_vec();
        body.extend(1u64.to_le_bytes());
        body.extend((name.len() as u32).to_le_bytes());
        body.extend(name.as_bytes());
        Mock {
            input: [
                header(0, LIST, 0).to_vec(),
                header(ACK, LIST, 0).to_vec(),
                header(0, RANGE, body.len() as u32).to_vec(),
                body,
                header(ACK, RANGE, 0).to_vec(),
                header(0, EXIT, 0).to_vec(),
            ]
            .into(),
            output: vec![],
        }
    }
    #[test]
    fn nested_list_and_range() {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir(dir.path().join("sub")).unwrap();
        let mut data = vec![42; 1048578];
        data[0] = 0;
        fs::write(dir.path().join("sub/т.XCI"), &data).unwrap();
        fs::write(dir.path().join("skip.txt"), "").unwrap();
        let mut mock = session("т.XCI", 1048577);
        serve(&mut mock, dir.path(), |_| {}).unwrap();
        assert_eq!(mock.output[1], "т.XCI\n".as_bytes());
        assert_eq!(mock.output[4], data[1..1048577]);
        assert_eq!(mock.output[5], [42]);
        assert_eq!(mock.output[6], header(RESPONSE, EXIT, 0));
    }
    #[test]
    fn reject_unlisted_and_overflow() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("a.nsp"), "ab").unwrap();
        for name in ["../a.nsp", "a.nsp"] {
            let mut mock = session(name, 2);
            assert!(serve(&mut mock, dir.path(), |_| {}).is_err());
            assert_eq!(mock.output.len(), 3);
        }
    }
    #[test]
    fn reject_duplicates() {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir(dir.path().join("sub")).unwrap();
        for name in ["a.nsz", "sub/a.nsz"] {
            fs::write(dir.path().join(name), "").unwrap()
        }
        assert!(scan(dir.path()).is_err())
    }
    #[test]
    fn reject_huge_request() {
        let mut mock = Mock::default();
        mock.input.push_back(header(0, RANGE, u32::MAX).to_vec());
        assert!(serve(&mut mock, Path::new("."), |_| {}).is_err());
        assert!(mock.output.is_empty());
    }
}
