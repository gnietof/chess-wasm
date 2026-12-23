use mqttrs::{decode_slice, encode_slice, Connect, Packet, Protocol, Publish, QosPid};
use wstd::io::{AsyncRead, AsyncWrite};
use wstd::net::TcpStream;

pub struct MqttClient {
    stream: TcpStream,
    buf: [u8; 4096],
}

impl MqttClient {
    pub async fn connect(host: &str, port: u16, client_id: &str) -> Result<Self, Box<dyn std::error::Error>> {
        let addr = format!("{}:{}",host,port);
        println!("MQTT Connecting to: {}",addr);
        let mut stream = TcpStream::connect(addr).await?;
        let mut buf = [0u8; 4096];

        let connect_pkt = Packet::Connect(Connect {
            protocol: Protocol::MQTT311,
            keep_alive: 60,
            client_id,
            clean_session: true,
            last_will: None,
            username: None,
            password: None,
        });

        let len = encode_slice(&connect_pkt, &mut buf)?;
        stream.write_all(&buf[..len]).await?;

        let n = stream.read(&mut buf).await?;
        match decode_slice(&buf[..n])? {
            Some(Packet::Connack(_)) => {
              println!("MQTT Connected!");
              Ok(Self { stream, buf })
            },
            other => Err(format!("Unexpected MQTT broker response: {:?}", other).into()),
        }

    }

    pub async fn publish(
        &mut self,
        topic: &str,
        payload: &[u8],
    ) -> Result<(), Box<dyn std::error::Error>> {
        let pub_pkt = Packet::Publish(Publish {
            dup: false,
            qospid: QosPid::AtMostOnce,
            retain: false,
            topic_name: topic,
            payload,
        });

        let len = encode_slice(&pub_pkt, &mut self.buf)?;
        self.stream.write_all(&self.buf[..len]).await?;
        Ok(())
    }
}
