use crate::{Api, ApiResult, Error};
use axum::{Json, body::Bytes};
use serde_json::Value;
use std::{process::Stdio, time::Duration};
use tokio::{io::AsyncWriteExt, process::Command, sync::Semaphore};

static CAMERA: Semaphore = Semaphore::const_new(2);

// Decode only from stdin. Never persist labels or pass their contents on the command line.
pub async fn recognize(mut api: Api, image: Bytes) -> ApiResult<Json<Value>> {
    api.behavior = rusqlite::TransactionBehavior::Deferred;
    let _ = api.authenticated(|_, user| user.require_admin()).await?;
    if image.is_empty() {
        return Err(Error::bad("请提供面单图片"));
    }
    let _slot = CAMERA
        .try_acquire()
        .map_err(|_| Error::conflict("识别通道忙，请稍后再试"))?;
    let mut child = Command::new("bin/waybill")
        .env_remove("QIDI_ADMIN_PASSWORD")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true)
        .spawn()
        .map_err(|_| {
            Error::bad("未找到本机识别引擎，请在 Mac 上运行 scripts/vision.sh 或使用扫码入库")
        })?;
    let result = tokio::time::timeout(Duration::from_secs(45), async move {
        child.stdin.take().unwrap().write_all(&image).await?;
        child.wait_with_output().await
    })
    .await
    .map_err(|_| Error::bad("图片识别超时，请裁剪面单后重试"))?
    .map_err(|_| Error::bad("无法读取面单，请重新拍照"))?;
    if !result.status.success() {
        return Err(Error::bad("请上传清晰的面单图片"));
    }
    Ok(Json(
        serde_json::from_slice(&result.stdout).map_err(Error::internal)?,
    ))
}

pub fn voice_available() -> bool {
    std::path::Path::new("bin/voice").is_file()
        && std::path::Path::new("local-ai/speech.bin").is_file()
}
static EAR: Semaphore = Semaphore::const_new(1);
pub async fn transcribe(mut api: Api, audio: Bytes) -> ApiResult<Json<Value>> {
    api.behavior = rusqlite::TransactionBehavior::Deferred;
    let _ = api.authenticated(|_, _| Ok(())).await?;
    if !voice_available() {
        return Err(Error::bad("请先运行本地模型安装器"));
    }
    if audio.len() < 8044 || !audio.starts_with(b"RIFF") || &audio[8..12] != b"WAVE" {
        return Err(Error::bad("录音过短或格式不正确，请重新录制"));
    }
    let _guard = EAR
        .try_acquire()
        .map_err(|_| Error::conflict("语音识别繁忙，请稍后重试"))?;
    let mut child=Command::new("bin/voice").env_remove("QIDI_ADMIN_PASSWORD").args(["-m","local-ai/speech.bin","-l","zh","-nt","-np","-t","4","-f","-","-otxt","-of","-","--prompt","以下是普通话简体中文，校园快递驿站，快递，包裹，取件，领取，预约，入库，寄件，货架，超期。"])
        .stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).kill_on_drop(true).spawn().map_err(Error::internal)?;
    let res = tokio::time::timeout(Duration::from_secs(30), async move {
        child.stdin.take().unwrap().write_all(&audio).await?;
        child.wait_with_output().await
    })
    .await
    .map_err(|_| Error::bad("转写超时"))?
    .map_err(Error::internal)?;
    let text = String::from_utf8_lossy(&res.stdout).trim().to_string();
    if !res.status.success() || text.is_empty() {
        return Err(Error::bad("未识别到语音，请重试"));
    }
    Ok(Json(serde_json::json!({"text":text})))
}
