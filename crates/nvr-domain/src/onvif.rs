//! Cliente ONVIF mínimo: `UsernameToken`, sobres SOAP y selección de perfiles (contracts/onvif-usage.md §2).

use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use sha1::{Digest, Sha1};

use crate::camera::{Codec, Credentials, RtspUri, StreamSelection};
use std::time::Duration;

use crate::ports::{CameraError, Clock, HttpResponse, NetError, Rng, SoapTransport};
use quick_xml::events::Event;
use quick_xml::reader::Reader;

use crate::discovery::first_lan_service;
use crate::xml::{element_texts, first_text};

/// Tiempo máximo por llamada SOAP (contracts/onvif-usage.md §2).
const CALL_TIMEOUT: Duration = Duration::from_secs(5);

const NAMESPACES: &str = concat!(
    r#"xmlns:s="http://www.w3.org/2003/05/soap-envelope" "#,
    r#"xmlns:wsse="http://docs.oasis-open.org/wss/2004/01/oasis-200401-wss-wssecurity-secext-1.0.xsd" "#,
    r#"xmlns:wsu="http://docs.oasis-open.org/wss/2004/01/oasis-200401-wss-wssecurity-utility-1.0.xsd" "#,
    r#"xmlns:tds="http://www.onvif.org/ver10/device/wsdl" "#,
    r#"xmlns:trt="http://www.onvif.org/ver10/media/wsdl" "#,
    r#"xmlns:tt="http://www.onvif.org/ver10/schema""#
);

const DIGEST_TYPE: &str = "http://docs.oasis-open.org/wss/2004/01/oasis-200401-wss-username-token-profile-1.0#PasswordDigest";
const BASE64_TYPE: &str = "http://docs.oasis-open.org/wss/2004/01/oasis-200401-wss-soap-message-security-1.0#Base64Binary";

fn xml_escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// Cabecera `UsernameToken` con digest; la contraseña nunca viaja.
fn security_header(creds: &Credentials, nonce_b64: &str, created: &str) -> String {
    format!(
        "<s:Header><wsse:Security><wsse:UsernameToken><wsse:Username>{}</wsse:Username>\
         <wsse:Password Type=\"{DIGEST_TYPE}\">{}</wsse:Password>\
         <wsse:Nonce EncodingType=\"{BASE64_TYPE}\">{nonce_b64}</wsse:Nonce>\
         <wsu:Created>{created}</wsu:Created></wsse:UsernameToken></wsse:Security></s:Header>",
        xml_escape(creds.username()),
        password_digest(nonce_b64, created, creds.password().expose()),
    )
}

fn envelope(header: &str, body: &str) -> String {
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?><s:Envelope {NAMESPACES}>{header}<s:Body>{body}</s:Body></s:Envelope>"
    )
}

/// Nonce de 16 bytes del `Rng`, en base64.
fn new_nonce(rng: &mut dyn Rng) -> String {
    let mut bytes = rng.next_u64().to_be_bytes().to_vec();
    bytes.extend(rng.next_u64().to_be_bytes());
    STANDARD.encode(bytes)
}

/// Valida las credenciales contra la cámara y elige sus streams.
pub fn inspect_camera(
    soap: &dyn SoapTransport,
    clock: &dyn Clock,
    rng: &mut dyn Rng,
    service_url: &str,
    creds: &Credentials,
) -> Result<StreamSelection, CameraError> {
    let time_request = envelope("", "<tds:GetSystemDateAndTime/>");
    let offset = interpret_response(soap.post(service_url, &time_request, None, CALL_TIMEOUT))
        .and_then(|xml| clock_offset(&xml, clock.unix_secs()))
        .unwrap_or(0);
    let mut authenticated = |url: &str, body: &str| {
        let created = created_at(clock.unix_secs(), offset);
        let header = security_header(creds, &new_nonce(rng), &created);
        post_with_digest(soap, rng, creds, url, &envelope(&header, body))
    };
    parse_device_info(&authenticated(service_url, "<tds:GetDeviceInformation/>")?)?;
    let capabilities = authenticated(
        service_url,
        "<tds:GetCapabilities><tds:Category>Media</tds:Category></tds:GetCapabilities>",
    )?;
    let media_url = parse_media_xaddr(&capabilities)
        .and_then(|xaddr| first_lan_service(&xaddr))
        .map_or_else(|| service_url.to_string(), |(url, _)| url);
    let media_url = media_url.as_str();
    let profiles = parse_profiles(&authenticated(media_url, "<trt:GetProfiles/>")?)?;
    let selection = select_profiles(&profiles)?;
    let mut uri_of = |profile: &Profile| {
        let body = format!(
            "<trt:GetStreamUri><trt:StreamSetup><tt:Stream>RTP-Unicast</tt:Stream>\
             <tt:Transport><tt:Protocol>RTSP</tt:Protocol></tt:Transport></trt:StreamSetup>\
             <trt:ProfileToken>{}</trt:ProfileToken></trt:GetStreamUri>",
            xml_escape(&profile.token)
        );
        parse_stream_uri(&authenticated(media_url, &body)?)
    };
    let grid_uri = uri_of(&selection.grid)?;
    let full_uri = if selection.full == selection.grid {
        grid_uri.clone()
    } else {
        uri_of(&selection.full)?
    };
    Ok(StreamSelection {
        grid_uri,
        full_uri,
        codec: selection.grid.codec,
    })
}

/// POST SOAP; ante un 401 con desafío `Digest` se repite una sola vez con `Authorization: Digest`.
fn post_with_digest(
    soap: &dyn SoapTransport,
    rng: &mut dyn Rng,
    creds: &Credentials,
    url: &str,
    body: &str,
) -> Result<String, CameraError> {
    let reply = soap.post(url, body, None, CALL_TIMEOUT);
    let authorization = match &reply {
        Ok(HttpResponse {
            status: 401,
            www_authenticate: Some(challenge),
            ..
        }) => {
            let cnonce = format!("{:016x}", rng.next_u64());
            http_digest_authorization(challenge, creds, "POST", request_target(url), &cnonce)
        }
        _ => None,
    };
    match authorization {
        Some(header) => interpret_response(soap.post(url, body, Some(&header), CALL_TIMEOUT)),
        None => interpret_response(reply),
    }
}

