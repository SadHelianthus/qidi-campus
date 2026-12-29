use std::{env, path::PathBuf};
use tokio::net::TcpListener;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut port = 8787_u16;
    let mut db = None;
    let mut lan: Option<std::net::Ipv4Addr> = None;
    let mut demo = true;
    let mut args = env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--port" => port = args.next().ok_or("请指定端口号")?.parse()?,
            "--db" => db = Some(PathBuf::from(args.next().ok_or("请指定数据库路径")?)),
            "--lan" => lan = Some(args.next().ok_or("请指定本机局域网 IPv4")?.parse()?),
            "--no-demo" => demo = false,
            "--help" | "-h" => {
                println!(
                    "qidi [--port 8787] [--db .data/qidi.sqlite3] [--no-demo] [--lan 192.168.1.10]"
                );
                return Ok(());
            }
            _ => return Err(format!("未知参数 {arg}").into()),
        }
    }

    let db = db.unwrap_or_else(|| {
        PathBuf::from(if demo {
            ".data/qidi.sqlite3"
        } else {
            ".data/private.sqlite3"
        })
    });
    if let Some(ip) = lan {
        if demo || !(ip.is_private() || ip.is_loopback()) || port == 0 {
            return Err("请使用 --no-demo 和私有 IPv4 地址以及非零端口".into());
        }
        use rustls as _; // Enable the single TLS provider configured in Cargo.toml.
        let config = axum_server::tls_rustls::RustlsConfig::from_pem_file(
            env::var("QIDI_CERT").unwrap_or_else(|_| ".data/lan.crt".into()),
            env::var("QIDI_KEY").unwrap_or_else(|_| ".data/lan.key".into()),
        )
        .await?;
        let addr = std::net::SocketAddr::from((ip, port));
        let listener = std::net::TcpListener::bind(addr)?;
        listener.set_nonblocking(true)?;
        let app = qidi::configured(db.clone(), false, Some(addr))?;
        qidi::schedule(db);
        println!("栖递手机联动 https://{addr} ，按 Ctrl+C 停止");
        tokio::select! {
            result=axum_server::from_tcp_rustls(listener,config)?.serve(app.into_make_service())=>result?,
            _=tokio::signal::ctrl_c()=>{}
        }
        return Ok(());
    }
    let listener = TcpListener::bind(("127.0.0.1", port)).await?;
    let app = qidi::app(db.clone(), demo)?;
    qidi::schedule(db);
    println!(
        "栖递已启动 http://{} ，按 Ctrl+C 停止",
        listener.local_addr()?
    );
    // Bound the drain time because a dashboard can keep an event stream open indefinitely.
    let (stop, shutdown) = tokio::sync::oneshot::channel();
    let server = axum::serve(listener, app)
        .with_graceful_shutdown(async {
            let _ = shutdown.await;
        })
        .into_future();
    tokio::pin!(server);
    tokio::select! {
        result = &mut server => result?,
        _ = tokio::signal::ctrl_c() => {
            let _ = stop.send(());
            if let Ok(result) = tokio::time::timeout(std::time::Duration::from_secs(2), server).await {
                result?;
            }
        }
    }
    Ok(())
}
