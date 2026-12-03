//! Avisos de arranque visibles hasta que el usuario los descarta (EC-7).

use nvr_domain::messages::warning_message;
use nvr_domain::store::StoreWarning;

/// Avisos pendientes de mostrar.
#[derive(Debug, Default)]
pub struct Notices {
    messages: Vec<String>,
}

impl Notices {
    pub fn from_warnings(warnings: &[StoreWarning]) -> Self {
        Notices {
            messages: warnings.iter().map(warning_message).collect(),
        }
    }

    pub fn messages(&self) -> &[String] {
        &self.messages
    }

    pub fn dismiss(&mut self) {
        self.messages.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn load_warnings_become_spanish_notices_until_dismissed() {
        let mut notices = Notices::from_warnings(&[StoreWarning::CorruptFileQuarantined]);

        assert_eq!(
            notices.messages(),
            [warning_message(&StoreWarning::CorruptFileQuarantined)]
        );
        notices.dismiss();
        assert!(notices.messages().is_empty());
    }
}
