use thiserror::Error;

/// Errors returned by Driftely core operations.
#[derive(Debug, Error)]
pub enum DriftelyError {
    #[error("fichier ou source introuvable : {0}")]
    NotFound(String),

    #[error("format de média non pris en charge : {0}")]
    UnsupportedMedia(String),

    #[error("outil externe requis introuvable : {0}")]
    MissingTool(String),

    #[error("échec de commande externe ({tool}) : {message}")]
    ExternalCommand { tool: String, message: String },

    #[error("URL invalide : {0}")]
    InvalidUrl(String),

    #[error("erreur d'entrée/sortie : {0}")]
    Io(#[from] std::io::Error),

    #[error("erreur de sérialisation JSON : {0}")]
    Json(#[from] serde_json::Error),

    #[error("erreur de configuration TOML : {0}")]
    TomlDe(#[from] toml::de::Error),

    #[error("erreur d'écriture TOML : {0}")]
    TomlSer(#[from] toml::ser::Error),
}

pub type Result<T> = std::result::Result<T, DriftelyError>;