/// Ruta y consulta de una URL (el `uri` del Digest): `http://host:80/a/b?c` -> `/a/b?c`.
fn request_target(url: &str) -> &str {
    let rest = url.split_once("://").map_or(url, |(_, rest)| rest);
    rest.find('/').map_or("/", |start| &rest[start..])
}

/// `XAddr` del servicio Media en `GetCapabilitiesResponse` (el `XAddr` dentro de `Media`).
pub fn parse_media_xaddr(xml: &str) -> Option<String> {
    let mut reader = Reader::from_str(xml);
    let mut stack: Vec<String> = Vec::new();
    loop {
        match reader.read_event().ok()? {
            Event::Start(e) => {
                stack.push(String::from_utf8_lossy(e.local_name().as_ref()).into_owned())
            }
            Event::End(_) => {
                stack.pop();
            }
            Event::Text(t) => {
                let in_media_xaddr = matches!(
                    stack.as_slice(),
                    [.., parent, name] if parent == "Media" && name == "XAddr"
                );
                if in_media_xaddr {
                    return Some(t.unescape().ok()?.trim().to_string());
                }
            }
            Event::Eof => return None,
            _ => {}
        }
    }
}

/// Interpreta la respuesta HTTP de una llamada SOAP: el cuerpo si fue exitosa, o el error de dominio.
pub fn interpret_response(response: Result<HttpResponse, NetError>) -> Result<String, CameraError> {
    match response {
        Ok(reply) if reply.status == 401 || is_not_authorized(&reply.body) => {
            Err(CameraError::CredentialsRejected)
        }
        Err(_) => Err(CameraError::Unreachable),
        Ok(reply) if !(200..300).contains(&reply.status) => Err(CameraError::ProtocolError),
        Ok(reply) => element_texts(&reply.body)
            .map(|_| reply.body.clone())
            .map_err(|_| CameraError::ProtocolError),
    }
}

/// El cuerpo es un fault SOAP `ter:NotAuthorized`.
fn is_not_authorized(body: &str) -> bool {
    element_texts(body)
        .map(|texts| {
            texts
                .iter()
                .any(|(_, text)| text.ends_with(":NotAuthorized"))
        })
        .unwrap_or(false)
}

/// Perfil de video de una cámara.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Profile {
    pub token: String,
    pub codec: Codec,
    pub width: u32,
    pub height: u32,
}

/// Perfiles de `GetProfilesResponse`.
pub fn parse_profiles(xml: &str) -> Result<Vec<Profile>, CameraError> {
    let mut reader = Reader::from_str(xml);
    let mut profiles: Vec<Profile> = Vec::new();
    let mut current: Option<String> = None;
    loop {
        match reader
            .read_event()
            .map_err(|_| CameraError::ProtocolError)?
        {
            Event::Start(e) => {
                let name = String::from_utf8_lossy(e.local_name().as_ref()).into_owned();
                if name == "Profiles" {
                    let token = e
                        .attributes()
                        .flatten()
                        .find(|a| a.key.local_name().as_ref() == b"token")
                        .map(|a| String::from_utf8_lossy(&a.value).into_owned())
                        .unwrap_or_default();
                    profiles.push(Profile {
                        token,
                        codec: Codec::Unsupported(String::new()),
                        width: 0,
                        height: 0,
                    });
                }
                current = Some(name);
            }
            Event::End(_) => current = None,
            Event::Text(t) => {
                let text = t.unescape().map_err(|_| CameraError::ProtocolError)?;
                let text = text.trim();
                if let (Some(profile), Some(name)) = (profiles.last_mut(), current.as_deref()) {
                    match name {
                        "Encoding" if text.eq_ignore_ascii_case("H264") => {
                            profile.codec = Codec::H264
                        }
                        "Encoding"
                            if text.eq_ignore_ascii_case("H265")
                                || text.eq_ignore_ascii_case("HEVC") =>
                        {
                            profile.codec = Codec::H265
                        }
                        "Encoding" => profile.codec = Codec::Unsupported(text.to_string()),
                        "Width" => profile.width = text.parse().unwrap_or(0),
                        "Height" => profile.height = text.parse().unwrap_or(0),
                        _ => {}
                    }
                }
            }
            Event::Eof => break,
            _ => {}
        }
    }
    Ok(profiles)
}

/// Perfiles elegidos: `grid` (menor resolución) y `full` (mayor).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Selection {
    pub grid: Profile,
    pub full: Profile,
}

/// Elige entre los perfiles H.264/H.265 el de menor resolución para la cuadrícula y el de mayor
/// para ampliar.
pub fn select_profiles(profiles: &[Profile]) -> Result<Selection, CameraError> {
    let pixels = |p: &&Profile| u64::from(p.width) * u64::from(p.height);
    let candidates = || {
        profiles
            .iter()
            .filter(|p| matches!(p.codec, Codec::H264 | Codec::H265))
    };
    // A igual resolución gana H.264 (más liviano de decodificar): el empate se rompe con `is_h264`.
    let is_h264 = |p: &&Profile| p.codec == Codec::H264;
    let grid = candidates().min_by_key(|p| (pixels(p), !is_h264(p)));
    let full = candidates().max_by_key(|p| (pixels(p), is_h264(p)));
    match (grid, full) {
        (Some(grid), Some(full)) => Ok(Selection {
            grid: grid.clone(),
            full: full.clone(),
        }),
        _ => Err(CameraError::NoCompatibleStream),
    }
}

/// URI de `GetStreamUriResponse`, sin usuario ni contraseña aunque la cámara los incluya.
pub fn parse_stream_uri(xml: &str) -> Result<RtspUri, CameraError> {
    let texts = element_texts(xml).map_err(|_| CameraError::ProtocolError)?;
    let uri = first_text(&texts, "Uri").ok_or(CameraError::ProtocolError)?;
    RtspUri::parse(&strip_userinfo(uri.trim())).map_err(|_| CameraError::ProtocolError)
}

