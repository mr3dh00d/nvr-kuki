//! Mensajes de usuario en español, sin jerga, con una acción sugerida (FR-016).

use crate::discovery::{AddressError, DiscoveryOutcome};
use crate::ports::CameraError;
use crate::store::{StoreError, StoreWarning};

/// Vocabulario que comprueban las pruebas (dominio y aceptación de US4), en un solo lugar. No
/// forma parte de la API de producción: solo existe en pruebas o con la característica `test-support`.
#[cfg(any(test, feature = "test-support"))]
pub mod vocabulary {
    /// Verbos con los que un mensaje sugiere qué hacer (FR-016). Los textos no los usan: son el
    /// vocabulario que comprueban las pruebas de este módulo y la aceptación de US4, en un solo lugar.
    pub const ACTION_VERBS: [&str; 4] = ["Revisa", "Verifica", "Prueba", "Intenta"];

    /// Jerga técnica que ningún mensaje visible puede contener (FR-016); la comparten las mismas pruebas.
    pub const JARGON: [&str; 14] = [
        "SOAP",
        "XML",
        "HTTP",
        "RTSP",
        "ONVIF",
        "401",
        "404",
        "500",
        "timeout",
        "Exception",
        "error",
        "failed",
        "unauthorized",
        "null",
    ];
}

/// Mensaje para el resultado de una búsqueda, si necesita uno.
pub fn discovery_message(outcome: &DiscoveryOutcome) -> Option<String> {
    match outcome {
        DiscoveryOutcome::NoCameras => Some(
            "No se encontró ninguna cámara. Revisa que estén encendidas y conectadas a la \
             misma red que este equipo, y vuelve a intentar. También puedes escribir su dirección IP \
             y usar Agregar por IP."
                .to_string(),
        ),
        DiscoveryOutcome::NetworkDown => Some(user_message(CameraError::NetworkDown)),
        DiscoveryOutcome::Found(_) | DiscoveryOutcome::Cancelled => None,
    }
}

/// Mensaje para una dirección IP escrita que no se puede usar.
pub fn address_message(error: AddressError) -> String {
    match error {
        AddressError::Invalid => "La dirección no es válida. Revisa que tenga la forma \
             192.168.1.50 (o 192.168.1.50:8080) e intenta de nuevo."
            .to_string(),
        AddressError::OutsideLan => "Esa dirección no está en la red de la casa. Verifica la \
             dirección de la cámara en su etiqueta o en el router e intenta de nuevo."
            .to_string(),
    }
}

/// Mensaje para un fallo de los casos de uso del almacén.
pub fn store_message(error: &StoreError) -> String {
    let (headline, action) = match error {
        StoreError::Camera(camera_error) => return user_message(*camera_error),
        StoreError::LimitReached => (
            "Ya hay 16 cámaras guardadas.",
            "Revisa cuáles ya no usas y elimínalas antes de agregar otra.",
        ),
        StoreError::InvalidName(_) => (
            "El nombre no es válido.",
            "Revisa que tenga entre 1 y 60 caracteres y una sola línea.",
        ),
        StoreError::NotFound => (
            "Esa cámara ya no está guardada.",
            "Revisa la lista e intenta de nuevo.",
        ),
        StoreError::ReadOnly => (
            "La configuración es de una versión más nueva de la app.",
            "Verifica que estés usando la última versión.",
        ),
        StoreError::Storage => (
            "No se pudo guardar la configuración.",
            "Verifica que el disco tenga espacio e intenta de nuevo.",
        ),
    };
    format!("{headline} {action}")
}

/// Aviso al cargar la configuración.
pub fn warning_message(warning: &StoreWarning) -> String {
    let (headline, action) = match warning {
        StoreWarning::CorruptFileQuarantined => (
            "El archivo de configuración estaba dañado y se guardó una copia aparte.",
            "Intenta buscar tus cámaras de nuevo desde \"Buscar cámaras\".",
        ),
        StoreWarning::NewerVersion => (
            "La configuración es de una versión más nueva de la app.",
            "Verifica que estés usando la última versión.",
        ),
        StoreWarning::DuplicateDevice(_) => (
            "Una cámara estaba repetida en la configuración y se muestra una sola vez.",
            "Revisa la lista de cámaras.",
        ),
        StoreWarning::UndecryptablePassword(_) => (
            "No se pudo recuperar la contraseña de una cámara guardada.",
            "Revisa la contraseña de esa cámara e intenta de nuevo.",
        ),
    };
    format!("{headline} {action}")
}

/// Mensaje visible para el usuario.
pub fn user_message(error: CameraError) -> String {
    let (headline, action) = match error {
        CameraError::CredentialsRejected => (
            "Usuario o contraseña incorrectos.",
            "Revisa los datos e intenta de nuevo.",
        ),
        CameraError::Unreachable => (
            "No se pudo conectar con la cámara.",
            "Verifica que esté encendida y conectada a la misma red.",
        ),
        CameraError::ProtocolError => (
            "La cámara respondió algo inesperado.",
            "Prueba de nuevo; si sigue igual, reinicia la cámara.",
        ),
        CameraError::NoCompatibleStream => (
            "La cámara no ofrece video en formato compatible.",
            "Revisa en la configuración de la cámara que el video esté en H.264.",
        ),
        CameraError::NetworkDown => (
            "La red no está disponible.",
            "Verifica que el equipo esté conectado a la red local e intenta de nuevo.",
        ),
    };
    format!("{headline} {action}")
}

