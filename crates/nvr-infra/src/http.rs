//! Cliente HTTP para las llamadas SOAP de ONVIF (sin TLS).

use std::time::Duration;

use nvr_domain::discovery::url_host_is_local;
use nvr_domain::ports::{HttpResponse, NetError, SoapTransport};

/// POST SOAP bloqueante con `ureq`.
#[derive(Debug, Default)]
pub struct HttpSoapTransport;

impl HttpSoapTransport {
    pub fn new() -> Self {
        HttpSoapTransport
    }
}

impl SoapTransport for HttpSoapTransport {
    fn post(
        &self,
        url: &str,
        body: &str,
        authorization: Option<&str>,
        timeout: Duration,
    ) -> Result<HttpResponse, NetError> {
        if !url_host_is_local(url) {
            return Err(NetError::OutsideLan);
        }
        let agent = ureq::AgentBuilder::new().timeout(timeout).build();
        let mut request = agent
            .post(url)
            .set("Content-Type", "application/soap+xml; charset=utf-8");
        if let Some(value) = authorization {
            request = request.set("Authorization", value);
        }
        let result = request.send_string(body);
        match result {
            Ok(response) => read_response(response),
            // 4xx/5xx también traen cuerpo: el dominio decide qué significan.
            Err(ureq::Error::Status(_, response)) => read_response(response),
            Err(ureq::Error::Transport(_)) => Err(NetError::Unreachable),
        }
    }
}

fn read_response(response: ureq::Response) -> Result<HttpResponse, NetError> {
    let status = response.status();
    let www_authenticate = response.header("WWW-Authenticate").map(str::to_string);
    let body = response.into_string().map_err(|_| NetError::Unreachable)?;
    Ok(HttpResponse {
        status,
        body,
        www_authenticate,
    })
}
