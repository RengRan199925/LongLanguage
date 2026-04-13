mod transport;
mod handlers;
mod state;

use transport::LspTransport;
use state::ServerState;

fn main() {
    eprintln!("龙语言 LSP 服务器 v0.1.0 启动");
    let mut transport = LspTransport::stdio();
    let mut state = ServerState::new();

    loop {
        let msg = match transport.read_message() {
            Ok(msg) => msg,
            Err(e) => {
                eprintln!("读取消息失败: {}", e);
                break;
            }
        };

        let response = handlers::handle_message(&mut state, &msg);

        if let Some(resp) = response {
            if let Err(e) = transport.write_message(&resp) {
                eprintln!("发送响应失败: {}", e);
                break;
            }
        }

        if state.shutdown_requested {
            break;
        }
    }

    eprintln!("龙语言 LSP 服务器已关闭");
}
