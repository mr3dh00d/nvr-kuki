//! Plan B sin ONVIF: rutas RTSP conocidas (contracts/onvif-usage.md §1c, FR-021).

use crate::camera::{Credentials, RtspUri, StreamSelection};
use crate::discovery::url_host;
use crate::ports::{CameraError, StreamError, VideoSource};

/// Puerto RTSP estándar: el que escribe el usuario es el de ONVIF.
const RTSP_PORT: u16 = 554;

/// Rutas conocidas por fabricante: (principal, reducida), en el orden del contrato.
const KNOWN_PATHS: [(&str, &str); 6] = [
    ("/onvif1", "/onvif2"),
    ("/Streaming/Channels/101", "/Streaming/Channels/102"),
    (
        "/cam/realmonitor?channel=1&subtype=0",
        "/cam/realmonitor?channel=1&subtype=1",
    ),
    ("/h264Preview_01_main", "/h264Preview_01_sub"),
    ("/stream1", "/stream2"),
    ("/11", "/12"),
];

fn rtsp_uri(host: &str, path: &str) -> RtspUri {
    RtspUri::parse(&format!("rtsp://{host}:{RTSP_PORT}{path}")).expect("sin credenciales")
}

/// Busca el video de una cámara sin ONVIF abriendo rutas RTSP conocidas con las credenciales del
/// usuario. Cada apertura se suelta al instante; en total hay como mucho 12 aperturas.
pub fn probe_rtsp_paths(
    video: &dyn VideoSource,
    service_url: &str,
    creds: &Credentials,
) -> Result<StreamSelection, CameraError> {
    let host = url_host(service_url).ok_or(CameraError::Unreachable)?;
    for (row, (main, reduced)) in KNOWN_PATHS.iter().enumerate() {
        let full_uri = rtsp_uri(host, main);
        let codec = match video.open(&full_uri, creds) {
            Ok(stream) => stream.codec(),
            Err(StreamError::CredentialsRejected) => return Err(CameraError::CredentialsRejected),
            Err(StreamError::UnsupportedCodec) => return Err(CameraError::NoCompatibleStream),
            Err(StreamError::Unreachable | StreamError::Timeout | StreamError::OutsideLan)
                if row == 0 =>
            {
                return Err(CameraError::Unreachable)
            }
            Err(_) => continue,
        };
        let reduced_uri = rtsp_uri(host, reduced);
        let grid_uri = match video.open(&reduced_uri, creds) {
            Ok(_) => reduced_uri,
            Err(_) => full_uri.clone(),
        };
        return Ok(StreamSelection {
            grid_uri,
            full_uri,
            codec,
        });
    }
    Err(CameraError::NoCompatibleStream)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::camera::{Codec, RtspUri};
    use crate::ports::{AccessUnit, StreamError, VideoStream};
    use std::cell::RefCell;
    use std::collections::HashMap;
    use std::time::Duration;

    const HOST_URL: &str = "http://192.168.1.50:8080/onvif/device_service";

    struct DummyStream(Codec);

    impl VideoStream for DummyStream {
        fn codec(&self) -> Codec {
            self.0.clone()
        }

        fn next_access_unit(&mut self, _timeout: Duration) -> Result<AccessUnit, StreamError> {
            Err(StreamError::Closed)
        }
    }

    /// Cámara falsa: cada ruta abre o falla según la tabla; lo que no está en la tabla no existe.
    struct PathCamera {
        outcomes: HashMap<&'static str, StreamError>,
        playable: Vec<&'static str>,
        opened: RefCell<Vec<String>>,
        /// Códec que anuncian las rutas que abren.
        codec: Codec,
    }

    impl PathCamera {
        fn with_video_on(paths: &[&'static str]) -> Self {
            PathCamera {
                outcomes: HashMap::new(),
                playable: paths.to_vec(),
                opened: RefCell::new(Vec::new()),
                codec: Codec::H264,
            }
        }

        fn speaking(mut self, codec: Codec) -> Self {
            self.codec = codec;
            self
        }

        fn failing(mut self, path: &'static str, error: StreamError) -> Self {
            self.outcomes.insert(path, error);
            self
        }

        fn opened(&self) -> Vec<String> {
            self.opened.borrow().clone()
        }
    }

    impl VideoSource for PathCamera {
        fn open(
            &self,
            uri: &RtspUri,
            _creds: &Credentials,
        ) -> Result<Box<dyn VideoStream>, StreamError> {
            self.opened.borrow_mut().push(uri.as_str().to_string());
            let path = uri.as_str().split_once("://").unwrap().1;
            let path = &path[path.find('/').unwrap()..];
            if let Some(error) = self.outcomes.get(path) {
                return Err(error.clone());
            }
            if self.playable.contains(&path) {
                Ok(Box::new(DummyStream(self.codec.clone())))
            } else {
                Err(StreamError::NotFound)
            }
        }
    }

    fn creds() -> Credentials {
        Credentials::new("admin", "clave-Secreta").unwrap()
    }

    fn uris(selection: &StreamSelection) -> (String, String) {
        (
            selection.full_uri.as_str().to_string(),
            selection.grid_uri.as_str().to_string(),
        )
    }

    #[test]
    fn the_first_row_whose_main_path_opens_wins_and_a_reduced_path_that_opens_is_the_grid() {
        let camera = PathCamera::with_video_on(&["/onvif1", "/onvif2"]);

        let selection = probe_rtsp_paths(&camera, HOST_URL, &creds()).unwrap();

        assert_eq!(
            uris(&selection),
            (
                "rtsp://192.168.1.50:554/onvif1".to_string(),
                "rtsp://192.168.1.50:554/onvif2".to_string()
            )
        );
        assert_eq!(selection.codec, Codec::H264);
        assert_eq!(
            camera.opened(),
            [
                "rtsp://192.168.1.50:554/onvif1",
                "rtsp://192.168.1.50:554/onvif2"
            ]
        );
    }

    #[test]
    fn the_saved_codec_is_the_one_the_main_stream_announces() {
        for codec in [Codec::H265, Codec::H264] {
            let camera = PathCamera::with_video_on(&["/onvif1", "/onvif2"]).speaking(codec.clone());

            let selection = probe_rtsp_paths(&camera, HOST_URL, &creds()).unwrap();

            assert_eq!(selection.codec, codec);
        }
    }

    #[test]
    fn a_main_path_that_opens_with_a_reduced_one_that_does_not_uses_the_main_for_both() {
        let camera = PathCamera::with_video_on(&["/onvif1"]);

        let selection = probe_rtsp_paths(&camera, HOST_URL, &creds()).unwrap();

        let main = "rtsp://192.168.1.50:554/onvif1".to_string();
        assert_eq!(uris(&selection), (main.clone(), main));
    }

    #[test]
    fn a_missing_path_moves_on_to_the_next_row_in_contract_order() {
        let camera =
            PathCamera::with_video_on(&["/Streaming/Channels/101", "/Streaming/Channels/102"]);

        let selection = probe_rtsp_paths(&camera, HOST_URL, &creds()).unwrap();

        assert_eq!(
            uris(&selection),
            (
                "rtsp://192.168.1.50:554/Streaming/Channels/101".to_string(),
                "rtsp://192.168.1.50:554/Streaming/Channels/102".to_string()
            )
        );
        assert_eq!(
            camera.opened(),
            [
                "rtsp://192.168.1.50:554/onvif1",
                "rtsp://192.168.1.50:554/Streaming/Channels/101",
                "rtsp://192.168.1.50:554/Streaming/Channels/102",
            ]
        );
    }

    #[test]
    fn rejected_credentials_stop_everything_after_exactly_that_open() {
        let camera = PathCamera::with_video_on(&["/Streaming/Channels/101"])
            .failing("/onvif1", StreamError::CredentialsRejected);

        let result = probe_rtsp_paths(&camera, HOST_URL, &creds());

        assert_eq!(result, Err(CameraError::CredentialsRejected));
        assert_eq!(camera.opened(), ["rtsp://192.168.1.50:554/onvif1"]);
    }

    #[test]
    fn rejected_credentials_on_a_later_row_also_stop_the_probe() {
        let camera = PathCamera::with_video_on(&[])
            .failing("/Streaming/Channels/101", StreamError::CredentialsRejected);

        let result = probe_rtsp_paths(&camera, HOST_URL, &creds());

        assert_eq!(result, Err(CameraError::CredentialsRejected));
        assert_eq!(camera.opened().len(), 2);
    }

    #[test]
    fn an_unsupported_codec_stops_with_no_compatible_stream() {
        let camera = PathCamera::with_video_on(&["/Streaming/Channels/101"])
            .failing("/onvif1", StreamError::UnsupportedCodec);

        let result = probe_rtsp_paths(&camera, HOST_URL, &creds());

        assert_eq!(result, Err(CameraError::NoCompatibleStream));
        assert_eq!(camera.opened().len(), 1);
    }

    #[test]
    fn an_unreachable_first_path_stops_with_unreachable_and_no_more_opens() {
        for error in [
            StreamError::Unreachable,
            StreamError::Timeout,
            StreamError::OutsideLan,
        ] {
            let camera = PathCamera::with_video_on(&["/Streaming/Channels/101"])
                .failing("/onvif1", error.clone());

            let result = probe_rtsp_paths(&camera, HOST_URL, &creds());

            assert_eq!(result, Err(CameraError::Unreachable), "{error:?}");
            assert_eq!(camera.opened().len(), 1, "{error:?}");
        }
    }

    #[test]
    fn an_unreachable_later_path_just_moves_on_to_the_next_row() {
        let camera = PathCamera::with_video_on(&["/stream1"])
            .failing("/Streaming/Channels/101", StreamError::Unreachable);

        let selection = probe_rtsp_paths(&camera, HOST_URL, &creds()).unwrap();

        assert_eq!(
            selection.full_uri.as_str(),
            "rtsp://192.168.1.50:554/stream1"
        );
    }

    #[test]
    fn when_no_row_serves_the_result_is_no_compatible_stream_after_six_opens() {
        let camera = PathCamera::with_video_on(&[]);

        let result = probe_rtsp_paths(&camera, HOST_URL, &creds());

        assert_eq!(result, Err(CameraError::NoCompatibleStream));
        let expected: Vec<String> = [
            "/onvif1",
            "/Streaming/Channels/101",
            "/cam/realmonitor?channel=1&subtype=0",
            "/h264Preview_01_main",
            "/stream1",
            "/11",
        ]
        .iter()
        .map(|path| format!("rtsp://192.168.1.50:554{path}"))
        .collect();
        assert_eq!(camera.opened(), expected);
    }

    #[test]
    fn the_uris_use_the_service_host_and_port_554_whatever_port_the_user_typed() {
        let camera = PathCamera::with_video_on(&["/11", "/12"]);

        let selection = probe_rtsp_paths(&camera, "http://10.0.0.7:9999/x", &creds()).unwrap();

        assert_eq!(
            uris(&selection),
            (
                "rtsp://10.0.0.7:554/11".to_string(),
                "rtsp://10.0.0.7:554/12".to_string()
            )
        );
    }
}
