//! Logowanie Microsoft: OAuth2 (Authorization Code + PKCE przez przeglądarkę albo Device Code)
//! → Xbox Live → XSTS → Minecraft Services.
//!
//! Wymaga własnej aplikacji Azure (publiczny klient, włączone „allow public client flows”)
//! i jej `AZURE_CLIENT_ID` (Ustawienia). Uwaga: Mojang wymaga zatwierdzenia nowych
//! aplikacji do korzystania z API Minecraft Services. Refresh token jest zapisywany
//! w `auth.json` w katalogu danych (zwykły plik – bez szyfrowania).

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use base64::engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD};
use base64::Engine;
use sha2::{Digest, Sha256};

use anyhow::{anyhow, bail, Context, Result};
use async_trait::async_trait;
use reqwest::StatusCode;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use super::{AuthProvider, Session};
use super::store::{self, Account, AccountView};

pub const DEVICE_CODE_URL: &str = "https://login.microsoftonline.com/consumers/oauth2/v2.0/devicecode";
/// Domyślny publiczny identyfikator klienta Azure (aplikacja Prism Launcher – otwartoźródłowy
/// launcher; obsługuje Device Code i przekierowanie `http://localhost`). Ustawienie
/// „własny AZURE_CLIENT_ID” jedynie go nadpisuje. Docelowo zarejestruj własną aplikację Azure.
pub const DEFAULT_MS_CLIENT_ID: &str = "c36a9fb6-4f2a-41ff-90bd-ae7cc92031eb";
pub const AUTH_URL: &str = "https://login.microsoftonline.com/consumers/oauth2/v2.0/authorize";
pub const TOKEN_URL: &str = "https://login.microsoftonline.com/consumers/oauth2/v2.0/token";
pub const XBL_URL: &str = "https://user.auth.xboxlive.com/user/authenticate";
pub const XSTS_URL: &str = "https://xsts.auth.xboxlive.com/xsts/authorize";
pub const MC_LOGIN_URL: &str = "https://api.minecraftservices.com/authentication/login_with_xbox";
pub const MC_PROFILE_URL: &str = "https://api.minecraftservices.com/minecraft/profile";
pub const SCOPE: &str = "XboxLive.signin offline_access";

fn default_interval() -> u64 {
    5
}

/// Odpowiedź na żądanie kodu urządzenia – trafia do UI.
#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct DeviceCode {
    pub user_code: String,
    pub device_code: String,
    pub verification_uri: String,
    pub expires_in: u64,
    #[serde(default = "default_interval")]
    pub interval: u64,
}

/// Dane profilu Minecraft pobrane z `minecraft/profile`.
pub struct McProfile {
    pub token: String,
    pub name: String,
    pub uuid: String,
    pub skin_url: Option<String>,
    pub skin_variant: Option<String>,
    pub cape_url: Option<String>,
}

struct OAuthTokens {
    access_token: String,
    refresh_token: String,
}

fn tokens_from(v: &Value) -> Option<OAuthTokens> {
    Some(OAuthTokens {
        access_token: v["access_token"].as_str()?.to_string(),
        refresh_token: v["refresh_token"].as_str()?.to_string(),
    })
}

fn dashed(id: &str) -> String {
    if id.len() == 32 {
        format!("{}-{}-{}-{}-{}", &id[0..8], &id[8..12], &id[12..16], &id[16..20], &id[20..])
    } else {
        id.to_string()
    }
}


pub struct BrowserLogin {
    pub url: String,
    listener: TcpListener,
    verifier: String,
    state: String,
    redirect_uri: String,
}

fn random_token(bytes: usize) -> Result<String> {
    let mut buf = vec![0u8; bytes];
    getrandom::fill(&mut buf).map_err(|e| anyhow!("brak losowości systemowej: {e}"))?;
    Ok(URL_SAFE_NO_PAD.encode(buf))
}

fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'+' => out.push(b' '),
            b'%' if i + 2 < b.len() && s.is_char_boundary(i + 1) && s.is_char_boundary(i + 3) => {
                if let Ok(v) = u8::from_str_radix(&s[i + 1..i + 3], 16) {
                    out.push(v);
                    i += 2;
                } else {
                    out.push(b'%');
                }
            }
            c => out.push(c),
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn query_param(query: &str, key: &str) -> Option<String> {
    query.split('&').find_map(|kv| {
        let (k, v) = kv.split_once('=')?;
        (k == key).then(|| percent_decode(v))
    })
}

fn respond(stream: &mut TcpStream, status: &str, title: &str, text: &str) {
    let body = format!(
        "<!doctype html><html><head><meta charset=utf-8><title>Octopus Launcher</title></head>\
         <body style=\"margin:0;height:100vh;display:grid;place-items:center;background:#0b0c0e;color:#eceef2;font-family:system-ui,sans-serif\">\
         <div style=\"text-align:center\"><h1 style=\"color:#e12525\">{title}</h1><p>{text}</p></div></body></html>"
    );
    let _ = write!(
        stream,
        "HTTP/1.1 {status}\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
}

/// Blokująca pętla serwera callbacku; ignoruje niepowiązane żądania (np. favicon).
fn wait_for_code(listener: TcpListener, state: &str, generation: &AtomicU64, my_gen: u64) -> Result<String> {
    listener.set_nonblocking(true)?;
    let deadline = Instant::now() + Duration::from_secs(300);
    loop {
        if generation.load(Ordering::SeqCst) != my_gen {
            bail!("Logowanie anulowano");
        }
        if Instant::now() > deadline {
            bail!("Upłynął czas oczekiwania na logowanie w przeglądarce");
        }
        let mut stream = match listener.accept() {
            Ok((s, _)) => s,
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                std::thread::sleep(Duration::from_millis(100));
                continue;
            }
            Err(e) => return Err(e.into()),
        };
        let _ = stream.set_nonblocking(false);
        let _ = stream.set_read_timeout(Some(Duration::from_secs(3)));
        let mut buf = [0u8; 8192];
        let n = stream.read(&mut buf).unwrap_or(0);
        let req = String::from_utf8_lossy(&buf[..n]).into_owned();
        let target = req.lines().next().and_then(|l| l.split_whitespace().nth(1)).unwrap_or("/");
        let query = target.split_once('?').map(|x| x.1).unwrap_or("");
        let code = query_param(query, "code");
        let error = query_param(query, "error");
        if code.is_none() && error.is_none() {
            respond(&mut stream, "404 Not Found", "404", "");
            continue;
        }
        if query_param(query, "state").as_deref() != Some(state) {
            respond(&mut stream, "400 Bad Request", "Błąd / Error", "Niezgodny parametr state. / State mismatch.");
            bail!("Niezgodny parametr state – logowanie przerwane");
        }
        if let Some(e) = error {
            let desc = query_param(query, "error_description").unwrap_or_default();
            respond(&mut stream, "200 OK", "Błąd logowania / Sign-in failed", "Możesz zamknąć tę kartę. / You can close this tab.");
            bail!("Microsoft: {e} {desc}");
        }
        respond(
            &mut stream,
            "200 OK",
            "Octopus Launcher",
            "Zalogowano – możesz zamknąć tę kartę i wrócić do launchera.<br>Signed in – you can close this tab and return to the launcher.",
        );
        return code.ok_or_else(|| anyhow!("Brak kodu autoryzacji w odpowiedzi"));
    }
}

/// Pobiera teksturę skina i zwraca ją jako data URL (do wycięcia głowy w UI bez problemów z CORS).
pub async fn skin_data_url(http: &reqwest::Client, url: &str) -> Result<String> {
    if !url.starts_with("https://textures.minecraft.net/") {
        bail!("Niedozwolony adres skina");
    }
    const MAX_SKIN: usize = 1024 * 1024;
    let mut resp = http.get(url).send().await?.error_for_status()?;
    if resp.content_length().is_some_and(|l| l > MAX_SKIN as u64) {
        bail!("Plik skina jest zbyt duży");
    }
    let mut bytes = Vec::new();
    while let Some(c) = resp.chunk().await? {
        bytes.extend_from_slice(&c);
        if bytes.len() > MAX_SKIN {
            bail!("Plik skina jest zbyt duży");
        }
    }
    Ok(format!("data:image/png;base64,{}", STANDARD.encode(bytes)))
}