/// Quita `usuario:contraseña@` de la autoridad de una URI.
fn strip_userinfo(uri: &str) -> String {
    let Some((scheme, rest)) = uri.split_once("://") else {
        return uri.to_string();
    };
    match rest.split_once('/') {
        Some((authority, path)) => format!("{scheme}://{}/{path}", host_of(authority)),
        None => format!("{scheme}://{}", host_of(rest)),
    }
}

/// Autoridad sin `usuario:contraseña@`.
fn host_of(authority: &str) -> &str {
    authority.rsplit('@').next().unwrap_or(authority)
}

/// Modelo y número de serie de una cámara.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeviceInfo {
    pub model: String,
    pub serial: String,
}

/// Datos de `GetDeviceInformationResponse`.
pub fn parse_device_info(xml: &str) -> Result<DeviceInfo, CameraError> {
    let texts = element_texts(xml).map_err(|_| CameraError::ProtocolError)?;
    if !xml.contains("GetDeviceInformationResponse") {
        return Err(CameraError::ProtocolError);
    }
    let text = |name| first_text(&texts, name).unwrap_or_default().to_string();
    Ok(DeviceInfo {
        model: text("Model"),
        serial: text("SerialNumber"),
    })
}

/// Desfase en segundos de la cámara respecto de la hora local, según `GetSystemDateAndTime`.
pub fn clock_offset(response_xml: &str, local_unix_secs: i64) -> Result<i64, CameraError> {
    let texts = element_texts(response_xml).map_err(|_| CameraError::ProtocolError)?;
    let field = |name: &str| {
        first_text(&texts, name)
            .and_then(|text| text.trim().parse::<i64>().ok())
            .ok_or(CameraError::ProtocolError)
    };
    let days = days_from_civil(field("Year")?, field("Month")?, field("Day")?);
    let camera_unix =
        days * SECS_PER_DAY + field("Hour")? * 3600 + field("Minute")? * 60 + field("Second")?;
    Ok(camera_unix - local_unix_secs)
}

/// `Created` del token: hora local (segundos Unix) más el desfase de la cámara, en UTC ISO 8601.
pub fn created_at(local_unix_secs: i64, camera_offset_secs: i64) -> String {
    let instant = local_unix_secs + camera_offset_secs;
    let (year, month, day) = civil_from_days(instant.div_euclid(SECS_PER_DAY));
    let secs = instant.rem_euclid(SECS_PER_DAY);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z",
        secs / 3600,
        secs % 3600 / 60,
        secs % 60
    )
}

const SECS_PER_DAY: i64 = 86_400;

/// Días desde 1970-01-01 de una fecha civil (inversa de `civil_from_days`).
fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let year = year - i64::from(month <= 2);
    let era = year.div_euclid(400);
    let year_of_era = year.rem_euclid(400);
    let month_index = if month > 2 { month - 3 } else { month + 9 };
    let day_of_year = (153 * month_index + 2) / 5 + day - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    era * 146_097 + day_of_era - 719_468
}

/// Fecha civil (año, mes, día) de los días desde 1970-01-01 (algoritmo de Howard Hinnant).
fn civil_from_days(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let day_of_era = z.rem_euclid(146_097);
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_index = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_index + 2) / 5 + 1;
    let month = if month_index < 10 {
        month_index + 3
    } else {
        month_index - 9
    };
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    (year, month, day)
}

/// `PasswordDigest = Base64(SHA1(Nonce + Created + Password))`; el nonce llega en base64.
pub fn password_digest(nonce_b64: &str, created: &str, password: &str) -> String {
    let nonce = STANDARD.decode(nonce_b64).unwrap_or_default();
    let mut hasher = Sha1::new();
    hasher.update(&nonce);
    hasher.update(created.as_bytes());
    hasher.update(password.as_bytes());
    STANDARD.encode(hasher.finalize())
}

