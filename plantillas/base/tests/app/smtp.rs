//! Servidor SMTP mínimo: los tests envían correos de verdad y los leen aquí.

use std::time::Duration;

use tokio::{
    io::{AsyncBufReadExt, AsyncWriteExt, BufReader},
    net::{TcpListener, TcpStream},
    sync::mpsc,
};

pub struct Inbox {
    pub url: String,
    mails: mpsc::UnboundedReceiver<String>,
}

impl Inbox {
    pub async fn start() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("smtp://{}", listener.local_addr().unwrap());
        let (sender, mails) = mpsc::unbounded_channel();
        tokio::spawn(async move {
            while let Ok((stream, _)) = listener.accept().await {
                tokio::spawn(receive(stream, sender.clone()));
            }
        });
        Self { url, mails }
    }

    pub async fn next(&mut self) -> String {
        tokio::time::timeout(Duration::from_secs(10), self.mails.recv())
            .await
            .expect("no llegó ningún correo")
            .unwrap()
    }

    /// El del enlace de recuperación.
    pub fn token(mail: &str) -> String {
        let (_, rest) = mail
            .split_once("https://app.test/reset?token=")
            .unwrap_or_else(|| panic!("sin enlace: {mail}"));
        rest.chars().take_while(char::is_ascii_hexdigit).collect()
    }
}

async fn receive(stream: TcpStream, sender: mpsc::UnboundedSender<String>) -> std::io::Result<()> {
    let mut stream = BufReader::new(stream);
    stream.write_all(b"220 test\r\n").await?;
    let mut line = String::new();
    while stream.read_line(&mut line).await? > 0 {
        let reply = match line.trim_end() {
            "DATA" => {
                stream.write_all(b"354 ok\r\n").await?;
                let mut mail = String::new();
                while !mail.ends_with("\r\n.\r\n") && stream.read_line(&mut mail).await? > 0 {}
                // Deshace «quoted-printable»: líneas cortadas y signos «=».
                sender
                    .send(mail.replace("=\r\n", "").replace("=3D", "="))
                    .ok();
                "250 ok\r\n"
            }
            "QUIT" => "221 ok\r\n",
            _ => "250 ok\r\n",
        };
        stream.write_all(reply.as_bytes()).await?;
        line.clear();
    }
    Ok(())
}