pub struct MicrosoftAuth {
    http: reqwest::Client,
    client_id: String,
    /// Konto, które odświeża `login()` (start gry).
    account_id: Option<String>,
}

impl MicrosoftAuth {
    pub fn new(http: reqwest::Client, client_id: &str) -> Result<Self> {
        let client_id = client_id.trim();
        let client_id = if client_id.is_empty() { DEFAULT_MS_CLIENT_ID } else { client_id };
        Ok(Self { http, client_id: client_id.to_string(), account_id: None })
    }

    pub fn for_account(mut self, id: &str) -> Self {
        self.account_id = Some(id.to_string());
        self
    }

    /// Krok 1: prosi o kod urządzenia (do wyświetlenia użytkownikowi).
    pub async fn request_device_code(&self) -> Result<DeviceCode> {
        let resp = self
            .http
            .post(DEVICE_CODE_URL)
            .form(&[("client_id", self.client_id.as_str()), ("scope", SCOPE)])
            .send()
            .await?;
        let ok = resp.status().is_success();
        let v: Value = resp.json().await?;
        if !ok {
            bail!(
                "Microsoft: {}",
                v["error_description"].as_str().unwrap_or("nie udało się uzyskać kodu urządzenia")
            );
        }
        Ok(serde_json::from_value(v)?)
    }

    async fn token_request(&self, form: &[(&str, &str)]) -> Result<Value> {
        // Błędy typu authorization_pending przychodzą jako HTTP 400 z JSON-em – nie traktujemy ich jako awarii.
        Ok(self.http.post(TOKEN_URL).form(form).send().await?.json().await?)
    }

    /// Krok 2: odpytuje endpoint tokenów, aż użytkownik zatwierdzi kod.
    async fn poll_device_code(&self, dc: &DeviceCode) -> Result<OAuthTokens> {
        let mut interval = dc.interval.max(1);
        let deadline = Instant::now() + Duration::from_secs(dc.expires_in);
        loop {
            tokio::time::sleep(Duration::from_secs(interval)).await;
            if Instant::now() > deadline {
                bail!("Kod urządzenia wygasł – spróbuj ponownie");
            }
            let v = self
                .token_request(&[
                    ("grant_type", "urn:ietf:params:oauth:grant-type:device_code"),
                    ("client_id", self.client_id.as_str()),
                    ("device_code", dc.device_code.as_str()),
                ])
                .await?;
            if let Some(t) = tokens_from(&v) {
                return Ok(t);
            }
            match v["error"].as_str() {
                Some("authorization_pending") => {}
                Some("slow_down") => interval += 5,
                Some(e) => bail!("{e}: {}", v["error_description"].as_str().unwrap_or("")),
                None => bail!("Nieoczekiwana odpowiedź Microsoft"),
            }
        }
    }

    async fn refresh(&self, refresh_token: &str) -> Result<OAuthTokens> {
        let v = self
            .token_request(&[
                ("grant_type", "refresh_token"),
                ("client_id", self.client_id.as_str()),
                ("refresh_token", refresh_token),
                ("scope", SCOPE),
            ])
            .await?;
        tokens_from(&v).ok_or_else(|| {
            anyhow!(
                "Sesja wygasła – zaloguj się ponownie ({})",
                v["error_description"].as_str().unwrap_or("odświeżenie tokenu nie powiodło się")
            )
        })
    }

    async fn post_json(&self, url: &str, body: Value) -> Result<(StatusCode, Value)> {
        let resp = self.http.post(url).header("Accept", "application/json").json(&body).send().await?;
        let status = resp.status();
        let v = resp.json().await.unwrap_or(Value::Null);
        Ok((status, v))
    }

