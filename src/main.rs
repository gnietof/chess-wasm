mod mqtt_client;

use mqtt_client::MqttClient;
use serde::{Deserialize, Serialize};
use std::env;
use wstd::http::{Body, Client, Request};

struct Config {
    mqtt_host: String,
    mqtt_port: u16,
    mqtt_client_id: String,
    mqtt_prefix: String,
    chess_api_url: String,
    chess_depth: u8,
    elo_white: u16,
    elo_black: u16,
}

impl Config {
    fn from_env() -> Self {
        let _ = dotenvy::dotenv();

        Self {
            mqtt_host: env::var("MQTT_HOST").unwrap_or_else(|_| "127.0.0.1".into()),
            mqtt_port: env::var("MQTT_PORT")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(1883),
            mqtt_client_id: env::var("MQTT_CLIENT_ID")
                .unwrap_or_else(|_| "wasm-chess-client".into()),
            mqtt_prefix: env::var("MQTT_PREFIX")
                .unwrap_or_else(|_| "chess/update".into()),
            chess_api_url: env::var("CHESS_API_URL")
                .unwrap_or_else(|_| "http://127.0.0.1:8000/analyze".into()),
            chess_depth: env::var("CHESS_DEPTH")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(12),
            elo_white: get_cli_arg("--elo_white")
                .or_else(|| env::var("ELO_WHITE").ok())
                .and_then(|v| v.parse().ok())
                .unwrap_or(1400),
            elo_black: get_cli_arg("--elo_black")
                .or_else(|| env::var("ELO_BLACK").ok())
                .and_then(|v| v.parse().ok())
                .unwrap_or(1400),
        }
    }
}

fn get_cli_arg(flag: &str) -> Option<String> {
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        if arg == flag {
            return args.next(); // Handles: --key value
        }
        if let Some(val) = arg.strip_prefix(&format!("{flag}=")) {
            return Some(val.to_string()); // Handles: --key=value
        }
    }
    None
}

#[derive(Serialize)]
struct AnalyzeRequest<'a> {
    fen: &'a str,
    depth: u8,
    elo: u16,
}

#[derive(Deserialize)]
struct AnalyzeResponse {
    elo_used: u16,
    best_move: String,
    evaluation_cp: i32,
    next_turn: String,
    new_fen: String,
    is_game_over: bool,
    is_draw: bool,
    winner: Option<String>,
    game_over_reason: Option<String>
}

#[derive(Serialize)]
struct UpdatePayload<'a> {
    fen: &'a str,
    best_move: &'a str,
    turn: &'a str,
    is_game_over: bool,
    is_draw: bool,
    winner: Option<&'a str>,
    game_over_reason: Option<&'a str>
}

#[wstd::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let config = Config::from_env();
    let update_topic = format!("{}/update", config.mqtt_prefix);

    let mut current_fen =
        String::from("rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1");
    let mut current_turn = String::from("white");

    let mut mqtt = MqttClient::connect(&config.mqtt_host, config.mqtt_port, &config.mqtt_client_id).await?;
    println!("Connected to MQTT broker at {}:{}", config.mqtt_host, config.mqtt_port);

    let http_client = Client::new();

    loop {
        let elo = if current_turn == "white" {
            config.elo_white
        } else {
            config.elo_black
        };

        let req_bytes = serde_json::to_vec(&AnalyzeRequest {
            fen: &current_fen,
            depth: config.chess_depth,
            elo,
        })?;

        let req = Request::post(&config.chess_api_url)
            .header("Content-Type", "application/json")
            .body(Body::from(req_bytes))?;

        let res = http_client.send(req).await?;
        if !res.status().is_success() {
            eprintln!("Chess API error: {}", res.status());
            break;
        }

        let mut body = res.into_body();
        let contents = body.contents().await?;
        let data: AnalyzeResponse = serde_json::from_slice(contents)?;        

        println!(
            "{}[{}]: {} -> {}",
            current_turn, data.elo_used, data.best_move, data.evaluation_cp
        );

        current_turn = data.next_turn;
        current_fen = data.new_fen;

        let payload = serde_json::to_vec(&UpdatePayload {
            fen: &current_fen,
            best_move: &data.best_move,
            turn: &current_turn,
            is_game_over: data.is_game_over,
            is_draw: data.is_draw,
            winner: data.winner.as_deref(),
            game_over_reason: data.game_over_reason.as_deref(),
        })?;

        mqtt.publish(&update_topic, &payload).await?;

        if data.is_draw || data.is_game_over {
            if let Some(reason)= &data.game_over_reason {
                println!("Game Over ({})!",reason);
            }
            if let Some(winner)= &data.winner {
                println!("Winner: {}",winner);
            }
            break;
        }

    }

    Ok(())
}