#[cfg(test)]
mod tests {
    use super::vocabulary::{ACTION_VERBS, JARGON};
    use super::*;
    use crate::camera::NameError;

    const EXPECTED: [(CameraError, &str); 5] = [
        (
            CameraError::CredentialsRejected,
            "Usuario o contraseña incorrectos.",
        ),
        (
            CameraError::Unreachable,
            "No se pudo conectar con la cámara.",
        ),
        (
            CameraError::ProtocolError,
            "La cámara respondió algo inesperado.",
        ),
        (
            CameraError::NoCompatibleStream,
            "La cámara no ofrece video en formato compatible.",
        ),
        (CameraError::NetworkDown, "La red no está disponible."),
    ];

    #[test]
    fn every_error_has_a_spanish_message_with_a_suggested_action() {
        for (error, headline) in EXPECTED {
            let text = user_message(error);
            assert!(text.starts_with(headline), "{error:?}: {text}");
            let action = &text[headline.len()..];
            assert!(
                ACTION_VERBS.iter().any(|verb| action.contains(verb)),
                "{error:?} sin accion sugerida: {text}"
            );
            assert!(
                JARGON.iter().all(|word| !text.contains(word)),
                "{error:?} con jerga: {text}"
            );
        }
    }

    #[test]
    fn discovery_outcomes_have_messages_only_when_the_user_needs_one() {
        let no_cameras = discovery_message(&DiscoveryOutcome::NoCameras).unwrap();
        assert!(no_cameras.contains("encendidas"), "{no_cameras}");
        assert!(no_cameras.contains("red"), "{no_cameras}");
        assert_eq!(
            discovery_message(&DiscoveryOutcome::NetworkDown),
            Some(user_message(CameraError::NetworkDown))
        );
        assert_eq!(discovery_message(&DiscoveryOutcome::Cancelled), None);
        assert_eq!(
            discovery_message(&DiscoveryOutcome::Found(Vec::new())),
            None
        );
    }

    #[test]
    fn address_errors_have_spanish_messages_with_a_suggested_action() {
        let expected = [
            (AddressError::Invalid, "La dirección no es válida."),
            (
                AddressError::OutsideLan,
                "Esa dirección no está en la red de la casa.",
            ),
        ];
        for (error, headline) in expected {
            let text = address_message(error);
            assert!(text.starts_with(headline), "{error:?}: {text}");
            assert!(
                ACTION_VERBS
                    .iter()
                    .any(|v| text[headline.len()..].contains(v)),
                "{error:?} sin accion sugerida: {text}"
            );
            assert!(JARGON.iter().all(|w| !text.contains(w)), "{text}");
        }
        assert_ne!(
            address_message(AddressError::Invalid),
            address_message(AddressError::OutsideLan)
        );
    }

    #[test]
    fn the_no_cameras_message_mentions_adding_by_ip() {
        let text = discovery_message(&DiscoveryOutcome::NoCameras).unwrap();
        assert!(text.contains("Agregar por IP"), "{text}");
    }

    #[test]
    fn store_errors_have_spanish_messages_with_a_suggested_action() {
        assert_eq!(
            store_message(&StoreError::Camera(CameraError::CredentialsRejected)),
            user_message(CameraError::CredentialsRejected)
        );
        let cases = [
            (StoreError::LimitReached, "Ya hay 16 cámaras guardadas."),
            (
                StoreError::InvalidName(NameError::Empty),
                "El nombre no es válido.",
            ),
            (
                StoreError::InvalidName(NameError::TooLong),
                "El nombre no es válido.",
            ),
            (
                StoreError::InvalidName(NameError::LineBreak),
                "El nombre no es válido.",
            ),
            (StoreError::NotFound, "Esa cámara ya no está guardada."),
            (
                StoreError::ReadOnly,
                "La configuración es de una versión más nueva de la app.",
            ),
            (StoreError::Storage, "No se pudo guardar la configuración."),
        ];
        for (error, headline) in cases {
            let text = store_message(&error);
            assert!(text.starts_with(headline), "{error:?}: {text}");
            let action = &text[headline.len()..];
            assert!(
                ACTION_VERBS.iter().any(|verb| action.contains(verb)),
                "{error:?} sin accion sugerida: {text}"
            );
            assert!(
                JARGON.iter().all(|word| !text.contains(word)),
                "{error:?}: {text}"
            );
        }
    }

    #[test]
    fn load_warnings_have_spanish_messages_with_a_suggested_action() {
        let id = || crate::camera::DeviceId("urn:uuid:x".to_string());
        let cases = [
            (
                StoreWarning::CorruptFileQuarantined,
                "El archivo de configuración estaba dañado",
            ),
            (
                StoreWarning::NewerVersion,
                "La configuración es de una versión más nueva",
            ),
            (
                StoreWarning::DuplicateDevice(id()),
                "Una cámara estaba repetida",
            ),
            (
                StoreWarning::UndecryptablePassword(id()),
                "No se pudo recuperar la contraseña",
            ),
        ];
        for (warning, headline) in cases {
            let text = warning_message(&warning);
            assert!(text.starts_with(headline), "{warning:?}: {text}");
            let action = &text[headline.len()..];
            assert!(
                ACTION_VERBS.iter().any(|verb| action.contains(verb)),
                "{warning:?} sin accion sugerida: {text}"
            );
            assert!(
                JARGON.iter().all(|word| !text.contains(word)),
                "{warning:?}: {text}"
            );
        }
    }
}
