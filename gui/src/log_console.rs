use std::{io::{ErrorKind, LineWriter, Write}, str, sync::mpsc::{self, Receiver, SyncSender}};


pub struct MessageSenderLog {
    pub sender: SyncSender<String>,
}
impl MessageSenderLog {
    pub fn new_linewriter_wrapped() -> (LineWriter<Self>, Receiver<String>) {
        let (tx, rx) = mpsc::sync_channel::<String>(10000);
        return (LineWriter::new(Self{ sender: tx }), rx);
    }
}

impl Write for MessageSenderLog {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        let line = str::from_utf8(buf);
        match line {
            Ok(v) => {
                self.sender.send(v.to_string()).unwrap();
                return Ok(buf.len());
            },
            Err(x) => return Err(std::io::Error::new(ErrorKind::InvalidData, x)),
        }
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}