//! Named pipe protocol between app and service: one JSON request line, one JSON response line.
//!
//! The service only accepts these typed requests and clamps every value; raw SMU commands
//! are never exposed over the pipe.

use crate::types::{TunerConfig, TunerState};
use fw_ams_i18n::Lang;
use serde::{Deserialize, Serialize};

pub const PIPE_NAME: &str = r"\\.\pipe\fw-ams-tuner";
pub const SERVICE_NAME: &str = "fw-ams-tuner";
pub const SERVICE_DISPLAY_NAME: &str = "fw-ams Tuner";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "cmd", rename_all = "camelCase")]
pub enum Request {
    GetState,
    SetConfig { config: TunerConfig },
    SetSaver { active: bool },
    Reset,
    /// Raw PM table for diagnostics
    PmDump,
    /// Language of the event log and error texts; answered like `GetState`
    SetLanguage { lang: Lang },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Response {
    State { state: Box<TunerState> },
    PmDump { version: u32, data: Vec<u8> },
    Error { message: String },
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn set_language_wire_format() {
        let r = Request::SetLanguage { lang: Lang::En };
        let json = serde_json::to_string(&r).unwrap();
        assert_eq!(json, r#"{"cmd":"setLanguage","lang":"en"}"#);
        assert_eq!(serde_json::from_str::<Request>(&json).unwrap(), r);
    }

    #[test]
    fn roundtrip() {
        let mut config = TunerConfig::default();
        config.ac.stapm_w = Some(20.0);
        let r = Request::SetConfig { config };
        let line = serde_json::to_string(&r).unwrap();
        assert!(!line.contains('\n'));
        assert_eq!(serde_json::from_str::<Request>(&line).unwrap(), r);
    }
}
