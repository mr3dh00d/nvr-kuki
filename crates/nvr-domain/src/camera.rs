//! Tipos de cámara: contraseña opaca, credenciales y URIs RTSP.

/// Contraseña opaca; nunca se muestra en claro.
#[derive(Clone)]
pub struct Password(String);

impl std::fmt::Debug for Password {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(self, f)
    }
}

impl Password {
    pub fn new(plain: &str) -> Self {
        Password(plain.to_string())
    }

    /// Texto en claro; solo para autenticar contra la cámara.
    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Display for Password {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("***")
    }
}

/// Usuario y contraseña de una cámara.
#[derive(Clone)]
pub struct Credentials {
    username: String,
    password: Password,
}

/// Motivo por el que unas credenciales no son válidas.
#[derive(Debug, PartialEq, Eq)]
pub enum CredentialsError {
    EmptyUsername,
}

impl Credentials {
    pub fn username(&self) -> &str {
        &self.username
    }

    pub fn password(&self) -> &Password {
        &self.password
    }

    pub fn new(username: &str, password: &str) -> Result<Self, CredentialsError> {
        if username.is_empty() {
            return Err(CredentialsError::EmptyUsername);
        }
        Ok(Credentials {
            username: username.to_string(),
            password: Password::new(password),
        })
    }
}

impl std::fmt::Debug for Credentials {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "Credentials {{ username: {:?}, password: {:?} }}",
            self.username, self.password
        )
    }
}

/// Identificador estable de un dispositivo (clave de deduplicación).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct DeviceId(pub String);

/// Motivo por el que una URI RTSP no es válida.
#[derive(Debug, PartialEq, Eq)]
pub enum RtspUriError {
    EmbeddedCredentials,
}

/// URI `rtsp://host[:puerto]/ruta` sin credenciales incrustadas.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RtspUri(String);

impl RtspUri {
    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub fn parse(text: &str) -> Result<Self, RtspUriError> {
        let after_scheme = text.split_once("://").map_or(text, |(_, rest)| rest);
        let authority = after_scheme.split('/').next().unwrap_or("");
        if authority.contains('@') {
            return Err(RtspUriError::EmbeddedCredentials);
        }
        Ok(RtspUri(text.to_string()))
    }
}

/// Motivo por el que un nombre de cámara no es válido.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NameError {
    Empty,
    TooLong,
    LineBreak,
}

/// Largo máximo del nombre de una cámara.
const MAX_NAME_CHARS: usize = 60;

/// Nombre que el usuario le da a una cámara: 1 a 60 caracteres, sin saltos de línea.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CameraName(String);

impl CameraName {
    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub fn parse(text: &str) -> Result<Self, NameError> {
        if text.is_empty() {
            return Err(NameError::Empty);
        }
        if text.contains(['\n', '\r']) {
            return Err(NameError::LineBreak);
        }
        if text.chars().count() > MAX_NAME_CHARS {
            return Err(NameError::TooLong);
        }
        Ok(CameraName(text.to_string()))
    }
}

/// Códec de video de una cámara; H.264 y H.265 se muestran (research R5).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Codec {
    H264,
    H265,
    Unsupported(String),
}

/// Streams elegidos: `grid` (menor resolución) y `full` (mayor), sin credenciales en la URI.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StreamSelection {
    pub grid_uri: RtspUri,
    pub full_uri: RtspUri,
    pub codec: Codec,
}

/// Cámara guardada en el almacén.
#[derive(Debug, Clone)]
pub struct SavedCamera {
    pub device_id: DeviceId,
    pub name: CameraName,
    pub service_url: String,
    pub credentials: Credentials,
    pub streams: StreamSelection,
    /// La contraseña no se pudo descifrar: hay que pedirla de nuevo.
    pub auth_failed: bool,
    /// Campos desconocidos del archivo, conservados al guardar.
    pub extra: serde_json::Map<String, serde_json::Value>,
}

#[cfg(test)]
mod tests {
    use super::*;

    const SECRET: &str = "s3creta-Ñ";

    #[test]
    fn password_debug_is_redacted() {
        let shown = format!("{:?}", Password::new(SECRET));
        assert_eq!(shown, "***");
    }

    #[test]
    fn password_display_is_redacted() {
        let shown = Password::new(SECRET).to_string();
        assert_eq!(shown, "***");
    }

    #[test]
    fn credentials_debug_shows_user_but_not_password() {
        let shown = format!("{:?}", Credentials::new("admin", SECRET).unwrap());
        assert!(shown.contains("admin"));
        assert!(!shown.contains(SECRET));
    }

    #[test]
    fn credentials_reject_empty_username() {
        let result = Credentials::new("", SECRET);
        assert_eq!(result.err(), Some(CredentialsError::EmptyUsername));
    }

    #[test]
    fn credentials_accept_unicode_username_and_empty_password() {
        let creds = Credentials::new("niño-ü", "").unwrap();
        assert_eq!(creds.username(), "niño-ü");
        assert_eq!(creds.password().expose(), "");
    }

    #[test]
    fn rtsp_uri_rejects_embedded_credentials() {
        for text in [
            "rtsp://admin:clave@192.168.1.5:554/stream1",
            "rtsp://admin@192.168.1.5:554/stream1",
        ] {
            assert_eq!(
                RtspUri::parse(text),
                Err(RtspUriError::EmbeddedCredentials),
                "{text}"
            );
        }
    }

    #[test]
    fn rtsp_uri_accepts_host_port_and_path_without_credentials() {
        let text = "rtsp://192.168.1.5:554/stream1";
        let uri = RtspUri::parse(text).unwrap();
        assert_eq!(uri.as_str(), text);
    }

    #[test]
    fn password_expose_returns_original_text() {
        assert_eq!(Password::new(SECRET).expose(), SECRET);
    }

    #[test]
    fn name_accepts_one_character_and_rejects_empty() {
        assert_eq!(CameraName::parse("A"), Ok(CameraName("A".to_string())));
        assert_eq!(CameraName::parse(""), Err(NameError::Empty));
    }

    #[test]
    fn name_accepts_sixty_characters_and_rejects_sixty_one() {
        let sixty = "ñ".repeat(60);
        assert_eq!(CameraName::parse(&sixty), Ok(CameraName(sixty.clone())));
        assert_eq!(
            CameraName::parse(&format!("{sixty}ñ")),
            Err(NameError::TooLong)
        );
    }

    #[test]
    fn name_with_a_line_break_is_rejected() {
        for text in ["Sala\nPrincipal", "Sala\rPrincipal"] {
            assert_eq!(
                CameraName::parse(text),
                Err(NameError::LineBreak),
                "{text:?}"
            );
        }
    }
}
