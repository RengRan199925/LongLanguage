use std::io::{self, BufRead, Write, BufReader, Read};

pub struct LspTransport {
    reader: BufReader<Box<dyn Read>>,
    writer: Box<dyn Write>,
}

impl LspTransport {
    pub fn stdio() -> Self {
        LspTransport {
            reader: BufReader::new(Box::new(io::stdin())),
            writer: Box::new(io::stdout()),
        }
    }

    pub fn read_message(&mut self) -> Result<serde_json::Value, String> {
        let mut content_length: usize = 0;

        loop {
            let mut header = String::new();
            self.reader.read_line(&mut header).map_err(|e| e.to_string())?;
            let header = header.trim();

            if header.is_empty() {
                break;
            }

            if let Some(len) = header.strip_prefix("Content-Length: ") {
                content_length = len.trim().parse().map_err(|e: std::num::ParseIntError| e.to_string())?;
            }
        }

        if content_length == 0 {
            return Err("Content-Length 为 0 或未找到".into());
        }

        let mut body = vec![0u8; content_length];
        self.reader.read_exact(&mut body).map_err(|e| e.to_string())?;

        let text = String::from_utf8(body).map_err(|e| e.to_string())?;
        serde_json::from_str(&text).map_err(|e| e.to_string())
    }

    pub fn write_message(&mut self, msg: &serde_json::Value) -> Result<(), String> {
        let body = serde_json::to_string(msg).map_err(|e| e.to_string())?;
        let header = format!("Content-Length: {}\r\n\r\n", body.len());

        self.writer.write_all(header.as_bytes()).map_err(|e| e.to_string())?;
        self.writer.write_all(body.as_bytes()).map_err(|e| e.to_string())?;
        self.writer.flush().map_err(|e| e.to_string())?;
        Ok(())
    }
}
