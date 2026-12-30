//! Errors shared by all file formats.

#[derive(Debug, thiserror::Error)]
pub enum IoError {
    #[error("could not access the file: {0}")]
    File(#[from] std::io::Error),
    #[error("image error: {0}")]
    Image(#[from] image::ImageError),
    #[error("project file error: {0}")]
    Zip(#[from] zip::result::ZipError),
    #[error("project data error: {0}")]
    Json(#[from] serde_json::Error),
    #[error("PSD error: {0}")]
    Psd(String),
    #[error("{0}")]
    Unsupported(String),
}