    /// Kroki 3–6: Xbox Live → XSTS → Minecraft Services → profil gracza.
    async fn minecraft_session(&self, ms_access_token: &str) -> Result<McProfile> {
        // Xbox Live
        let (st, xbl) = self
            .post_json(
                XBL_URL,
                json!({
                    "Properties": {
                        "AuthMethod": "RPS",
                        "SiteName": "user.auth.xboxlive.com",
                        "RpsTicket": format!("d={ms_access_token}")
                    },
                    "RelyingParty": "http://auth.xboxlive.com",
                    "TokenType": "JWT"
                }),
            )
            .await?;
        if !st.is_success() {
            bail!("Xbox Live odrzucił logowanie (HTTP {st})");
        }
        let xbl_token = xbl["Token"].as_str().ok_or_else(|| anyhow!("Brak tokenu XBL"))?;
        let uhs = xbl["DisplayClaims"]["xui"][0]["uhs"].as_str().ok_or_else(|| anyhow!("Brak UHS"))?;

        // XSTS
        let (st, xsts) = self
            .post_json(
                XSTS_URL,
                json!({
                    "Properties": { "SandboxId": "RETAIL", "UserTokens": [xbl_token] },
                    "RelyingParty": "rp://api.minecraftservices.com/",
                    "TokenType": "JWT"
                }),
            )
            .await?;
        if !st.is_success() {
            bail!(
                "{}",
                match xsts["XErr"].as_u64() {
                    Some(2148916233) => "To konto Microsoft nie ma konta Xbox – utwórz je na xbox.com".to_string(),
                    Some(2148916235) => "Xbox Live jest niedostępny w twoim kraju".to_string(),
                    Some(2148916238) => "Konto dziecka – wymagane dodanie do rodziny Microsoft".to_string(),
                    Some(e) => format!("XSTS odrzucił logowanie (XErr {e})"),
                    None => format!("XSTS odrzucił logowanie (HTTP {st})"),
                }
            );
        }
        let xsts_token = xsts["Token"].as_str().ok_or_else(|| anyhow!("Brak tokenu XSTS"))?;

        // Minecraft Services
        let (st, mc) = self
            .post_json(MC_LOGIN_URL, json!({ "identityToken": format!("XBL3.0 x={uhs};{xsts_token}") }))
            .await?;
        if !st.is_success() {
            bail!("Minecraft Services odrzuciło logowanie (HTTP {st}) – aplikacja Azure może wymagać zatwierdzenia przez Mojang");
        }
        let mc_token = mc["access_token"].as_str().ok_or_else(|| anyhow!("Brak tokenu Minecraft"))?.to_string();

        // Profil (404 = brak licencji Minecraft Java)
        let resp = self.http.get(MC_PROFILE_URL).bearer_auth(&mc_token).send().await?;
        if resp.status() == StatusCode::NOT_FOUND {
            bail!("To konto nie posiada Minecrafta Java Edition");
        }
        let profile: Value = resp.error_for_status().context("profil Minecraft")?.json().await?;
        let id = profile["id"].as_str().ok_or_else(|| anyhow!("Brak UUID w profilu"))?;
        let name = profile["name"].as_str().ok_or_else(|| anyhow!("Brak nicku w profilu"))?;
        let pick = |key: &str| {
            profile[key]
                .as_array()
                .and_then(|a| a.iter().find(|s| s["state"].as_str() == Some("ACTIVE")).or(a.first()))
                .cloned()
        };
        let skin = pick("skins");
        let cape = pick("capes");
        Ok(McProfile {
            token: mc_token,
            name: name.to_string(),
            uuid: dashed(id),
            skin_url: skin.as_ref().and_then(|s| s["url"].as_str()).map(String::from),
            skin_variant: skin.as_ref().and_then(|s| s["variant"].as_str()).map(|v| v.to_lowercase()),
            cape_url: cape.as_ref().and_then(|s| s["url"].as_str()).map(String::from),
        })
    }

