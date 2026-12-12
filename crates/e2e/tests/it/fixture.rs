use anyhow::{Result, ensure};
use base64::{Engine, engine::general_purpose::STANDARD};
use std::{
    env, fs,
    net::{SocketAddr, TcpListener, TcpStream},
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    time::{Duration, Instant},
};
use tempfile::{TempDir, tempdir};
use uuid::Uuid;

pub struct Process(Child);
impl Drop for Process {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}
impl Process {
    fn spawn(command: &mut Command, address: SocketAddr) -> Result<Self> {
        let mut child = Self(command.stdout(Stdio::null()).spawn()?);
        let start = Instant::now();
        while start.elapsed() < Duration::from_secs(20) {
            ensure!(
                child.0.try_wait()?.is_none(),
                "fixture process ended during startup"
            );
            if TcpStream::connect_timeout(&address, Duration::from_millis(200)).is_ok() {
                return Ok(child);
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        anyhow::bail!("fixture did not bind its port")
    }
}
fn address() -> Result<SocketAddr> {
    Ok(TcpListener::bind("127.0.0.1:0")?.local_addr()?)
}
fn path(path: impl AsRef<Path>) -> Result<PathBuf> {
    let value = path.as_ref();
    if value.exists() {
        return Ok(fs::canonicalize(value)?);
    }
    Ok(fs::canonicalize(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .join(value),
    )?)
}

pub struct Fixture {
    pub origin: String,
    pub credential: String,
    pub store: bochi_ai_record_store::RecordStore,
    pub webdriver: String,
    pub profile: Option<PathBuf>,
    server: axum_server::Handle<SocketAddr>,
    _driver: Option<Process>,
    _root: TempDir,
}
impl Fixture {
    pub async fn start() -> Result<Self> {
        let web = path(env::var("BOCHI_E2E_WEB_ROOT").unwrap_or_else(|_| "dist/bochi".into()))?;
        ensure!(
            web.join("webui_bg.wasm").is_file() && web.join("index.html").is_file(),
            "missing built UI"
        );
        let root = tempdir()?;
        let dir = root.path();
        let addr = address()?;
        let mut master = [0u8; 32];
        master[..16].copy_from_slice(Uuid::new_v4().as_bytes());
        master[16..].copy_from_slice(Uuid::new_v4().as_bytes());
        fs::write(dir.join("master"), STANDARD.encode(master))?;
        let credential = format!("{}{}", Uuid::new_v4().simple(), Uuid::new_v4().simple());
        fs::write(dir.join("token"), &credential)?;
        let certificate =
            rcgen::generate_simple_self_signed(vec!["localhost".into(), "127.0.0.1".into()])?;
        fs::write(dir.join("tls.key"), certificate.key_pair.serialize_pem())?;
        fs::write(dir.join("tls.crt"), certificate.cert.pem())?;
        let origin = format!("https://{addr}");
        let mut cfg = toml::Table::new();
        for (name, value) in [
            ("listen", addr.to_string()),
            ("public_origin", origin.clone()),
            ("database", "gateway.sqlite".into()),
            ("master_key_file", "master".into()),
            ("bootstrap_token_file", "token".into()),
            ("tls_certificate", "tls.crt".into()),
            ("tls_private_key", "tls.key".into()),
            ("web_root", web.to_string_lossy().into_owned()),
        ] {
            cfg.insert(name.to_owned(), toml::Value::String(value));
        }
        fs::write(dir.join("config.toml"), toml::to_string(&cfg)?)?;
        let config = bochi_ai_config::Config::load(&dir.join("config.toml"))?;
        let store =
            bochi_ai_record_store::RecordStore::connect(&dir.join("gateway.sqlite"), &master)
                .await?;
        let server = axum_server::Handle::new();
        let mut task = tokio::spawn(bochi_ai_server::serve(config, server.clone()));
        tokio::select! {
            result = &mut task => {result??; anyhow::bail!("server stopped before binding");}
            listener = tokio::time::timeout(Duration::from_secs(15),server.listening()) =>
                ensure!(listener? == Some(addr), "server failed to bind its HTTPS listener"),
        }
        let (webdriver, driver) = if let Ok(url) = env::var("BOCHI_E2E_WEBDRIVER") {
            (url, None)
        } else {
            let addr = address()?;
            let cmd = env::var("CHROMEDRIVER").unwrap_or_else(|_| "chromedriver".into());
            let driver = Process::spawn(
                Command::new(cmd)
                    .arg(format!("--port={}", addr.port()))
                    .arg("--enable-chrome-logs")
                    .env("CHROME_LOG_FILE", dir.join("chrome-startup.log")),
                addr,
            )?;
            (format!("http://{addr}"), Some(driver))
        };
        let profile = driver.as_ref().map(|_| dir.join("browser-profile"));
        if let Some(path) = &profile {
            fs::create_dir_all(path)?;
        }
        Ok(Self {
            profile,
            origin,
            credential,
            store,
            webdriver,
            _root: root,
            server,
            _driver: driver,
        })
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        self.server.shutdown();
    }
}
