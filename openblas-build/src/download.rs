use anyhow::{anyhow, ensure, Result};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::time::Duration;
use ureq::{
    config::Config,
    tls::{TlsConfig, TlsProvider},
};

#[cfg(not(any(feature = "rustls", feature = "native-tls")))]
compile_error!("openblas-build requires the `rustls` or `native-tls` feature to be enabled");

const OPENBLAS_VERSION: &str = "0.3.32";
const OPENBLAS_SHA256: &str = "f8a1138e01fddca9e4c29f9684fd570ba39dedc9ca76055e1425d5d4b1a4a766";

fn github_source_url() -> String {
    format!(
        "https://github.com/OpenMathLib/OpenBLAS/releases/download/v{}/OpenBLAS-{}.tar.gz",
        OPENBLAS_VERSION, OPENBLAS_VERSION
    )
}

pub fn openblas_source_url() -> String {
    format!("https://gh-proxy.org/{}", github_source_url())
}

fn fetch_archive(url: &str) -> Result<Vec<u8>> {
    let bytes = get_agent()
        .get(url)
        .call()?
        .body_mut()
        .with_config()
        .limit(64 * 1024 * 1024)
        .read_to_vec()?;
    // 校验通过后再解压，避免代理返回的错误页面或残缺文件污染构建缓存。
    ensure!(
        format!("{:x}", Sha256::digest(&bytes)) == OPENBLAS_SHA256,
        "OpenBLAS {} SHA-256 校验失败 ({})",
        OPENBLAS_VERSION,
        url
    );
    Ok(bytes)
}

pub fn download(out_dir: &Path) -> Result<PathBuf> {
    let dest = out_dir.join(format!("OpenBLAS-{}", OPENBLAS_VERSION));
    if !dest.exists() {
        let buf = fetch_archive(&openblas_source_url()).or_else(|proxy_error| {
            fetch_archive(&github_source_url())
                .map_err(|error| anyhow!("gh-proxy.org 下载失败 ({proxy_error})，GitHub 直连失败 ({error})"))
        })?;
        let gz_stream = flate2::read::GzDecoder::new(buf.as_slice());
        let mut ar = tar::Archive::new(gz_stream);
        ar.unpack(out_dir)?;
        assert!(dest.exists());
    }
    Ok(dest)
}

fn get_agent() -> ureq::Agent {
    #[cfg(feature = "native-tls")]
    let provider = TlsProvider::NativeTls;
    #[cfg(all(feature = "rustls", not(feature = "native-tls")))]
    let provider = TlsProvider::Rustls;

    Config::builder()
        .timeout_connect(Some(Duration::from_secs(10)))
        .timeout_global(Some(Duration::from_secs(180)))
        .tls_config(TlsConfig::builder().provider(provider).build())
        .build()
        .new_agent()
}