/// Cabecera `Authorization: Digest` (RFC 2617/7616) para el desafío `WWW-Authenticate` recibido.
/// `None` si el desafío no incluye `Digest` (HTTP Basic no se usa: enviaría la contraseña en claro).
pub fn http_digest_authorization(
    www_authenticate: &str,
    creds: &Credentials,
    method: &str,
    uri: &str,
    cnonce: &str,
) -> Option<String> {
    let challenges = http_auth::parse_challenges(www_authenticate).ok()?;
    let challenge = challenges
        .iter()
        .find(|c| c.scheme.eq_ignore_ascii_case("digest"))?;
    let mut client = http_auth::DigestClient::try_from(challenge).ok()?;
    client
        .respond_with_testing_cnonce(
            &http_auth::PasswordParams {
                username: creds.username(),
                password: creds.password().expose(),
                uri,
                method,
                body: None,
            },
            cnonce,
        )
        .ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Vector de la especificación WS-Security UsernameToken Profile 1.0.
    const NONCE_B64: &str = "LKqI6G/AikKCQrN0zqZFlg==";
    const CREATED: &str = "2010-09-16T07:50:45Z";
    const PASSWORD: &str = "userpassword";
    const DIGEST: &str = "tuOSpGlFlIXsozq4HFNeeGeFLEI=";

    #[test]
    fn digest_matches_the_known_ws_security_vector() {
        assert_eq!(password_digest(NONCE_B64, CREATED, PASSWORD), DIGEST);
    }

    /// 2024-03-09T14:30:00Z.
    const LOCAL_UNIX: i64 = 1_709_994_600;

    /// Vector de RFC 2617 sección 3.5 ("Mufasa", `qop=auth`).
    #[test]
    fn http_digest_response_matches_the_rfc_2617_vector_and_hides_the_password() {
        let challenge = r#"Digest realm="testrealm@host.com", qop="auth,auth-int", nonce="dcd98b7102dd2f0e8b11d0f600bfb0c093", opaque="5ccc069c403ebaf9f0171e9517f40e41""#;
        let creds = Credentials::new("Mufasa", "Circle Of Life").unwrap();

        let header =
            http_digest_authorization(challenge, &creds, "GET", "/dir/index.html", "0a4f113b")
                .unwrap();

        assert!(header.starts_with("Digest "), "{header}");
        assert!(
            header.contains(r#"response="6629fae49393a05397450978507c4ef1""#),
            "{header}"
        );
        assert!(header.contains(r#"username="Mufasa""#), "{header}");
        assert!(!header.contains("Circle"), "{header}");
    }

    #[test]
    fn created_is_the_local_time_plus_the_camera_offset_in_utc() {
        assert_eq!(created_at(LOCAL_UNIX, 0), "2024-03-09T14:30:00Z");
        assert_eq!(created_at(LOCAL_UNIX, 65), "2024-03-09T14:31:05Z");
        assert_eq!(created_at(LOCAL_UNIX, -30), "2024-03-09T14:29:30Z");
        assert_eq!(
            created_at(LOCAL_UNIX + 9 * 3600 + 30 * 60, 0),
            "2024-03-10T00:00:00Z"
        );
    }

    #[test]
    fn a_password_with_accents_is_digested_as_utf8_bytes() {
        assert_eq!(
            password_digest(NONCE_B64, CREATED, "contraseña-€"),
            "GeAJRfANo0+zXjzBhDIpMoxOmHA="
        );
    }

    const DATE_AND_TIME: &str = r#"<s:Envelope xmlns:s="http://www.w3.org/2003/05/soap-envelope" xmlns:tds="http://www.onvif.org/ver10/device/wsdl" xmlns:tt="http://www.onvif.org/ver10/schema"><s:Body><tds:GetSystemDateAndTimeResponse><tds:SystemDateAndTime><tt:UTCDateTime><tt:Time><tt:Hour>14</tt:Hour><tt:Minute>30</tt:Minute><tt:Second>5</tt:Second></tt:Time><tt:Date><tt:Year>2024</tt:Year><tt:Month>3</tt:Month><tt:Day>9</tt:Day></tt:Date></tt:UTCDateTime></tds:SystemDateAndTime></tds:GetSystemDateAndTimeResponse></s:Body></s:Envelope>"#;

    #[test]
    fn camera_utc_time_becomes_the_offset_from_the_local_clock() {
        assert_eq!(clock_offset(DATE_AND_TIME, LOCAL_UNIX), Ok(5));
        assert_eq!(clock_offset(DATE_AND_TIME, LOCAL_UNIX + 3600), Ok(5 - 3600));
    }

    #[test]
    fn device_information_gives_model_and_serial_number() {
        let xml = r#"<s:Envelope xmlns:s="http://www.w3.org/2003/05/soap-envelope" xmlns:tds="http://www.onvif.org/ver10/device/wsdl"><s:Body><tds:GetDeviceInformationResponse><tds:Manufacturer>Acme</tds:Manufacturer><tds:Model>IPC-100</tds:Model><tds:SerialNumber>SN-0001</tds:SerialNumber></tds:GetDeviceInformationResponse></s:Body></s:Envelope>"#;
        assert_eq!(
            parse_device_info(xml),
            Ok(DeviceInfo {
                model: "IPC-100".to_string(),
                serial: "SN-0001".to_string()
            })
        );
    }

    fn http(status: u16, body: &str) -> Result<HttpResponse, NetError> {
        Ok(HttpResponse {
            status,
            body: body.to_string(),
            www_authenticate: None,
        })
    }

    #[test]
    fn http_401_is_credentials_rejected() {
        assert_eq!(
            interpret_response(http(401, "")),
            Err(CameraError::CredentialsRejected)
        );
    }

    /// Un servidor web que no es ONVIF (p. ej. 404 con XHTML) no es una respuesta válida: activa el plan B (FR-021).
    #[test]
    fn a_non_success_status_other_than_401_is_a_protocol_error() {
        let page = "<html><body><h1>404 Not Found</h1></body></html>";
        assert_eq!(
            interpret_response(http(404, page)),
            Err(CameraError::ProtocolError)
        );
        assert_eq!(
            interpret_response(http(500, page)),
            Err(CameraError::ProtocolError)
        );
        assert_eq!(interpret_response(http(200, page)), Ok(page.to_string()));
        assert_eq!(interpret_response(http(299, page)), Ok(page.to_string()));
        assert_eq!(
            interpret_response(http(300, page)),
            Err(CameraError::ProtocolError)
        );
    }

    /// Un XML cualquiera (una página web bien formada) no valida credenciales: falta `GetDeviceInformationResponse`.
    #[test]
    fn device_info_without_its_response_element_is_a_protocol_error() {
        assert_eq!(
            parse_device_info("<html><body><p>Model</p></body></html>"),
            Err(CameraError::ProtocolError)
        );
    }

    const NOT_AUTHORIZED: &str = r#"<s:Envelope xmlns:s="http://www.w3.org/2003/05/soap-envelope"><s:Body><s:Fault><s:Code><s:Value>s:Sender</s:Value><s:Subcode><s:Value>ter:NotAuthorized</s:Value></s:Subcode></s:Code></s:Fault></s:Body></s:Envelope>"#;

    #[test]
    fn a_not_authorized_fault_with_http_400_or_500_is_credentials_rejected() {
        for status in [400, 500] {
            assert_eq!(
                interpret_response(http(status, NOT_AUTHORIZED)),
                Err(CameraError::CredentialsRejected),
                "{status}"
            );
        }
    }

    #[test]
    fn timeout_or_refused_connection_is_unreachable() {
        assert_eq!(
            interpret_response(Err(NetError::Unreachable)),
            Err(CameraError::Unreachable)
        );
    }

    #[test]
    fn a_reply_with_invalid_xml_is_a_protocol_error() {
        assert_eq!(
            interpret_response(http(200, "<a><b></a>")),
            Err(CameraError::ProtocolError)
        );
    }

    pub(crate) const PROFILES: &str = r#"<s:Envelope xmlns:s="http://www.w3.org/2003/05/soap-envelope" xmlns:trt="http://www.onvif.org/ver10/media/wsdl" xmlns:tt="http://www.onvif.org/ver10/schema"><s:Body><trt:GetProfilesResponse><trt:Profiles token="main" fixed="true"><tt:Name>mainStream</tt:Name><tt:VideoEncoderConfiguration token="vec_main"><tt:Encoding>H264</tt:Encoding><tt:Resolution><tt:Width>1920</tt:Width><tt:Height>1080</tt:Height></tt:Resolution></tt:VideoEncoderConfiguration></trt:Profiles><trt:Profiles token="hevc"><tt:VideoEncoderConfiguration token="vec_hevc"><tt:Encoding>H265</tt:Encoding><tt:Resolution><tt:Width>3840</tt:Width><tt:Height>2160</tt:Height></tt:Resolution></tt:VideoEncoderConfiguration></trt:Profiles></trt:GetProfilesResponse></s:Body></s:Envelope>"#;

    #[test]
    fn profiles_give_resolution_and_codec_for_each_profile() {
        assert_eq!(
            parse_profiles(PROFILES),
            Ok(vec![
                Profile {
                    token: "main".to_string(),
                    codec: Codec::H264,
                    width: 1920,
                    height: 1080
                },
                Profile {
                    token: "hevc".to_string(),
                    codec: Codec::H265,
                    width: 3840,
                    height: 2160
                },
            ])
        );
    }

    #[test]
    fn encoding_names_are_case_insensitive_and_hevc_means_h265() {
        let encodings = |names: &[&str]| -> Vec<Codec> {
            let mut profiles = String::new();
            for n in names {
                profiles.push_str(&format!(
                    "<trt:Profiles token=\"t\"><tt:Encoding>{n}</tt:Encoding></trt:Profiles>"
                ));
            }
            parse_profiles(&profiles)
                .unwrap()
                .into_iter()
                .map(|p| p.codec)
                .collect()
        };
        assert_eq!(
            encodings(&["h265", "H265", "HEVC", "hevc", "h264", "JPEG"]),
            [
                Codec::H265,
                Codec::H265,
                Codec::H265,
                Codec::H265,
                Codec::H264,
                Codec::Unsupported("JPEG".to_string())
            ]
        );
    }

    fn profile(token: &str, codec: Codec, width: u32, height: u32) -> Profile {
        Profile {
            token: token.to_string(),
            codec,
            width,
            height,
        }
    }

    #[test]
    fn grid_is_the_smallest_h264_profile_and_full_the_largest() {
        let selection = select_profiles(&[
            profile("main", Codec::H264, 1920, 1080),
            profile("mid", Codec::H264, 1280, 720),
            profile("sub", Codec::H264, 640, 360),
        ])
        .unwrap();
        assert_eq!(selection.grid.token, "sub");
        assert_eq!(selection.full.token, "main");
    }

    #[test]
    fn with_a_single_h264_profile_grid_and_full_are_the_same() {
        let only = profile("only", Codec::H264, 1280, 720);
        let selection = select_profiles(&[only.clone()]).unwrap();
        assert_eq!(selection.grid, only);
        assert_eq!(selection.full, only);
    }

    #[test]
    fn profiles_that_are_not_h264_are_ignored_when_choosing() {
        let h265 = |token, w, h| profile(token, Codec::Unsupported("H265".to_string()), w, h);
        let selection = select_profiles(&[
            h265("tiny", 320, 180),
            profile("main", Codec::H264, 1920, 1080),
            h265("huge", 3840, 2160),
            profile("sub", Codec::H264, 640, 360),
        ])
        .unwrap();
        assert_eq!(selection.grid.token, "sub");
        assert_eq!(selection.full.token, "main");
    }

    #[test]
    fn with_only_h265_profiles_grid_is_the_smallest_and_full_the_largest_and_both_are_h265() {
        let selection = select_profiles(&[
            profile("big", Codec::H265, 2560, 1440),
            profile("small", Codec::H265, 640, 360),
            profile("mid", Codec::H265, 1280, 720),
        ])
        .unwrap();
        assert_eq!(selection.grid.token, "small");
        assert_eq!(selection.full.token, "big");
        assert_eq!(selection.grid.codec, Codec::H265);
        assert_eq!(selection.full.codec, Codec::H265);
    }

    #[test]
    fn h264_and_h265_profiles_compete_by_resolution_alone() {
        let selection = select_profiles(&[
            profile("main", Codec::H265, 1920, 1080),
            profile("sub", Codec::H264, 640, 360),
        ])
        .unwrap();
        assert_eq!(selection.grid.token, "sub");
        assert_eq!(selection.full.token, "main");
    }

    #[test]
    fn at_equal_resolution_h264_is_preferred_for_grid_and_for_full_whatever_the_order() {
        let h264_first = [
            profile("sub264", Codec::H264, 640, 360),
            profile("sub265", Codec::H265, 640, 360),
            profile("main264", Codec::H264, 1920, 1080),
            profile("main265", Codec::H265, 1920, 1080),
        ];
        let mut h265_first = h264_first.clone();
        h265_first.reverse();

        for profiles in [h264_first, h265_first] {
            let selection = select_profiles(&profiles).unwrap();
            assert_eq!(selection.grid.token, "sub264");
            assert_eq!(selection.full.token, "main264");
        }
    }

    #[test]
    fn without_h264_or_h265_profiles_there_is_no_compatible_stream() {
        let jpeg = |token, w, h| profile(token, Codec::Unsupported("JPEG".to_string()), w, h);
        assert_eq!(
            select_profiles(&[jpeg("a", 640, 360), jpeg("b", 1920, 1080)]),
            Err(CameraError::NoCompatibleStream)
        );
    }

    #[test]
    fn without_h264_profiles_there_is_no_compatible_stream() {
        let h265 = profile("hevc", Codec::Unsupported("H265".to_string()), 1920, 1080);
        assert_eq!(
            select_profiles(&[h265]),
            Err(CameraError::NoCompatibleStream)
        );
        assert_eq!(select_profiles(&[]), Err(CameraError::NoCompatibleStream));
    }

    fn stream_uri_response(uri: &str) -> String {
        format!(
            r#"<s:Envelope xmlns:s="http://www.w3.org/2003/05/soap-envelope" xmlns:trt="http://www.onvif.org/ver10/media/wsdl" xmlns:tt="http://www.onvif.org/ver10/schema"><s:Body><trt:GetStreamUriResponse><trt:MediaUri><tt:Uri>{uri}</tt:Uri></trt:MediaUri></trt:GetStreamUriResponse></s:Body></s:Envelope>"#
        )
    }

    #[test]
    fn the_stream_uri_is_kept_without_user_or_password_even_if_the_camera_sends_them() {
        let plain = "rtsp://192.168.1.64:554/Streaming/Channels/102";
        let with_creds = "rtsp://admin:clave@192.168.1.64:554/Streaming/Channels/102";
        for sent in [plain, with_creds] {
            let uri = parse_stream_uri(&stream_uri_response(sent)).unwrap();
            assert_eq!(uri.as_str(), plain, "{sent}");
        }
    }

    use std::cell::RefCell;
    use std::time::{Duration, Instant};

    /// Cámara con credenciales fijas que responde por operación y registra los sobres recibidos.
    struct ScriptedCamera {
        requests: RefCell<Vec<String>>,
    }

    fn profile_xml(token: &str, width: u32, height: u32) -> String {
        format!(
            "<trt:Profiles token=\"{token}\"><tt:VideoEncoderConfiguration><tt:Encoding>H264</tt:Encoding><tt:Resolution><tt:Width>{width}</tt:Width><tt:Height>{height}</tt:Height></tt:Resolution></tt:VideoEncoderConfiguration></trt:Profiles>"
        )
    }

    impl SoapTransport for ScriptedCamera {
        fn post(
            &self,
            _url: &str,
            body: &str,
            _auth: Option<&str>,
            _timeout: Duration,
        ) -> Result<HttpResponse, NetError> {
            self.requests.borrow_mut().push(body.to_string());
            let xml = if body.contains("GetSystemDateAndTime") {
                DATE_AND_TIME.to_string()
            } else if body.contains("GetDeviceInformation") {
                "<GetDeviceInformationResponse><Model>M</Model><SerialNumber>S</SerialNumber></GetDeviceInformationResponse>".to_string()
            } else if body.contains("GetProfiles") {
                format!(
                    "<r>{}{}</r>",
                    profile_xml("main", 1920, 1080),
                    profile_xml("sub", 640, 360)
                )
            } else {
                let token = body
                    .split("<trt:ProfileToken>")
                    .nth(1)
                    .and_then(|r| r.split('<').next())
                    .unwrap_or("");
                stream_uri_response(&format!("rtsp://admin:clave@192.168.1.64:554/{token}"))
            };
            Ok(HttpResponse {
                status: 200,
                body: xml,
                www_authenticate: None,
            })
        }
    }

    struct TestClock;

    impl Clock for TestClock {
        fn now(&self) -> Instant {
            Instant::now()
        }

        fn unix_secs(&self) -> i64 {
            LOCAL_UNIX
        }

        fn sleep(&self, _: Duration) {}
    }

    struct CountingRng(u64);

    impl Rng for CountingRng {
        fn next_u64(&mut self) -> u64 {
            self.0 += 1;
            self.0
        }
    }

    #[test]
    fn inspecting_a_camera_returns_its_grid_and_full_streams_with_authenticated_requests() {
        let camera = ScriptedCamera {
            requests: RefCell::new(Vec::new()),
        };
        let creds = Credentials::new("admin", "clave").unwrap();

        let streams = inspect_camera(
            &camera,
            &TestClock,
            &mut CountingRng(0),
            "http://192.168.1.64/onvif/device_service",
            &creds,
        )
        .unwrap();

        assert_eq!(streams.grid_uri.as_str(), "rtsp://192.168.1.64:554/sub");
        assert_eq!(streams.full_uri.as_str(), "rtsp://192.168.1.64:554/main");
        assert_eq!(streams.codec, Codec::H264);
        let requests = camera.requests.borrow();
        assert!(
            !requests[0].contains("wsse:Security"),
            "la hora no se autentica"
        );
        for body in &requests[1..] {
            assert!(
                body.contains("<wsse:Username>admin</wsse:Username>"),
                "{body}"
            );
            assert!(body.contains("PasswordDigest"), "{body}");
            assert!(!body.contains("clave"), "{body}");
        }
    }

    #[test]
    fn indented_profiles_parse_like_compact_ones() {
        let indented = PROFILES.replace("><", ">\n    <");
        assert_eq!(parse_profiles(&indented), parse_profiles(PROFILES));
        assert_eq!(parse_profiles(&indented).unwrap().len(), 2);
    }

    /// (segundos Unix, fecha ISO, (año, mes, día, hora, minuto, segundo)) calculados aparte con python.
    type Civil = (i64, i64, i64, i64, i64, i64);
    const DATES: [(i64, &str, Civil); 9] = [
        (0, "1970-01-01T00:00:00Z", (1970, 1, 1, 0, 0, 0)),
        (951868799, "2000-02-29T23:59:59Z", (2000, 2, 29, 23, 59, 59)),
        (951868800, "2000-03-01T00:00:00Z", (2000, 3, 1, 0, 0, 0)),
        (946641600, "1999-12-31T12:00:00Z", (1999, 12, 31, 12, 0, 0)),
        (1675145228, "2023-01-31T06:07:08Z", (2023, 1, 31, 6, 7, 8)),
        (1709078401, "2024-02-28T00:00:01Z", (2024, 2, 28, 0, 0, 1)),
        (4107542400, "2100-03-01T00:00:00Z", (2100, 3, 1, 0, 0, 0)),
        (2147483647, "2038-01-19T03:14:07Z", (2038, 1, 19, 3, 14, 7)),
        (1735686000, "2024-12-31T23:00:00Z", (2024, 12, 31, 23, 0, 0)),
    ];

    #[test]
    fn dates_convert_both_ways_across_leap_years_and_month_edges() {
        for (unix, iso, (year, month, day, hour, minute, second)) in DATES {
            assert_eq!(created_at(unix, 0), iso);
            let xml = format!(
                "<r><Hour>{hour}</Hour><Minute>{minute}</Minute><Second>{second}</Second><Year>{year}</Year><Month>{month}</Month><Day>{day}</Day></r>"
            );
            assert_eq!(clock_offset(&xml, unix), Ok(0), "{iso}");
        }
    }

    #[test]
    fn userinfo_is_stripped_only_from_the_authority() {
        assert_eq!(
            strip_userinfo("rtsp://u:p@192.168.1.5:554"),
            "rtsp://192.168.1.5:554"
        );
        assert_eq!(
            strip_userinfo("rtsp://192.168.1.5:554/a@b"),
            "rtsp://192.168.1.5:554/a@b"
        );
        assert_eq!(strip_userinfo("rtsp://u:p@h/x/y"), "rtsp://h/x/y");
        assert_eq!(strip_userinfo("rtsp://h:554/"), "rtsp://h:554/");
    }

    #[test]
    fn each_authenticated_request_carries_a_fresh_16_byte_nonce() {
        let camera = ScriptedCamera {
            requests: RefCell::new(Vec::new()),
        };
        let creds = Credentials::new("admin", "clave").unwrap();
        inspect_camera(
            &camera,
            &TestClock,
            &mut CountingRng(0),
            "http://h/x",
            &creds,
        )
        .unwrap();
        let nonces: Vec<String> = camera
            .requests
            .borrow()
            .iter()
            .filter_map(|b| {
                b.split_once("Base64Binary\">")
                    .map(|(_, r)| r.split('<').next().unwrap().to_string())
            })
            .collect();
        assert!(nonces.len() >= 4);
        for (n, nonce) in nonces.iter().enumerate() {
            assert_eq!(STANDARD.decode(nonce).unwrap().len(), 16);
            assert!(!nonces[..n].contains(nonce), "nonce repetido");
        }
    }

    const DEVICE_URL: &str = "http://192.168.1.64/onvif/device_service";

    fn capabilities_xml(media_xaddr: Option<&str>) -> String {
        let media = media_xaddr.map_or(String::new(), |x| {
            format!("<tt:Media><tt:XAddr>{x}</tt:XAddr></tt:Media>")
        });
        format!(
            "<s:Envelope><s:Body><tds:GetCapabilitiesResponse><tds:Capabilities>\
             <tt:Device><tt:XAddr>{DEVICE_URL}</tt:XAddr></tt:Device>{media}\
             </tds:Capabilities></tds:GetCapabilitiesResponse></s:Body></s:Envelope>"
        )
    }

    /// Envuelve a `ScriptedCamera`: responde `GetCapabilities` y registra la URL de cada llamada.
    struct CapabilitiesCamera {
        inner: ScriptedCamera,
        media_xaddr: Option<String>,
        calls: RefCell<Vec<(String, String)>>,
    }

    impl CapabilitiesCamera {
        fn new(media_xaddr: Option<&str>) -> Self {
            CapabilitiesCamera {
                inner: ScriptedCamera {
                    requests: RefCell::new(Vec::new()),
                },
                media_xaddr: media_xaddr.map(str::to_string),
                calls: RefCell::new(Vec::new()),
            }
        }

        /// URLs a las que se enviaron las llamadas cuyo cuerpo contiene `operation`.
        fn urls_of(&self, operation: &str) -> Vec<String> {
            let calls = self.calls.borrow();
            let urls = calls.iter().filter(|(_, b)| b.contains(operation));
            urls.map(|(u, _)| u.clone()).collect()
        }
    }

    impl SoapTransport for CapabilitiesCamera {
        fn post(
            &self,
            url: &str,
            body: &str,
            auth: Option<&str>,
            timeout: Duration,
        ) -> Result<HttpResponse, NetError> {
            self.calls
                .borrow_mut()
                .push((url.to_string(), body.to_string()));
            if body.contains("GetCapabilities") {
                return Ok(HttpResponse {
                    status: 200,
                    body: capabilities_xml(self.media_xaddr.as_deref()),
                    www_authenticate: None,
                });
            }
            self.inner.post(url, body, auth, timeout)
        }
    }

    fn inspect_with(camera: &CapabilitiesCamera) {
        let creds = Credentials::new("admin", "clave").unwrap();
        inspect_camera(camera, &TestClock, &mut CountingRng(0), DEVICE_URL, &creds).unwrap();
    }

    #[test]
    fn media_calls_go_to_the_media_xaddr_from_get_capabilities() {
        let media = "http://192.168.1.64:8080/onvif/media_service";
        let camera = CapabilitiesCamera::new(Some(media));
        inspect_with(&camera);

        assert_eq!(camera.urls_of("GetCapabilities"), [DEVICE_URL]);
        assert_eq!(camera.urls_of("GetDeviceInformation"), [DEVICE_URL]);
        assert_eq!(camera.urls_of("GetProfiles"), [media]);
        assert_eq!(camera.urls_of("GetStreamUri"), [media, media]);
    }

    #[test]
    fn without_a_media_xaddr_media_calls_use_the_device_url() {
        let camera = CapabilitiesCamera::new(None);
        inspect_with(&camera);

        assert_eq!(camera.urls_of("GetProfiles"), [DEVICE_URL]);
        assert_eq!(camera.urls_of("GetStreamUri"), [DEVICE_URL, DEVICE_URL]);
    }

    #[test]
    fn a_media_xaddr_outside_the_lan_is_ignored_in_favor_of_the_device_url() {
        for outside in [
            "http://8.8.8.8/onvif/media_service",
            "http://camara.example.com/onvif/media_service",
        ] {
            let camera = CapabilitiesCamera::new(Some(outside));
            inspect_with(&camera);

            assert_eq!(camera.urls_of("GetProfiles"), [DEVICE_URL], "{outside}");
            assert_eq!(camera.urls_of("GetStreamUri"), [DEVICE_URL, DEVICE_URL]);
        }
    }

    #[test]
    fn profile_size_is_the_pixel_count_not_a_sum_of_sides() {
        let selection = select_profiles(&[
            profile("wide", Codec::H264, 1000, 10),
            profile("box", Codec::H264, 200, 100),
        ])
        .unwrap();
        assert_eq!(selection.grid.token, "wide");
        assert_eq!(selection.full.token, "box");
    }

    const DIGEST_CHALLENGE: &str = r#"Digest realm="cam", nonce="n0nce", qop="auth""#;

    /// Cámara que exige HTTP Digest: responde 401 con `challenge` a toda solicitud autenticada sin
    /// `Authorization: Digest`; si `accepts_digest`, atiende las que lo traen. Registra (operación, cabecera).
    struct ChallengingCamera {
        inner: ScriptedCamera,
        challenge: Option<&'static str>,
        accepts_digest: bool,
        date_is_401: bool,
        calls: RefCell<Vec<(String, Option<String>)>>,
    }

    impl ChallengingCamera {
        fn new(challenge: Option<&'static str>, accepts_digest: bool) -> Self {
            ChallengingCamera {
                inner: ScriptedCamera {
                    requests: RefCell::new(Vec::new()),
                },
                challenge,
                accepts_digest,
                date_is_401: false,
                calls: RefCell::new(Vec::new()),
            }
        }

        fn rejection(&self) -> Result<HttpResponse, NetError> {
            Ok(HttpResponse {
                status: 401,
                body: String::new(),
                www_authenticate: self.challenge.map(str::to_string),
            })
        }
    }

    impl SoapTransport for ChallengingCamera {
        fn post(
            &self,
            url: &str,
            body: &str,
            auth: Option<&str>,
            timeout: Duration,
        ) -> Result<HttpResponse, NetError> {
            let operation = body
                .split("<tds:")
                .chain(body.split("<trt:"))
                .nth(1)
                .and_then(|r| r.split(['/', '>', ' ']).next())
                .unwrap_or("")
                .to_string();
            self.calls
                .borrow_mut()
                .push((operation, auth.map(str::to_string)));
            if body.contains("GetSystemDateAndTime") {
                return if self.date_is_401 {
                    self.rejection()
                } else {
                    self.inner.post(url, body, auth, timeout)
                };
            }
            match auth {
                Some(header) if self.accepts_digest && header.starts_with("Digest ") => {
                    self.inner.post(url, body, auth, timeout)
                }
                _ => self.rejection(),
            }
        }
    }

    fn inspect_challenging(camera: &ChallengingCamera) -> Result<StreamSelection, CameraError> {
        let creds = Credentials::new("admin", "clave").unwrap();
        inspect_camera(camera, &TestClock, &mut CountingRng(0), DEVICE_URL, &creds)
    }

    #[test]
    fn a_401_with_a_digest_challenge_is_retried_once_with_authorization_and_accepted() {
        let camera = ChallengingCamera::new(Some(DIGEST_CHALLENGE), true);

        let streams = inspect_challenging(&camera).unwrap();

        assert_eq!(streams.full_uri.as_str(), "rtsp://192.168.1.64:554/main");
        let calls = camera.calls.borrow();
        let first_info: Vec<_> = calls
            .iter()
            .filter(|(op, _)| op == "GetDeviceInformation")
            .collect();
        assert_eq!(first_info.len(), 2, "{calls:?}");
        assert_eq!(first_info[0].1, None);
        let header = first_info[1].1.as_deref().unwrap();
        assert!(header.starts_with("Digest "), "{header}");
        assert!(header.contains(r#"username="admin""#), "{header}");
        assert!(
            header.contains(r#"uri="/onvif/device_service""#),
            "{header}"
        );
        assert!(!header.contains("clave"), "{header}");
        let retried = camera.inner.requests.borrow();
        assert!(retried.iter().skip(1).all(|b| b.contains("PasswordDigest")));
    }

    #[test]
    fn if_the_retry_with_digest_is_also_a_401_the_camera_is_rejected_after_exactly_two_requests() {
        let camera = ChallengingCamera::new(Some(DIGEST_CHALLENGE), false);

        let result = inspect_challenging(&camera);

        assert_eq!(result, Err(CameraError::CredentialsRejected));
        let calls = camera.calls.borrow();
        let ops: Vec<&str> = calls.iter().map(|(op, _)| op.as_str()).collect();
        assert_eq!(
            ops,
            [
                "GetSystemDateAndTime",
                "GetDeviceInformation",
                "GetDeviceInformation"
            ]
        );
    }

    #[test]
    fn a_401_without_a_challenge_or_with_only_basic_is_rejected_without_retry() {
        for challenge in [None, Some(r#"Basic realm="cam""#)] {
            let camera = ChallengingCamera::new(challenge, true);

            let result = inspect_challenging(&camera);

            assert_eq!(
                result,
                Err(CameraError::CredentialsRejected),
                "{challenge:?}"
            );
            let calls = camera.calls.borrow();
            assert_eq!(calls.len(), 2, "{challenge:?} {calls:?}");
            assert!(calls.iter().all(|(_, auth)| auth.is_none()), "{calls:?}");
        }
    }

    #[test]
    fn a_401_on_the_time_request_does_not_stop_the_inspection() {
        let mut camera = ChallengingCamera::new(Some(DIGEST_CHALLENGE), true);
        camera.date_is_401 = true;

        let streams = inspect_challenging(&camera);

        assert!(streams.is_ok(), "{streams:?}");
        let calls = camera.calls.borrow();
        assert_eq!(calls[0], ("GetSystemDateAndTime".to_string(), None));
        assert!(
            calls
                .iter()
                .filter(|(op, _)| op == "GetSystemDateAndTime")
                .count()
                == 1,
            "la hora no se reintenta: {calls:?}"
        );
    }
}