    /// Kończy łańcuch logowania i zapisuje konto (nowe lub zaktualizowane) w magazynie.
    async fn finish(&self, tokens: OAuthTokens, make_active: bool) -> Result<(Session, AccountView)> {
        let p = self.minecraft_session(&tokens.access_token).await?;
        // historia nicków i skinów (błąd sieci nie może zablokować logowania)
        let _ = crate::history::record(&self.http, &p.uuid, &p.name, p.skin_url.as_deref(), p.skin_variant.as_deref()).await;
        let view = store::upsert(
            Account {
                id: format!("ms-{}", p.uuid),
                kind: "microsoft".into(),
                username: p.name.clone(),
                uuid: p.uuid.clone(),
                refresh_token: Some(tokens.refresh_token),
                skin_url: p.skin_url,
                skin_variant: p.skin_variant,
                cape_url: p.cape_url,
            },
            make_active,
        )?;
        Ok((Session { username: p.name, uuid: p.uuid, access_token: p.token, user_type: "msa".into() }, view))
    }

    /// Odświeża token zapisanego konta i zwraca świeży token Minecraft + zaktualizowane dane profilu.
    pub async fn refresh_account(&self, id: &str, make_active: bool) -> Result<(Session, AccountView)> {
        let acc = store::get(id)?;
        let rt = acc.refresh_token.ok_or_else(|| anyhow!("To nie jest konto Microsoft"))?;
        let tokens = self.refresh(&rt).await?;
        self.finish(tokens, make_active).await
    }

    /// Wysyła skina przez oficjalne API Mojang (multipart: `variant` + `file`).
    pub async fn upload_skin(&self, id: &str, variant: &str, png: Vec<u8>) -> Result<AccountView> {
        let acc = store::get(id)?;
        let rt = acc.refresh_token.ok_or_else(|| anyhow!("Skina można zastosować tylko na koncie Microsoft"))?;
        let tokens = self.refresh(&rt).await?;
        let p = self.minecraft_session(&tokens.access_token).await?;
        let form = reqwest::multipart::Form::new().text("variant", if variant == "slim" { "slim" } else { "classic" }).part(
            "file",
            reqwest::multipart::Part::bytes(png).file_name("skin.png").mime_str("image/png")?,
        );
        let resp = self
            .http
            .post("https://api.minecraftservices.com/minecraft/profile/skins")
            .bearer_auth(&p.token)
            .multipart(form)
            .send()
            .await?;
        if !resp.status().is_success() {
            let status = resp.status();
            let body: Value = resp.json().await.unwrap_or(Value::Null);
            bail!(
                "Mojang odrzucił skina (HTTP {status}): {}",
                body["errorMessage"].as_str().or(body["error"].as_str()).unwrap_or("nieznany błąd")
            );
        }
        // świeże dane profilu (nowy URL skina) + zapis nowego refresh tokenu
        let (_, view) = self.finish(tokens, false).await?;
        Ok(view)
    }

    /// Logowanie przez przeglądarkę: przygotowuje lokalny serwer callbacku (127.0.0.1)
    /// i adres strony logowania Microsoft (Authorization Code + PKCE).
    pub fn prepare_browser_login(&self) -> Result<BrowserLogin> {
        let listener = TcpListener::bind(("127.0.0.1", 0)).context("nie udało się uruchomić lokalnego serwera callbacku")?;
        let port = listener.local_addr()?.port();
        let redirect_uri = format!("http://localhost:{port}");
        let verifier = random_token(32)?;
        let challenge = URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()));
        let state = random_token(16)?;
        let url = reqwest::Url::parse_with_params(
            AUTH_URL,
            &[
                ("client_id", self.client_id.as_str()),
                ("response_type", "code"),
                ("redirect_uri", redirect_uri.as_str()),
                ("scope", SCOPE),
                ("code_challenge", challenge.as_str()),
                ("code_challenge_method", "S256"),
                ("state", state.as_str()),
                ("prompt", "select_account"),
            ],
        )?
        .to_string();
        Ok(BrowserLogin { url, listener, verifier, state, redirect_uri })
    }

    /// Czeka na przekierowanie z przeglądarki (do 5 min), wymienia kod na tokeny
    /// i kończy łańcuch Xbox → XSTS → Minecraft. `generation` pozwala anulować oczekiwanie.
    pub async fn complete_browser_login(
        &self,
        login: BrowserLogin,
        generation: Arc<AtomicU64>,
        my_gen: u64,
    ) -> Result<Session> {
        let BrowserLogin { listener, verifier, state, redirect_uri, .. } = login;
        let code = tauri::async_runtime::spawn_blocking(move || wait_for_code(listener, &state, &generation, my_gen))
            .await
            .map_err(|e| anyhow!("{e}"))??;
        let v = self
            .token_request(&[
                ("grant_type", "authorization_code"),
                ("client_id", self.client_id.as_str()),
                ("code", code.as_str()),
                ("redirect_uri", redirect_uri.as_str()),
                ("code_verifier", verifier.as_str()),
                ("scope", SCOPE),
            ])
            .await?;
        let tokens = tokens_from(&v).ok_or_else(|| {
            anyhow!("Microsoft: {}", v["error_description"].as_str().unwrap_or("wymiana kodu na token nie powiodła się"))
        })?;
        Ok(self.finish(tokens, true).await?.0)
    }

    /// Pełne logowanie interaktywne po otrzymaniu kodu urządzenia.
    pub async fn complete_device_login(&self, dc: &DeviceCode) -> Result<Session> {
        let tokens = self.poll_device_code(dc).await?;
        Ok(self.finish(tokens, true).await?.0)
    }
}

#[async_trait]
impl AuthProvider for MicrosoftAuth {
    fn id(&self) -> &'static str {
        "microsoft"
    }

    /// Logowanie bez interakcji: odświeża token konta wskazanego w `for_account`.
    async fn login(&self) -> Result<Session> {
        let id = self.account_id.as_deref().ok_or_else(|| anyhow!("Nie wybrano konta Microsoft"))?;
        Ok(self.refresh_account(id, false).await?.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_query() {
        assert_eq!(percent_decode("a%20b+c%2F"), "a b c/");
        assert_eq!(query_param("code=M.C5%2Bx&state=abc", "code").as_deref(), Some("M.C5+x"));
        assert_eq!(percent_decode("100%"), "100%");
    }

    #[test]
    fn builds_auth_url_with_pkce() {
        let ms = MicrosoftAuth::new(reqwest::Client::new(), "abc-123").unwrap();
        let l = ms.prepare_browser_login().unwrap();
        assert!(l.url.starts_with("https://login.microsoftonline.com/consumers/oauth2/v2.0/authorize?"));
        assert!(l.url.contains("code_challenge_method=S256") && l.url.contains("redirect_uri=http%3A%2F%2Flocalhost%3A"));
    }

    #[test]
    fn callback_server_returns_code() {
        let ms = MicrosoftAuth::new(reqwest::Client::new(), "abc").unwrap();
        let l = ms.prepare_browser_login().unwrap();
        let port = l.listener.local_addr().unwrap().port();
        let state = l.state.clone();
        let gen = Arc::new(AtomicU64::new(1));
        let t = std::thread::spawn(move || {
            let mut favicon = TcpStream::connect(("127.0.0.1", port)).unwrap();
            favicon.write_all(b"GET /favicon.ico HTTP/1.1\r\n\r\n").unwrap();
            let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
            write!(s, "GET /?code=XYZ&state={state} HTTP/1.1\r\nHost: localhost\r\n\r\n").unwrap();
            let mut out = String::new();
            s.read_to_string(&mut out).unwrap();
            out
        });
        let code = wait_for_code(l.listener, &l.state, &gen, 1).unwrap();
        assert_eq!(code, "XYZ");
        assert!(t.join().unwrap().contains("200 OK"));
    }
}
